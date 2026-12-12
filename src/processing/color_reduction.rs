use std::collections::HashMap;

use image::{Rgba, RgbaImage};
use imagequant::RGBA;
use rgb::FromSlice;

use crate::processing::dmc::srgb_to_oklab;

type Lab = [f32; 3];

const MIN_ERROR: f32 = 0.05;
const MIN_CHROMA: f32 = 0.06;
const GROUP_RADIUS: f32 = 0.05;
const MIN_GROUP: usize = 3;
const MAX_GROUP_SHARE: f32 = 0.01;

pub fn palette(img: &RgbaImage, num_colors: u8) -> Result<Vec<[u8; 3]>, Box<dyn std::error::Error>> {
    let pixels: Vec<RGBA> = img.as_raw().as_rgba().to_vec();

    let mut liq = imagequant::new();
    liq.set_max_colors(num_colors as u32)?;

    let mut liq_img = liq.new_image(pixels, img.width() as usize, img.height() as usize, 0.0)?;
    let mut res = liq.quantize(&mut liq_img)?;

    Ok(res.palette().iter().map(|c| [c.r, c.g, c.b]).collect())
}

pub fn remap(img: &RgbaImage, palette: &[[u8; 3]]) -> RgbaImage {
    let palette_lab: Vec<Lab> = palette.iter().map(|&c| srgb_to_oklab(c)).collect();
    let mut cache: HashMap<[u8; 3], [u8; 3]> = HashMap::new();

    RgbaImage::from_fn(img.width(), img.height(), |x, y| {
        let p = img.get_pixel(x, y);
        let rgb = [p[0], p[1], p[2]];
        let c = *cache
            .entry(rgb)
            .or_insert_with(|| palette[nearest(srgb_to_oklab(rgb), &palette_lab).0]);
        Rgba([c[0], c[1], c[2], 255])
    })
}

pub fn minority_slots(num_colors: u8) -> usize {
    (num_colors / 7).min(4) as usize
}

pub fn add_minority_colors(palette: &mut Vec<[u8; 3]>, grid: &RgbaImage, count: usize) {
    let rgbs: Vec<[u8; 3]> = grid.pixels().map(|p| [p[0], p[1], p[2]]).collect();
    let labs: Vec<Lab> = rgbs.iter().map(|&c| srgb_to_oklab(c)).collect();
    let mut protected: Vec<usize> = Vec::new();

    for _ in 0..count {
        let palette_lab: Vec<Lab> = palette.iter().map(|&c| srgb_to_oklab(c)).collect();
        let errors: Vec<f32> = labs.iter().map(|&l| nearest(l, &palette_lab).1).collect();

        let Some(candidate) = pick_minority(&errors, &labs, &rgbs, palette, &protected) else {
            break;
        };
        let slot = cheapest_slot(&palette_lab, &protected, srgb_to_oklab(candidate), &labs);
        palette[slot] = candidate;
        protected.push(slot);
    }
}

fn pick_minority(
    errors: &[f32],
    labs: &[Lab],
    rgbs: &[[u8; 3]],
    palette: &[[u8; 3]],
    protected: &[usize],
) -> Option<[u8; 3]> {
    let max_group = labs.len() as f32 * MAX_GROUP_SHARE;
    let inserted: Vec<Lab> = protected.iter().map(|&i| srgb_to_oklab(palette[i])).collect();

    let mut order: Vec<usize> = (0..labs.len())
        .filter(|&i| errors[i] >= MIN_ERROR && chroma(labs[i]) >= MIN_CHROMA)
        .collect();
    order.sort_by(|&a, &b| (errors[b] * chroma(labs[b])).total_cmp(&(errors[a] * chroma(labs[a]))));

    let mut used = vec![false; labs.len()];
    for &seed in &order {
        if used[seed] || inserted.iter().any(|&c| distance(c, labs[seed]) < GROUP_RADIUS) {
            continue;
        }
        let group: Vec<usize> = order
            .iter()
            .copied()
            .filter(|&i| distance(labs[i], labs[seed]) < GROUP_RADIUS)
            .collect();
        for &i in &group {
            used[i] = true;
        }
        if group.len() < MIN_GROUP || group.len() as f32 > max_group {
            continue;
        }
        let mean = [0, 1, 2].map(|c| (group.iter().map(|&i| rgbs[i][c] as u32).sum::<u32>() / group.len() as u32) as u8);
        return Some(mean);
    }
    None
}

fn cheapest_slot(palette_lab: &[Lab], protected: &[usize], candidate: Lab, labs: &[Lab]) -> usize {
    let mut best = (f32::MAX, 0);
    for slot in 0..palette_lab.len() {
        if protected.contains(&slot) {
            continue;
        }
        let mut trial = palette_lab.to_vec();
        trial[slot] = candidate;
        let error: f32 = labs.iter().map(|&l| nearest(l, &trial).1).sum();
        if error < best.0 {
            best = (error, slot);
        }
    }
    best.1
}

fn nearest(color: Lab, palette: &[Lab]) -> (usize, f32) {
    palette
        .iter()
        .enumerate()
        .map(|(i, &p)| (i, distance(color, p)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .expect("paleta nie jest pusta")
}

fn distance(a: Lab, b: Lab) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn chroma(lab: Lab) -> f32 {
    (lab[1] * lab[1] + lab[2] * lab[2]).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::processing::dmc::oklab_distance;
    use std::collections::HashSet;

    const PINK: [u8; 3] = [220, 110, 120];
    const BLUE: [u8; 3] = [40, 90, 210];

    fn colors_in(img: &RgbaImage) -> HashSet<[u8; 3]> {
        img.pixels().map(|p| [p[0], p[1], p[2]]).collect()
    }

    fn gray_ramp_with(patches: &[([u8; 3], u32)]) -> RgbaImage {
        RgbaImage::from_fn(40, 40, |x, y| {
            for (row, &(color, len)) in patches.iter().enumerate() {
                if y == row as u32 && x < len {
                    return Rgba([color[0], color[1], color[2], 255]);
                }
            }
            let v = (x * 6) as u8;
            Rgba([v, v, v, 255])
        })
    }

    #[test]
    fn palette_respects_color_limit() {
        let img = gray_ramp_with(&[]);
        assert!(palette(&img, 4).unwrap().len() <= 4);
    }

    #[test]
    fn remap_uses_only_palette_colors() {
        let img = gray_ramp_with(&[(PINK, 5)]);
        let pal = vec![[0, 0, 0], [255, 255, 255], PINK];
        let out = remap(&img, &pal);
        assert!(colors_in(&out).iter().all(|c| pal.contains(c)));
    }

    #[test]
    fn remap_picks_nearest_color() {
        let img = RgbaImage::from_pixel(1, 1, Rgba([20, 20, 20, 255]));
        let out = remap(&img, &[[0, 0, 0], [255, 255, 255]]);
        assert_eq!(out.get_pixel(0, 0).0, [0, 0, 0, 255]);
    }

    #[test]
    fn small_saturated_patch_gets_a_color() {
        let img = gray_ramp_with(&[(PINK, 6)]);
        let mut pal = palette(&img, 3).unwrap();
        add_minority_colors(&mut pal, &img, 1);
        assert!(pal.iter().any(|&c| oklab_distance(c, PINK) < 0.02));
    }

    #[test]
    fn inserted_colors_are_kept() {
        let img = gray_ramp_with(&[(PINK, 6), (BLUE, 6)]);
        let mut pal = palette(&img, 4).unwrap();
        add_minority_colors(&mut pal, &img, 2);
        assert!(pal.iter().any(|&c| oklab_distance(c, PINK) < 0.02));
        assert!(pal.iter().any(|&c| oklab_distance(c, BLUE) < 0.02));
    }

    #[test]
    fn tiny_patch_is_ignored() {
        let img = gray_ramp_with(&[(PINK, 2)]);
        let mut pal = palette(&img, 3).unwrap();
        let before = pal.clone();
        add_minority_colors(&mut pal, &img, 1);
        assert_eq!(pal, before);
    }

    #[test]
    fn well_represented_image_is_unchanged() {
        let img = RgbaImage::from_pixel(10, 10, Rgba([200, 30, 40, 255]));
        let mut pal = palette(&img, 2).unwrap();
        let before = pal.clone();
        add_minority_colors(&mut pal, &img, 4);
        assert_eq!(pal, before);
    }

    #[test]
    fn minority_slots_scale_with_palette() {
        assert_eq!(minority_slots(4), 0);
        assert_eq!(minority_slots(12), 1);
        assert_eq!(minority_slots(30), 4);
        assert_eq!(minority_slots(200), 4);
    }
}