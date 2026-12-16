//! Calculs sur une courbe enregistrée entre deux instants A et B : valeurs
//! lues, moyenne, extremums, pentes, réponse à un échelon (temps de montée
//! 10–90 %, temps de réponse à 5 %, dépassement).
//!
//! Les échantillons non finis (grandeur absente) sont ignorés ; les instants
//! entre deux échantillons sont interpolés linéairement.

/// Valeur interpolée à l'instant `t` (None hors de l'enregistrement ou si
/// un des deux échantillons voisins manque).
pub fn value_at(times: &[f64], values: &[f64], t: f64) -> Option<f64> {
    let n = times.len().min(values.len());
    if n == 0 || t < times[0] - 1e-12 || t > times[n - 1] + 1e-12 {
        return None;
    }
    let i = times[..n].partition_point(|x| *x < t);
    // Sur un échantillon : sa valeur, même si un voisin manque.
    if i < n && (times[i] - t).abs() <= 1e-12 {
        return Some(values[i]).filter(|v| v.is_finite());
    }
    if i == 0 {
        return Some(values[0]).filter(|v| v.is_finite());
    }
    if i >= n {
        return Some(values[n - 1]).filter(|v| v.is_finite());
    }
    let (t0, t1, v0, v1) = (times[i - 1], times[i], values[i - 1], values[i]);
    if !(v0.is_finite() && v1.is_finite()) {
        return None;
    }
    let a = if t1 > t0 { (t - t0) / (t1 - t0) } else { 1.0 };
    Some(v0 + a * (v1 - v0))
}

/// Échantillons finis de l'intervalle [ta ; tb].
fn samples(times: &[f64], values: &[f64], ta: f64, tb: f64) -> Vec<(f64, f64)> {
    let (lo, hi) = if ta <= tb { (ta, tb) } else { (tb, ta) };
    times
        .iter()
        .zip(values)
        .filter(|(t, v)| **t >= lo - 1e-12 && **t <= hi + 1e-12 && v.is_finite())
        .map(|(t, v)| (*t, *v))
        .collect()
}

/// Grandeurs d'une courbe sur un intervalle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Moyenne dans le temps (méthode des trapèzes).
    pub mean: f64,
    pub min: f64,
    pub t_min: f64,
    pub max: f64,
    pub t_max: f64,
    /// Pente de la droite qui joint les valeurs en A et en B (unité / s).
    pub slope_ab: Option<f64>,
    /// Pente de la droite des moindres carrés (unité / s).
    pub slope_fit: Option<f64>,
}

pub fn stats(times: &[f64], values: &[f64], ta: f64, tb: f64) -> Option<Stats> {
    let pts = samples(times, values, ta, tb);
    let first = *pts.first()?;
    let (mut min, mut max) = (first, first);
    for p in &pts {
        if p.1 < min.1 {
            min = *p;
        }
        if p.1 > max.1 {
            max = *p;
        }
    }
    let span = pts.last()?.0 - first.0;
    let mean = if span > 0.0 {
        pts.windows(2)
            .map(|w| (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2.0)
            .sum::<f64>()
            / span
    } else {
        first.1
    };
    let (a, b) = (ta.min(tb), ta.max(tb));
    let slope_ab = match (value_at(times, values, a), value_at(times, values, b)) {
        (Some(ya), Some(yb)) if b > a => Some((yb - ya) / (b - a)),
        _ => None,
    };
    let n = pts.len() as f64;
    let (st, sy) = pts.iter().fold((0.0, 0.0), |(st, sy), (t, y)| (st + t, sy + y));
    let (mt, my) = (st / n, sy / n);
    let (num, den) = pts.iter().fold((0.0, 0.0), |(num, den), (t, y)| {
        (num + (t - mt) * (y - my), den + (t - mt) * (t - mt))
    });
    let slope_fit = (pts.len() >= 2 && den > 0.0).then(|| num / den);
    Some(Stats {
        mean,
        min: min.1,
        t_min: min.0,
        max: max.1,
        t_max: max.0,
        slope_ab,
        slope_fit,
    })
}

/// Réponse à un échelon appliqué en A, valeur finale lue en B.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub t_start: f64,
    /// Valeur en A.
    pub initial: f64,
    /// Valeur en B, prise pour valeur finale.
    pub last: f64,
    /// Instants où la courbe passe 10 % et 90 % de l'écart.
    pub t10: Option<f64>,
    pub t90: Option<f64>,
    /// Instant à partir duquel la courbe reste à ±5 % de l'écart autour de
    /// la valeur finale (None si elle n'y reste pas avant B).
    pub t_settle: Option<f64>,
    /// Dépassement de la valeur finale, en % de l'écart (0 s'il n'y en a pas).
    pub overshoot_pct: f64,
}

impl Step {
    /// Temps de montée 10–90 % (s).
    pub fn rise_time(&self) -> Option<f64> {
        Some(self.t90? - self.t10?)
    }

    /// Temps de réponse à 5 %, compté depuis A (s).
    pub fn settling_time(&self) -> Option<f64> {
        Some(self.t_settle? - self.t_start)
    }

    /// Demi-largeur de la bande à ±5 % (unité de la courbe).
    pub fn band(&self) -> f64 {
        0.05 * (self.last - self.initial).abs()
    }
}

/// Écart relatif en dessous duquel il n'y a pas d'échelon à mesurer.
const MIN_STEP: f64 = 1e-9;

pub fn step_response(times: &[f64], values: &[f64], ta: f64, tb: f64) -> Option<Step> {
    let (a, b) = (ta.min(tb), ta.max(tb));
    let initial = value_at(times, values, a)?;
    let last = value_at(times, values, b)?;
    let delta = last - initial;
    if delta.abs() <= MIN_STEP * (1.0 + last.abs().max(initial.abs())) {
        return None;
    }
    let pts = samples(times, values, a, b);
    // Avancement normalisé : 0 en A, 1 à la valeur finale.
    let r = |y: f64| (y - initial) / delta;
    let crossing = |level: f64| -> Option<f64> {
        let mut prev: Option<(f64, f64)> = None;
        for &(t, y) in &pts {
            if r(y) >= level {
                return Some(match prev {
                    Some((tp, yp)) if r(yp) < level => {
                        let (rp, rc) = (r(yp), r(y));
                        tp + (t - tp) * (level - rp) / (rc - rp)
                    }
                    _ => t,
                });
            }
            prev = Some((t, y));
        }
        None
    };
    let band = 0.05 * delta.abs();
    let outside = |y: f64| (y - last).abs() - band;
    let t_settle = match pts.iter().rposition(|(_, y)| outside(*y) > 0.0) {
        None => Some(a),
        Some(j) if j + 1 >= pts.len() => None,
        Some(j) => {
            let ((t0, y0), (t1, y1)) = (pts[j], pts[j + 1]);
            let (e0, e1) = (outside(y0), outside(y1));
            Some(t0 + (t1 - t0) * e0 / (e0 - e1))
        }
    };
    let peak = pts.iter().map(|(_, y)| r(*y)).fold(f64::NEG_INFINITY, f64::max);
    Some(Step {
        t_start: a,
        initial,
        last,
        t10: crossing(0.1),
        t90: crossing(0.9),
        t_settle,
        overshoot_pct: ((peak - 1.0) * 100.0).max(0.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sampled(f: impl Fn(f64) -> f64, t_end: f64, dt: f64) -> (Vec<f64>, Vec<f64>) {
        let n = (t_end / dt).round() as usize;
        let times: Vec<f64> = (0..=n).map(|i| i as f64 * dt).collect();
        let values = times.iter().map(|t| f(*t)).collect();
        (times, values)
    }

    #[test]
    fn interpolates_and_skips_gaps() {
        let times = [0.0, 1.0, 2.0, 3.0];
        let values = [0.0, 10.0, f64::NAN, 30.0];
        assert_eq!(value_at(&times, &values, 0.25), Some(2.5));
        assert_eq!(value_at(&times, &values, 1.5), None);
        assert_eq!(value_at(&times, &values, 3.0), Some(30.0));
        assert_eq!(value_at(&times, &values, 3.5), None);
    }

    #[test]
    fn ramp_slope_and_mean() {
        // Tige qui sort à 14,64 mm/s (1,464 cm/s, valeur du TP).
        let (t, y) = sampled(|t| 14.64 * t, 3.0, 0.01);
        let s = stats(&t, &y, 1.0, 2.0).unwrap();
        assert!((s.slope_ab.unwrap() - 14.64).abs() < 1e-9);
        assert!((s.slope_fit.unwrap() - 14.64).abs() < 1e-9);
        assert!((s.mean - 14.64 * 1.5).abs() < 1e-9);
        assert_eq!((s.min, s.max), (14.64, 29.28));
        // A et B dans l'autre ordre : même résultat.
        assert_eq!(stats(&t, &y, 2.0, 1.0), Some(s));
    }

    #[test]
    fn first_order_response() {
        // y = 100 (1 - exp(-t/τ)), τ = 0,2 s : tr5 % = τ ln 20 ≈ 3τ, tm = τ ln 9.
        let tau = 0.2;
        let (t, y) = sampled(|t| 100.0 * (1.0 - (-t / tau).exp()), 4.0, 0.001);
        let s = step_response(&t, &y, 0.0, 4.0).unwrap();
        let tr5 = tau * (0.05f64 / (1.0 - (-4.0f64 / tau).exp())).ln().abs();
        assert!((s.settling_time().unwrap() - tr5).abs() < 2e-3, "{s:?}");
        assert!((s.settling_time().unwrap() - 3.0 * tau).abs() < 0.01);
        assert!((s.rise_time().unwrap() - tau * 9f64.ln()).abs() < 2e-3, "{s:?}");
        assert_eq!(s.overshoot_pct, 0.0);
        // Échelon descendant : mêmes durées.
        let down: Vec<f64> = y.iter().map(|v| 50.0 - v).collect();
        let d = step_response(&t, &down, 0.0, 4.0).unwrap();
        assert!((d.settling_time().unwrap() - s.settling_time().unwrap()).abs() < 1e-9);
        assert!((d.rise_time().unwrap() - s.rise_time().unwrap()).abs() < 1e-9);
    }

    #[test]
    fn second_order_overshoot_and_settling() {
        // ζ = 0,3, ωn = 10 rad/s : dépassement exp(-πζ/√(1-ζ²)) ≈ 37,2 %.
        let (z, wn) = (0.3f64, 10.0f64);
        let wd = wn * (1.0 - z * z).sqrt();
        let phi = (1.0 - z * z).sqrt().atan2(z);
        let f = |t: f64| 1.0 - (-z * wn * t).exp() / (1.0 - z * z).sqrt() * (wd * t + phi).sin();
        let (t, y) = sampled(f, 5.0, 0.0005);
        let s = step_response(&t, &y, 0.0, 5.0).unwrap();
        let expected = 100.0 * (-std::f64::consts::PI * z / (1.0 - z * z).sqrt()).exp();
        assert!((s.overshoot_pct - expected).abs() < 0.1, "{s:?}");
        // Réglé avant 3/(ζ ωn) = 1 s environ, après le premier pic.
        let ts = s.settling_time().unwrap();
        assert!(ts > 0.5 && ts < 1.2, "{ts}");
    }

    #[test]
    fn no_step_no_settling() {
        let (t, y) = sampled(|_| 7.0, 1.0, 0.01);
        assert_eq!(step_response(&t, &y, 0.0, 1.0), None);
        // Une rampe n'entre dans la bande qu'à la fin : B mal placé, le
        // temps de réponse vaut presque toute la durée A→B.
        let (t, y) = sampled(|t| t, 1.0, 0.01);
        let s = step_response(&t, &y, 0.0, 1.0).unwrap();
        assert!((s.settling_time().unwrap() - 0.95).abs() < 1e-9, "{s:?}");
    }
}
