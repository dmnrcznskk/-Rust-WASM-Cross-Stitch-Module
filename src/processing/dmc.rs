use std::collections::HashMap;
use image::RgbaImage;

#[derive(Debug)]
pub struct DmcColor {
    pub dmc_code: String,
    pub color_name: String,
    pub rgb: [u8; 3],
}

pub fn load_palette(path: &str) -> Result<Vec<DmcColor>, Box<dyn std::error::Error>> {
    let mut colors = Vec::new();
    let mut rdr = csv::Reader::from_path(path)?;
    for result in rdr.records() {
        let record = result?;
        let dmc_code = record[0].trim().to_string();
        let color_name = record[1].trim().to_string();
        let r: u8 = record[3].trim().parse()?;
        let g: u8 = record[4].trim().parse()?;
        let b: u8 = record[5].trim().parse()?;

        colors.push(DmcColor { dmc_code, color_name, rgb: [r, g, b] });
    }

    Ok(colors)
}

pub fn map_to_palette(
    img: &RgbaImage,
    colors: &[DmcColor],
    max_delta: f32,
    min_difference: f32,
) -> RgbaImage {
    let mut counts: HashMap<[u8; 3], u32> = HashMap::new();
    for px in img.pixels() {
        *counts.entry([px[0], px[1], px[2]]).or_insert(0) += 1;
    }
    let mut by_frequency: Vec<([u8; 3], u32)> = counts.into_iter().collect();
    by_frequency.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

    let mut owner: Vec<Option<[u8; 3]>> = vec![None; colors.len()];
    let mut mapping: HashMap<[u8; 3], [u8; 3]> = HashMap::new();

    for (rgb, _) in by_frequency {
        let mut candidates: Vec<(usize, f32)> = colors
            .iter()
            .enumerate()
            .map(|(i, c)| (i, oklab_distance(rgb, c.rgb)))
            .collect();
        candidates.sort_by(|a, b| a.1.total_cmp(&b.1));

        let nearest = candidates[0].0;
        let chosen = match owner[nearest] {
            Some(taken_by) if oklab_distance(taken_by, rgb) > min_difference => candidates
                .iter()
                .find(|&&(i, d)| owner[i].is_none() && d < max_delta)
                .map_or(nearest, |&(i, _)| i),
            _ => nearest,
        };

        if owner[chosen].is_none() {
            owner[chosen] = Some(rgb);
        }
        mapping.insert(rgb, colors[chosen].rgb);
    }

    RgbaImage::from_fn(img.width(), img.height(), |x, y| {
        let px = img.get_pixel(x, y);
        let c = mapping[&[px[0], px[1], px[2]]];
        image::Rgba([c[0], c[1], c[2], 255])
    })
}

pub fn to_dmc_indices(img: &RgbaImage, colors: &[DmcColor]) -> Result<Vec<u16>, Box<dyn std::error::Error>> {
    let by_rgb: std::collections::HashMap<[u8; 3], usize> =
        colors.iter().enumerate().map(|(i, c)| (c.rgb, i)).collect();

    img.pixels()
        .map(|px| {
            by_rgb
                .get(&[px[0], px[1], px[2]])
                .map(|&i| i as u16)
                .ok_or_else(|| "piksel poza paletą DMC (błąd w mapowaniu)".into())
        })
        .collect()
}

pub fn indices_to_image(indices: &[u16], width: u32, height: u32, colors: &[DmcColor]) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let c = colors[indices[(y * width + x) as usize] as usize].rgb;
        image::Rgba([c[0], c[1], c[2], 255])
    })
}

pub fn srgb_to_oklab(rgb: [u8; 3]) -> [f32; 3] {
    fn to_linear(c: u8) -> f32 {
        let c = c as f32 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    }
    let (r, g, b) = (to_linear(rgb[0]), to_linear(rgb[1]), to_linear(rgb[2]));

    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();

    [
        0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
    ]
}

pub fn oklab_distance(a: [u8; 3], b: [u8; 3]) -> f32 {
    let (a, b) = (srgb_to_oklab(a), srgb_to_oklab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> Vec<DmcColor> {
        vec![
            DmcColor { dmc_code: "310".into(), color_name: "Black".into(), rgb: [0, 0, 0] },
            DmcColor { dmc_code: "BLANC".into(), color_name: "White".into(), rgb: [252, 252, 252] },
        ]
    }

    fn color(code: &str, rgb: [u8; 3]) -> DmcColor {
        DmcColor { dmc_code: code.into(), color_name: code.into(), rgb }
    }

    fn image_of(pixels: &[[u8; 3]]) -> RgbaImage {
        RgbaImage::from_fn(pixels.len() as u32, 1, |x, _| {
            let c = pixels[x as usize];
            image::Rgba([c[0], c[1], c[2], 255])
        })
    }

    #[test]
    fn exact_color_maps_to_itself() {
        let colors = vec![color("A", [0, 0, 0]), color("B", [200, 30, 30])];
        let out = map_to_palette(&image_of(&[[200, 30, 30]]), &colors, 0.05, 0.04);
        assert_eq!(out.get_pixel(0, 0).0, [200, 30, 30, 255]);
    }

    #[test]
    fn distinct_rarer_color_moves_to_free_thread() {
        let colors = vec![color("A", [200, 0, 0]), color("B", [150, 0, 0]), color("C", [0, 0, 255])];
        let img = image_of(&[[198, 0, 0], [198, 0, 0], [198, 0, 0], [178, 0, 0]]);
        let out = map_to_palette(&img, &colors, 0.1, 0.04);
        assert_eq!(out.get_pixel(0, 0).0, [200, 0, 0, 255]);
        assert_eq!(out.get_pixel(3, 0).0, [150, 0, 0, 255]);
    }

    #[test]
    fn colors_share_thread_when_free_one_is_too_far() {
        let colors = vec![color("A", [200, 0, 0]), color("C", [0, 0, 255])];
        let img = image_of(&[[198, 2, 2], [198, 2, 2], [196, 4, 4]]);
        let out = map_to_palette(&img, &colors, 0.05, 0.04);
        assert_eq!(out.get_pixel(2, 0).0, [200, 0, 0, 255]);
    }

    #[test]
    fn nearly_identical_colors_share_thread() {
        let colors = vec![color("A", [250, 250, 250]), color("B", [235, 235, 245])];
        let img = image_of(&[[251, 251, 251], [251, 251, 251], [249, 249, 250]]);
        let out = map_to_palette(&img, &colors, 0.05, 0.04);
        assert!(out.pixels().all(|p| p.0 == [250, 250, 250, 255]));
    }

    #[test]
    fn output_uses_only_palette_colors() {
        let colors = vec![color("A", [0, 0, 0]), color("B", [255, 255, 255])];
        let img = image_of(&[[10, 10, 10], [240, 240, 240], [120, 120, 120]]);
        let out = map_to_palette(&img, &colors, 0.05, 0.04);
        assert!(out.pixels().all(|p| p.0 == [0, 0, 0, 255] || p.0 == [255, 255, 255, 255]));
    }

    #[test]
    fn indices_round_trip_through_image() {
        let colors = palette();
        let indices = vec![0, 1, 1, 0, 1, 0];
        let img = indices_to_image(&indices, 3, 2, &colors);
        assert_eq!(to_dmc_indices(&img, &colors).unwrap(), indices);
    }

    #[test]
    fn white_in_oklab_has_lightness_one() {
        let lab = srgb_to_oklab([255, 255, 255]);
        assert!((lab[0] - 1.0).abs() < 1e-3);
        assert!(lab[1].abs() < 1e-3 && lab[2].abs() < 1e-3);
    }

    #[test]
    fn black_and_white_are_far_apart() {
        assert!(oklab_distance([0, 0, 0], [255, 255, 255]) > 0.99);
        assert_eq!(oklab_distance([10, 20, 30], [10, 20, 30]), 0.0);
    }

    #[test]
    fn pixel_outside_palette_is_an_error() {
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        assert!(to_dmc_indices(&img, &palette()).is_err());
    }
}