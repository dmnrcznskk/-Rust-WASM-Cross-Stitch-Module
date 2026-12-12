use crate::processing::dmc::{oklab_distance, DmcColor};

pub fn majority_filter(
    indices: &[u16],
    width: usize,
    height: usize,
    colors: &[DmcColor],
    max_delta: f32,
) -> Vec<u16> {
    let mut result = indices.to_vec();

    for y in 0..height {
        for x in 0..width {
            let own = indices[y * width + x];

            let mut beside: Vec<u16> = Vec::with_capacity(4);
            if x > 0 {
                beside.push(indices[y * width + x - 1]);
            }
            if x + 1 < width {
                beside.push(indices[y * width + x + 1]);
            }
            if y > 0 {
                beside.push(indices[(y - 1) * width + x]);
            }
            if y + 1 < height {
                beside.push(indices[(y + 1) * width + x]);
            }
            if beside.contains(&own) {
                continue;
            }

            let mut neighbours: Vec<(u16, u32)> = Vec::with_capacity(8);
            for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    let value = indices[ny * width + nx];
                    if value == own {
                        continue;
                    }
                    match neighbours.iter_mut().find(|(v, _)| *v == value) {
                        Some(entry) => entry.1 += 1,
                        None => neighbours.push((value, 1)),
                    }
                }
            }

            let mut best: Option<(u16, u32)> = None;
            for &(value, count) in &neighbours {
                if best.map_or(true, |(_, best_count)| count > best_count) {
                    best = Some((value, count));
                }
            }

            if let Some((winner, count)) = best {
                let delta = oklab_distance(colors[own as usize].rgb, colors[winner as usize].rgb);
                if count >= 2 && delta < max_delta {
                    result[y * width + x] = winner;
                }
            }
        }
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grays() -> Vec<DmcColor> {
        (0..10u8)
            .map(|i| DmcColor {
                dmc_code: i.to_string(),
                color_name: i.to_string(),
                rgb: [i * 25, i * 25, i * 25],
            })
            .collect()
    }

    fn filter(input: &[u16], w: usize, h: usize) -> Vec<u16> {
        majority_filter(input, w, h, &grays(), 1.0)
    }

    #[test]
    fn lone_stitch_in_the_middle_is_replaced() {
        let input = vec![1, 1, 1, 1, 2, 1, 1, 1, 1];
        assert_eq!(filter(&input, 3, 3), vec![1; 9]);
    }

    #[test]
    fn uniform_image_stays_the_same() {
        let input = vec![5; 12];
        assert_eq!(filter(&input, 4, 3), input);
    }

    #[test]
    fn tie_keeps_original_value() {
        let input = vec![1, 2];
        assert_eq!(filter(&input, 2, 1), input);
    }

    #[test]
    fn no_new_values_appear() {
        let input = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        let output = filter(&input, 3, 3);
        assert!(output.iter().all(|v| input.contains(v)));
    }

    #[test]
    fn single_row_is_handled() {
        let input = vec![1, 1, 2, 1, 1];
        assert_eq!(filter(&input, 5, 1), vec![1; 5]);
    }

    #[test]
    fn horizontal_line_one_stitch_wide_survives() {
        let input = vec![
            0, 0, 0, 0, 0,
            1, 1, 1, 1, 1,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(filter(&input, 5, 3), input);
    }

    #[test]
    fn high_contrast_diagonal_line_survives() {
        let input = vec![
            0, 9, 9, 9,
            9, 0, 9, 9,
            9, 9, 0, 9,
            9, 9, 9, 0,
        ];
        assert_eq!(majority_filter(&input, 4, 4, &grays(), 0.1), input);
    }

    #[test]
    fn low_contrast_stitches_touching_only_by_corner_are_replaced() {
        let input = vec![
            9, 9, 9, 9,
            9, 8, 9, 9,
            9, 9, 8, 9,
            9, 9, 9, 9,
        ];
        assert_eq!(majority_filter(&input, 4, 4, &grays(), 0.1), vec![9; 16]);
    }

    #[test]
    fn corner_of_small_block_survives() {
        let input = vec![
            0, 0, 0, 0,
            0, 1, 1, 0,
            0, 1, 1, 0,
            0, 0, 0, 0,
        ];
        assert_eq!(filter(&input, 4, 4), input);
    }

    #[test]
    fn lone_high_contrast_stitch_survives() {
        let input = vec![9, 9, 9, 9, 0, 9, 9, 9, 9];
        assert_eq!(majority_filter(&input, 3, 3, &grays(), 0.1), input);
    }

    #[test]
    fn lone_low_contrast_stitch_is_replaced() {
        let input = vec![9, 9, 9, 9, 8, 9, 9, 9, 9];
        assert_eq!(majority_filter(&input, 3, 3, &grays(), 0.1), vec![9; 9]);
    }
}