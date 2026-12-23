use num_complex::Complex64;

use crate::SolverError;

/// Solve a sparse real linear system `A * x = b` using `faer` sparse LU with partial pivoting.
/// Used automatically by Newton-Raphson load flow for larger grids (`dim >= 40`) to hit `< 1 s` on 1,000+ buses.
pub fn solve_real_sparse(triplets: &[(usize, usize, f64)], b: &[f64], n: usize) -> Result<Vec<f64>, SolverError> {
    use faer::linalg::solvers::Solve;
    use faer::sparse::{SparseColMat, Triplet};
    use faer::Col;

    let ts: Vec<Triplet<usize, usize, f64>> = triplets
        .iter()
        .map(|&(r, c, v)| Triplet::new(r, c, v))
        .collect();
    let mat = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &ts)
        .map_err(|_| SolverError::SingularMatrix(0))?;
    let lu = mat.sp_lu().map_err(|_| SolverError::SingularMatrix(0))?;
    let rhs = Col::from_fn(n, |i| b[i]);
    let x = lu.solve(&rhs);
    Ok((0..n).map(|i| x[i]).collect())
}

/// Solve real linear system A * x = b using Gaussian elimination with partial pivoting.
pub fn solve_real(a: &[f64], b: &[f64], n: usize) -> Result<Vec<f64>, SolverError> {
    let mut m = a.to_vec();
    let mut rhs = b.to_vec();

    for col in 0..n {
        let mut pivot_row = col;
        let mut max_val = m[col * n + col].abs();
        for row in (col + 1)..n {
            let v = m[row * n + col].abs();
            if v > max_val {
                max_val = v;
                pivot_row = row;
            }
        }
        if max_val < 1e-14 {
            return Err(SolverError::SingularMatrix(col));
        }
        if pivot_row != col {
            for k in col..n {
                m.swap(col * n + k, pivot_row * n + k);
            }
            rhs.swap(col, pivot_row);
        }

        let pivot = m[col * n + col];
        for row in (col + 1)..n {
            let entry = m[row * n + col];
            if entry.abs() < 1e-18 {
                m[row * n + col] = 0.0;
                continue; // sparse-aware: skip zero elimination rows
            }
            let factor = entry / pivot;
            m[row * n + col] = 0.0;
            for k in (col + 1)..n {
                let pv = m[col * n + k];
                if pv.abs() > 1e-18 {
                    m[row * n + k] -= factor * pv;
                }
            }
            rhs[row] -= factor * rhs[col];
        }
    }

    let mut x = vec![0.0; n];
    for row in (0..n).rev() {
        let mut sum = rhs[row];
        for k in (row + 1)..n {
            sum -= m[row * n + k] * x[k];
        }
        x[row] = sum / m[row * n + row];
    }
    Ok(x)
}

/// Compute the diagonal entries of `A^{-1}` for a complex sparse matrix using `faer` sparse LU.
/// Dramatically faster than dense Gauss-Jordan (`O(n^3)`) for Short Circuit and Harmonics on
/// large grids (`n >= 40`).
pub fn invert_complex_diag_sparse(a: &[Complex64], n: usize) -> Result<Vec<Complex64>, SolverError> {
    use faer::linalg::solvers::Solve;
    use faer::sparse::{SparseColMat, Triplet};
    use faer::{c64, Col};

    let mut triplets = Vec::with_capacity(n * 4);
    for r in 0..n {
        for c in 0..n {
            let v = a[r * n + c];
            if v.norm() > 1e-18 {
                triplets.push(Triplet::new(r, c, c64::new(v.re, v.im)));
            }
        }
    }
    let mat = SparseColMat::<usize, c64>::try_new_from_triplets(n, n, &triplets)
        .map_err(|_| SolverError::SingularMatrix(0))?;
    let lu = mat.sp_lu().map_err(|_| SolverError::SingularMatrix(0))?;

    let mut diag = Vec::with_capacity(n);
    for i in 0..n {
        let rhs = Col::from_fn(n, |r| if r == i { c64::new(1.0, 0.0) } else { c64::new(0.0, 0.0) });
        let x = lu.solve(&rhs);
        let d = x[i];
        diag.push(Complex64::new(d.re, d.im));
    }
    Ok(diag)
}

/// Invert a complex square matrix using Gauss-Jordan elimination with partial pivoting.
pub fn invert_complex(a: &[Complex64], n: usize) -> Result<Vec<Complex64>, SolverError> {
    let mut m = a.to_vec();
    let mut inv = vec![Complex64::new(0.0, 0.0); n * n];
    for i in 0..n {
        inv[i * n + i] = Complex64::new(1.0, 0.0);
    }

    for col in 0..n {
        let mut pivot_row = col;
        let mut max_val = m[col * n + col].norm();
        for row in (col + 1)..n {
            let v = m[row * n + col].norm();
            if v > max_val {
                max_val = v;
                pivot_row = row;
            }
        }
        if max_val < 1e-14 {
            return Err(SolverError::SingularMatrix(col));
        }
        if pivot_row != col {
            for k in 0..n {
                m.swap(col * n + k, pivot_row * n + k);
                inv.swap(col * n + k, pivot_row * n + k);
            }
        }

        let pivot = m[col * n + col];
        for k in 0..n {
            m[col * n + k] /= pivot;
            inv[col * n + k] /= pivot;
        }

        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = m[row * n + col];
            if factor.norm() < 1e-18 {
                continue;
            }
            for k in 0..n {
                let mv = m[col * n + k];
                let iv = inv[col * n + k];
                m[row * n + k] -= factor * mv;
                inv[row * n + k] -= factor * iv;
            }
        }
    }

    Ok(inv)
}
