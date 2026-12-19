pub(crate) fn largest_rectangle(
    width: usize,
    height: usize,
    inside: &[bool],
) -> Option<[usize; 4]> {
    if width == 0 || height == 0 || inside.len() != width * height {
        return None;
    }
    let mut heights = vec![0usize; width];
    let mut best: Option<([usize; 4], usize)> = None;
    let mut stack = Vec::with_capacity(width + 1);
    for y in 0..height {
        for x in 0..width {
            heights[x] = if inside[y * width + x] {
                heights[x] + 1
            } else {
                0
            };
        }
        stack.clear();
        for x in 0..=width {
            let current = if x < width { heights[x] } else { 0 };
            while let Some(&top) = stack.last() {
                if heights[top] < current {
                    break;
                }
                stack.pop();
                let tall = heights[top];
                let left = stack.last().map_or(0, |&index| index + 1);
                let area = tall * (x - left);
                if area > 0 && best.is_none_or(|(_, best_area)| area > best_area) {
                    best = Some(([left, y + 1 - tall, x, y + 1], area));
                }
            }
            stack.push(x);
        }
    }
    best.map(|(rectangle, _)| rectangle)
}

pub(crate) fn erode(width: usize, height: usize, inside: &[bool]) -> Vec<bool> {
    (0..width * height)
        .map(|index| {
            let x = index % width;
            let y = index / width;
            x > 0
                && y > 0
                && x + 1 < width
                && y + 1 < height
                && (y - 1..=y + 1).all(|yy| (x - 1..=x + 1).all(|xx| inside[yy * width + xx]))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_largest_covered_rectangle() {
        let inside = vec![
            true, true, true, false, true, true, true, true, true, true, true, true, false, true,
            true, true,
        ];
        assert_eq!(largest_rectangle(4, 4, &inside), Some([0, 0, 3, 3]));
    }

    #[test]
    fn rejects_empty_coverage() {
        assert_eq!(largest_rectangle(2, 2, &[false; 4]), None);
    }
}
