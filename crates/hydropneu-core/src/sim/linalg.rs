//! Résolution d'un système linéaire dense (décomposition LU, pivot partiel).
//!
//! Les circuits du TP ont quelques dizaines d'inconnues : une matrice dense
//! suffit largement.

/// Résout `a · x = b` ; `a` (n × n, par lignes) et `b` sont détruits, la
/// solution est rendue dans `b`. Faux si la matrice est singulière.
pub fn solve(a: &mut [f64], b: &mut [f64]) -> bool {
    let n = b.len();
    debug_assert_eq!(a.len(), n * n);
    for k in 0..n {
        let (mut best, mut row) = (a[k * n + k].abs(), k);
        for i in k + 1..n {
            let v = a[i * n + k].abs();
            if v > best {
                best = v;
                row = i;
            }
        }
        if best < 1e-300 || !best.is_finite() {
            return false;
        }
        if row != k {
            for j in 0..n {
                a.swap(k * n + j, row * n + j);
            }
            b.swap(k, row);
        }
        let pivot = a[k * n + k];
        for i in k + 1..n {
            let f = a[i * n + k] / pivot;
            if f == 0.0 {
                continue;
            }
            for j in k..n {
                a[i * n + j] -= f * a[k * n + j];
            }
            b[i] -= f * b[k];
        }
    }
    for k in (0..n).rev() {
        let mut s = b[k];
        for j in k + 1..n {
            s -= a[k * n + j] * b[j];
        }
        b[k] = s / a[k * n + k];
    }
    b.iter().all(|v| v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solves_with_pivoting() {
        // 0·x + 2y = 4 ; 3x + y = 5 → x = 1, y = 2 (pivot nul au départ).
        let mut a = [0.0, 2.0, 3.0, 1.0];
        let mut b = [4.0, 5.0];
        assert!(solve(&mut a, &mut b));
        assert!((b[0] - 1.0).abs() < 1e-12 && (b[1] - 2.0).abs() < 1e-12);
    }

    #[test]
    fn detects_singular_matrix() {
        let mut a = [1.0, 2.0, 2.0, 4.0];
        let mut b = [1.0, 2.0];
        assert!(!solve(&mut a, &mut b));
    }
}
