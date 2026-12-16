//! Conversions entre les unités de l'atelier et le SI.

/// Accélération de la pesanteur (m/s²).
pub const GRAVITY: f64 = 9.81;

/// 1 bar en pascals.
pub const BAR: f64 = 1.0e5;

pub fn bar_to_pa(bar: f64) -> f64 {
    bar * BAR
}

pub fn pa_to_bar(pa: f64) -> f64 {
    pa / BAR
}

/// L/min → m³/s.
pub fn lpm_to_m3s(lpm: f64) -> f64 {
    lpm / 60_000.0
}

/// m³/s → L/min.
pub fn m3s_to_lpm(m3s: f64) -> f64 {
    m3s * 60_000.0
}

/// cm³ → m³.
pub fn cm3_to_m3(cm3: f64) -> f64 {
    cm3 * 1.0e-6
}

/// mm² → m².
pub fn mm2_to_m2(mm2: f64) -> f64 {
    mm2 * 1.0e-6
}

/// tr/min → rad/s.
pub fn rpm_to_rad_s(rpm: f64) -> f64 {
    rpm * std::f64::consts::TAU / 60.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips() {
        assert!((pa_to_bar(bar_to_pa(100.0)) - 100.0).abs() < 1e-12);
        assert!((m3s_to_lpm(lpm_to_m3s(6.9)) - 6.9).abs() < 1e-12);
    }

    #[test]
    fn rpm() {
        assert!((rpm_to_rad_s(60.0) - std::f64::consts::TAU).abs() < 1e-12);
    }
}
