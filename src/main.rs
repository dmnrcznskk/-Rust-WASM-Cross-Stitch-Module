use std::time::Instant;

use prototype::processing::aggregation::{stitch_grid, PatternStyle};
use prototype::processing::image_io::{load_and_resize, CanvaProperties};
use prototype::processing::majority_filter::majority_filter;
use prototype::processing::{dmc, image_io};

fn count_colors(img: &image::RgbaImage) -> usize {
    img.pixels()
        .map(|p| [p[0], p[1], p[2]])
        .collect::<std::collections::HashSet<_>>()
        .len()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = Instant::now();

    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        return Err("użycie: cargo run --release -- <obraz w test_images/> <szerokość_w_ściegach> [liczba_kolorów] [zdjecie|grafika]".into());
    }
    let img_name = &args[1];
    let target_width: u32 = args[2]
        .parse()
        .map_err(|_| format!("szerokość musi być liczbą ściegów, dostałem: {}", args[2]))?;
    let colors_count: u8 = match args.get(3) {
        Some(s) => s
            .parse()
            .map_err(|_| format!("liczba kolorów musi być liczbą, dostałem: {s}"))?,
        None => 30,
    };
    if colors_count < 2 {
        return Err("liczba kolorów musi być od 2 do 255".into());
    }
    let style = match args.get(4).map(String::as_str) {
        None | Some("zdjecie") => PatternStyle::Photo,
        Some("grafika") => PatternStyle::Graphic,
        Some(other) => return Err(format!("tryb musi być 'zdjecie' albo 'grafika', dostałem: {other}").into()),
    };

    let full_path = format!("test_images/{img_name}");
    let stem = std::path::Path::new(img_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("wynik");
    let out_filtered = format!("test_images/processed_images/{stem}.png");
    let out_unfiltered = format!("test_images/processed_images/{stem}_bez_filtra.png");

    let canva_prop = CanvaProperties::from_stitches(target_width, None).ok_or("Invalid canva size")?;
    let k = 8;
    let img = load_and_resize(&full_path, canva_prop, true, k)?;
    let quantized = stitch_grid(&img, k, colors_count, style)?;

    let colors = dmc::load_palette("dmc_palette.csv")?;
    let mapped = dmc::map_to_palette(&quantized, &colors, 0.05, 0.04);

    let (width, height) = mapped.dimensions();
    let indices = dmc::to_dmc_indices(&mapped, &colors)?;
    let filtered = majority_filter(&indices, width as usize, height as usize, &colors, 0.1);
    let filtered_img = dmc::indices_to_image(&filtered, width, height, &colors);

    image_io::save(&mapped, &out_unfiltered)?;
    image_io::save(&filtered_img, &out_filtered)?;

    let changed = indices.iter().zip(&filtered).filter(|(a, b)| a != b).count();

    println!("{:?}", start.elapsed());
    println!("tryb: {style:?}");
    println!("wzór: {width}x{height} ściegów");
    println!("po quantize: {}", count_colors(&quantized));
    println!("po DMC: {}", count_colors(&mapped));
    println!("po filtrze: {} (filtr zmienił {changed} ściegów)", count_colors(&filtered_img));
    println!("zapisano: {out_filtered}");
    println!("zapisano: {out_unfiltered}");

    Ok(())
}