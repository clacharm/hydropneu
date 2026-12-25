//! Calculs de prédétermination (ceux que fait l'étudiant à la main).
//!
//! Ils servent de référence aux tests du futur solveur : docs/CADRAGE.md §1
//! et §3.5. Unités de l'atelier en entrée et en sortie.

use std::f64::consts::PI;

use crate::units::GRAVITY;

/// Débit réel d'une pompe à cylindrée fixe (L/min).
pub fn pump_flow_lpm(displacement_cm3: f64, speed_rpm: f64, volumetric_efficiency_pct: f64) -> f64 {
    displacement_cm3 * speed_rpm * volumetric_efficiency_pct / 100.0 / 1000.0
}

/// Section d'un disque de diamètre donné (mm → cm²).
pub fn disc_area_cm2(diameter_mm: f64) -> f64 {
    let r_cm = diameter_mm / 20.0;
    PI * r_cm * r_cm
}

/// Section annulaire côté tige (cm²).
pub fn annulus_area_cm2(piston_diameter_mm: f64, rod_diameter_mm: f64) -> f64 {
    disc_area_cm2(piston_diameter_mm) - disc_area_cm2(rod_diameter_mm)
}

/// Vitesse de tige pour un débit entrant dans une chambre (cm/s).
pub fn rod_speed_cm_s(flow_lpm: f64, area_cm2: f64) -> f64 {
    flow_lpm * 1000.0 / 60.0 / area_cm2
}

/// Durée d'une course (s).
pub fn stroke_time_s(stroke_mm: f64, speed_cm_s: f64) -> f64 {
    stroke_mm / 10.0 / speed_cm_s
}

/// Pression nécessaire pour soulever une masse sur une section (bar).
pub fn pressure_to_lift_bar(mass_kg: f64, area_cm2: f64) -> f64 {
    mass_kg * GRAVITY / (area_cm2 * 1.0e-4) / 1.0e5
}

/// Effort théorique d'un vérin (N) : pression relative sur une section.
pub fn thrust_n(pressure_bar: f64, area_cm2: f64) -> f64 {
    pressure_bar * 1.0e5 * area_cm2 * 1.0e-4
}

/// Débit d'air sonique d'un étranglement de `section_mm2` sous la pression
/// relative amont, en L/min normaux (ISO 6358 : C ≈ S/5 L/(s·bar),
/// q = C · p₁ absolue).
pub fn sonic_flow_nlpm(section_mm2: f64, upstream_bar: f64) -> f64 {
    section_mm2 / 5.0 * (upstream_bar + 1.01325) * 60.0
}

/// Couple théorique d'un moteur ou d'un vérin rotatif (N·m) : Δp · V / 2π,
/// cylindrée par tour en cm³ et pression en bar.
pub fn motor_torque_nm(displacement_cm3: f64, pressure_bar: f64) -> f64 {
    pressure_bar * 1.0e5 * displacement_cm3 * 1.0e-6 / std::f64::consts::TAU
}

/// Puissance hydraulique (W).
pub fn hydraulic_power_w(pressure_bar: f64, flow_lpm: f64) -> f64 {
    pressure_bar * 1.0e5 * flow_lpm / 60_000.0
}

/// Puissance absorbée pour fournir `useful`, avec un rendement en % (même
/// unité que `useful`).
pub fn absorbed_power(useful: f64, efficiency_pct: f64) -> f64 {
    useful * 100.0 / efficiency_pct.max(1.0)
}

#[cfg(test)]
mod tests {
    //! Valeurs du TP1, montage 1 (docs/CADRAGE.md §1).
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol
    }

    #[test]
    fn pump_flow_of_montage_1() {
        // 5 cm³/tr × 1500 tr/min × 92 %
        assert!(close(pump_flow_lpm(5.0, 1500.0, 92.0), 6.9, 1e-9));
    }

    #[test]
    fn cylinder_areas() {
        assert!(close(disc_area_cm2(100.0), 78.54, 0.01));
        assert!(close(annulus_area_cm2(100.0, 40.0), 65.97, 0.01));
    }

    #[test]
    fn rod_speeds_and_stroke_time() {
        let q = pump_flow_lpm(5.0, 1500.0, 92.0);
        let out = rod_speed_cm_s(q, disc_area_cm2(100.0));
        let back = rod_speed_cm_s(q, annulus_area_cm2(100.0, 40.0));
        assert!(close(out, 1.464, 0.001));
        assert!(close(back, 1.743, 0.001));
        assert!(close(stroke_time_s(500.0, out), 34.1, 0.1));
    }

    #[test]
    fn pressure_with_5000_kg() {
        assert!(close(pressure_to_lift_bar(5000.0, disc_area_cm2(100.0)), 62.45, 0.01));
    }

    #[test]
    fn pneumatic_cylinder_and_restrictor() {
        // Ø 32 sous 6 bar : 8,04 cm² × 6 bar = 482,5 N.
        assert!(close(thrust_n(6.0, disc_area_cm2(32.0)), 482.5, 0.1));
        // 1 mm² sous 7 bar : 0,2 L/(s·bar) × 8,013 bar × 60 = 96,2 L/min.
        assert!(close(sonic_flow_nlpm(1.0, 7.0), 96.16, 0.01));
    }

    #[test]
    fn power_at_relief_setting() {
        assert!(close(hydraulic_power_w(100.0, 7.5), 1250.0, 1e-9));
    }
}
