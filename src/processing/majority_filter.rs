pub fn majority_filter(indices: &[u16], width: usize, height: usize) -> Vec<u16> {
    let mut result = indices.to_vec();

    for y in 0..height {
        for x in 0..width {
            let own = indices[y * width + x];
            let mut neighbours: Vec<(u16, u32)> = Vec::with_capacity(8);
            let mut has_same_neighbour = false;

            'scan: for ny in y.saturating_sub(1)..=(y + 1).min(height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(width - 1) {
                    if nx == x && ny == y {
                        continue;
                    }
                    let value = indices[ny * width + nx];
                    if value == own {
                        has_same_neighbour = true;
                        break 'scan;
                    }
                    match neighbours.iter_mut().find(|(v, _)| *v == value) {
                        Some(entry) => entry.1 += 1,
                        None => neighbours.push((value, 1)),
                    }
                }
            }

            if has_same_neighbour {
                continue;
            }

            let mut best: Option<(u16, u32)> = None;
            for &(value, count) in &neighbours {
                if best.map_or(true, |(_, best_count)| count > best_count) {
                    best = Some((value, count));
                }
            }

            if let Some((winner, count)) = best {
                if count >= 2 {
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

    #[test]
    fn lone_stitch_in_the_middle_is_replaced() {
        let input = vec![1, 1, 1, 1, 2, 1, 1, 1, 1];
        let output = majority_filter(&input, 3, 3);
        assert_eq!(output, vec![1; 9]);
    }

    #[test]
    fn uniform_image_stays_the_same() {
        let input = vec![5; 12];
        assert_eq!(majority_filter(&input, 4, 3), input);
    }

    #[test]
    fn tie_keeps_original_value() {
        let input = vec![1, 2];
        assert_eq!(majority_filter(&input, 2, 1), input);
    }

    #[test]
    fn no_new_values_appear() {
        let input = vec![1, 2, 3, 4, 5, 6, 7, 8, 9];
        let output = majority_filter(&input, 3, 3);
        assert!(output.iter().all(|v| input.contains(v)));
    }

    #[test]
    fn single_row_is_handled() {
        let input = vec![1, 1, 2, 1, 1];
        assert_eq!(majority_filter(&input, 5, 1), vec![1; 5]);
    }

    #[test]
    fn horizontal_line_one_stitch_wide_survives() {
        let input = vec![
            0, 0, 0, 0, 0,
            1, 1, 1, 1, 1,
            0, 0, 0, 0, 0,
        ];
        assert_eq!(majority_filter(&input, 5, 3), input);
    }

    #[test]
    fn diagonal_line_one_stitch_wide_survives() {
        let input = vec![
            1, 0, 0, 0,
            0, 1, 0, 0,
            0, 0, 1, 0,
            0, 0, 0, 1,
        ];
        assert_eq!(majority_filter(&input, 4, 4), input);
    }

    #[test]
    fn corner_of_small_block_survives() {
        let input = vec![
            0, 0, 0, 0,
            0, 1, 1, 0,
            0, 1, 1, 0,
            0, 0, 0, 0,
        ];
        assert_eq!(majority_filter(&input, 4, 4), input);
    }
}