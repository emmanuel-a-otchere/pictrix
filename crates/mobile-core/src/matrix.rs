//! Fixed-size, row-major `f32` matrix helpers for the color pipeline.
//!
//! Ported from CalibRaw's `matrix.rs`.

pub type Matrix3 = [[f32; 3]; 3];

pub const IDENTITY3: Matrix3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Multiply two matrices: `left` is ROWS×INNER, `right` is INNER×COLUMNS.
pub fn multiply<const ROWS: usize, const INNER: usize, const COLUMNS: usize>(
    left: [[f32; INNER]; ROWS],
    right: [[f32; COLUMNS]; INNER],
) -> [[f32; COLUMNS]; ROWS] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            (0..INNER).fold(0.0, |sum, index| {
                sum + left[row][index] * right[index][column]
            })
        })
    })
}

/// Multiplies `matrix` by the column vector `vector`.
pub fn transform<const ROWS: usize, const COLUMNS: usize>(
    matrix: [[f32; COLUMNS]; ROWS],
    vector: [f32; COLUMNS],
) -> [f32; ROWS] {
    matrix.map(|row| (0..COLUMNS).fold(0.0, |sum, index| sum + row[index] * vector[index]))
}

/// Linear interpolation between two matrices.
pub fn lerp<const ROWS: usize, const COLUMNS: usize>(
    start: [[f32; COLUMNS]; ROWS],
    end: [[f32; COLUMNS]; ROWS],
    amount: f32,
) -> [[f32; COLUMNS]; ROWS] {
    std::array::from_fn(|row| {
        std::array::from_fn(|column| {
            start[row][column] + (end[row][column] - start[row][column]) * amount
        })
    })
}

/// Gauss-Jordan inverse with partial pivoting, computed in `f64` so that
/// poorly conditioned camera matrices keep their precision. Returns `None`
/// for singular or non-finite input.
pub fn invert<const N: usize>(matrix: [[f32; N]; N]) -> Option<[[f32; N]; N]> {
    let mut reduced = matrix.map(|row| row.map(f64::from));
    let mut inverse: [[f64; N]; N] =
        std::array::from_fn(|row| std::array::from_fn(|column| f64::from(row == column)));

    for pivot in 0..N {
        let mut best = pivot;
        for row in pivot + 1..N {
            if reduced[row][pivot].abs() > reduced[best][pivot].abs() {
                best = row;
            }
        }
        if !reduced[best][pivot].is_finite() || reduced[best][pivot].abs() < 1e-14 {
            return None;
        }
        reduced.swap(pivot, best);
        inverse.swap(pivot, best);

        let divisor = reduced[pivot][pivot];
        for value in reduced[pivot].iter_mut().chain(&mut inverse[pivot]) {
            *value /= divisor;
        }
        for row in 0..N {
            if row == pivot {
                continue;
            }
            let factor = reduced[row][pivot];
            if factor == 0.0 {
                continue;
            }
            for col in 0..N {
                reduced[row][col] -= factor * reduced[pivot][col];
                inverse[row][col] -= factor * inverse[pivot][col];
            }
        }
    }

    let result = inverse.map(|row| row.map(|v| v as f32));
    if result.iter().flatten().all(|v| v.is_finite()) {
        Some(result)
    } else {
        None
    }
}

/// Transpose a square matrix.
pub fn transpose<const N: usize>(matrix: [[f32; N]; N]) -> [[f32; N]; N] {
    std::array::from_fn(|row| std::array::from_fn(|col| matrix[col][row]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identity_transform() {
        let v = [1.0, 2.0, 3.0];
        let result = transform(IDENTITY3, v);
        assert_eq!(result, v);
    }

    #[test]
    fn test_multiply_identity() {
        let m: Matrix3 = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]];
        let result = multiply(m, IDENTITY3);
        assert_eq!(result, m);
    }

    #[test]
    fn test_invert_identity() {
        let inv = invert(IDENTITY3).unwrap();
        assert_eq!(inv, IDENTITY3);
    }

    #[test]
    fn test_invert_roundtrip() {
        let m: Matrix3 = [[2.0, 0.0, 0.0], [0.0, 4.0, 0.0], [0.0, 0.0, 5.0]];
        let inv = invert(m).unwrap();
        let result = multiply(m, inv);
        for (r, row) in result.iter().enumerate() {
            for (c, val) in row.iter().enumerate() {
                let expected = if r == c { 1.0 } else { 0.0 };
                assert!((val - expected).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn test_invert_singular() {
        let singular: Matrix3 = [[1.0, 2.0, 3.0], [2.0, 4.0, 6.0], [1.0, 2.0, 3.0]];
        assert!(invert(singular).is_none());
    }

    #[test]
    fn test_transpose() {
        let m: Matrix3 = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 9.0]];
        let t = transpose(m);
        assert_eq!(t[0], [1.0, 4.0, 7.0]);
        assert_eq!(t[1], [2.0, 5.0, 8.0]);
        assert_eq!(t[2], [3.0, 6.0, 9.0]);
    }

    #[test]
    fn test_lerp() {
        let a: Matrix3 = IDENTITY3;
        let b: Matrix3 = [[3.0, 3.0, 3.0], [3.0, 3.0, 3.0], [3.0, 3.0, 3.0]];
        let mid = lerp(a, b, 0.5);
        assert_eq!(mid[0][0], 2.0);
        assert_eq!(mid[0][1], 1.5);
    }

    #[test]
    fn test_rectangular_multiply_and_transform() {
        let left = [[1.0, 2.0, 3.0], [4.0, 5.0, 6.0]];
        let right = [[7.0, 8.0], [9.0, 10.0], [11.0, 12.0]];
        assert_eq!(multiply(left, right), [[58.0, 64.0], [139.0, 154.0]]);
        assert_eq!(transform(left, [2.0, 3.0, 4.0]), [20.0, 47.0]);
    }

    #[test]
    fn test_invert_with_partial_pivoting() {
        let matrix = [[0.0, 2.0, 1.0], [1.0, 0.0, 3.0], [4.0, 5.0, 6.0]];
        let inverse = invert(matrix).unwrap();
        let identity = multiply(matrix, inverse);
        for (row, row_index) in identity.iter().zip(0..) {
            for (value, column_index) in row.iter().zip(0..) {
                let expected = if row_index == column_index { 1.0 } else { 0.0 };
                assert!((value - expected).abs() < 1e-5);
            }
        }
    }

    #[test]
    fn test_invert_rejects_non_finite_input() {
        assert!(invert([[1.0, f32::NAN], [0.0, 1.0]]).is_none());
        assert!(invert([[1.0, 0.0], [f32::INFINITY, 1.0]]).is_none());
    }
}
