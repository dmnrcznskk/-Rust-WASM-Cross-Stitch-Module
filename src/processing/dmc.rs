use image::RgbaImage;
use quantize_palette::palette::{Metric, Palette};
use quantize_palette::quantize::{self, AlphaMode, Dither};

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

pub fn map_to_palette(img: &RgbaImage, colors: &[DmcColor]) -> RgbaImage {
    let for_palette: Vec<[u8; 3]> = colors.iter().map(|c| c.rgb).collect();
    let palette = Palette::from_colors(for_palette);

    quantize::quantize(img, &palette, Metric::Oklab, AlphaMode::Binarize(128), Dither::None)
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

    #[test]
    fn indices_round_trip_through_image() {
        let colors = palette();
        let indices = vec![0, 1, 1, 0, 1, 0];
        let img = indices_to_image(&indices, 3, 2, &colors);
        assert_eq!(to_dmc_indices(&img, &colors).unwrap(), indices);
    }

    #[test]
    fn pixel_outside_palette_is_an_error() {
        let img = RgbaImage::from_pixel(1, 1, image::Rgba([1, 2, 3, 255]));
        assert!(to_dmc_indices(&img, &palette()).is_err());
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
}