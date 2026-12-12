use image::RgbaImage;
use imagequant::RGBA;
use rgb::FromSlice;

use crate::processing::dmc::{oklab_distance, srgb_to_oklab};

pub fn quantize(
    img: &RgbaImage,
    num_colors: u8,
    fixed: &[[u8; 3]],
) -> Result<RgbaImage, Box<dyn std::error::Error>> {
    let width = img.width();
    let height = img.height();

    let pixels: Vec<RGBA> = img.as_raw().as_rgba().to_vec();

    let mut liq = imagequant::new();
    liq.set_max_colors(num_colors as u32)?;

    let mut liq_img = liq.new_image(pixels, width as usize, height as usize, 0.0)?;

    for c in fixed {
        liq_img.add_fixed_color(RGBA::new(c[0], c[1], c[2], 255))?;
    }

    let mut res = liq.quantize(&mut liq_img)?;
    res.set_dithering_level(1.0)?;

    let (palette, indices) = res.remapped(&mut liq_img)?;

    let raw_buf: Vec<u8> = indices
        .iter()
        .flat_map(|&idx| {
            let c = palette[idx as usize];
            [c.r, c.g, c.b, c.a]
        })
        .collect();

    RgbaImage::from_raw(width, height, raw_buf)
        .ok_or_else(|| "Wrong buffer size".into())
}

pub fn reserved_count(num_colors: u8) -> u8 {
    (num_colors / 7).min(4)
}

pub fn minority_colors(original: &RgbaImage, quantized: &RgbaImage, count: usize) -> Vec<[u8; 3]> {
    const MIN_ERROR: f32 = 0.05;
    const GROUP_RADIUS: f32 = 0.05;
    const MIN_GROUP: usize = 3;

    let rgb = |p: &image::Rgba<u8>| [p[0], p[1], p[2]];
    let chroma = |c: [u8; 3]| {
        let lab = srgb_to_oklab(c);
        (lab[1] * lab[1] + lab[2] * lab[2]).sqrt()
    };

    let mut candidates: Vec<(f32, [u8; 3])> = original
        .pixels()
        .zip(quantized.pixels())
        .filter_map(|(o, q)| {
            let error = oklab_distance(rgb(o), rgb(q));
            (error >= MIN_ERROR).then(|| (error * chroma(rgb(o)), rgb(o)))
        })
        .collect();

    let mut result = Vec::new();
    while result.len() < count {
        let Some(&(score, seed)) = candidates.iter().max_by(|a, b| a.0.total_cmp(&b.0)) else {
            break;
        };
        if score <= 0.0 {
            break;
        }

        let group: Vec<[u8; 3]> = candidates
            .iter()
            .filter(|(_, c)| oklab_distance(*c, seed) < GROUP_RADIUS)
            .map(|&(_, c)| c)
            .collect();
        candidates.retain(|(_, c)| oklab_distance(*c, seed) >= GROUP_RADIUS);

        if group.len() < MIN_GROUP {
            continue;
        }

        let mean = [0, 1, 2].map(|i| (group.iter().map(|c| c[i] as u32).sum::<u32>() / group.len() as u32) as u8);
        result.push(mean);
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;
    use std::collections::HashSet;

    fn colors_in(img: &RgbaImage) -> HashSet<[u8; 3]> {
        img.pixels().map(|p| [p[0], p[1], p[2]]).collect()
    }

    fn gray_ramp_with_pink(pink_pixels: u32) -> RgbaImage {
        RgbaImage::from_fn(40, 40, |x, y| {
            if y == 0 && x < pink_pixels {
                Rgba([220, 110, 120, 255])
            } else {
                let v = (x * 6) as u8;
                Rgba([v, v, v, 255])
            }
        })
    }

    #[test]
    fn output_respects_color_limit() {
        let img = gray_ramp_with_pink(0);
        assert!(colors_in(&quantize(&img, 4, &[]).unwrap()).len() <= 4);
    }

    #[test]
    fn fixed_color_survives_quantization() {
        let img = gray_ramp_with_pink(5);
        let out = quantize(&img, 3, &[[220, 110, 120]]).unwrap();
        assert!(colors_in(&out).contains(&[220, 110, 120]));
    }

    #[test]
    fn rare_saturated_color_is_found() {
        let img = gray_ramp_with_pink(6);
        let rough = quantize(&img, 3, &[]).unwrap();
        let found = minority_colors(&img, &rough, 2);
        assert!(found.iter().any(|&c| oklab_distance(c, [220, 110, 120]) < 0.02));
    }

    #[test]
    fn nothing_is_reserved_for_well_represented_image() {
        let img = RgbaImage::from_pixel(10, 10, Rgba([200, 30, 40, 255]));
        let rough = quantize(&img, 2, &[]).unwrap();
        assert!(minority_colors(&img, &rough, 4).is_empty());
    }

    #[test]
    fn tiny_groups_are_ignored() {
        let img = gray_ramp_with_pink(2);
        let rough = quantize(&img, 3, &[]).unwrap();
        assert!(minority_colors(&img, &rough, 2).iter().all(|&c| oklab_distance(c, [220, 110, 120]) >= 0.02));
    }

    #[test]
    fn reserved_count_scales_with_palette() {
        assert_eq!(reserved_count(4), 0);
        assert_eq!(reserved_count(8), 1);
        assert_eq!(reserved_count(30), 4);
        assert_eq!(reserved_count(200), 4);
    }
}