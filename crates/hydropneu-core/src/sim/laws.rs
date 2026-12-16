//! Lois des composants (docs/CADRAGE.md §3.3), en unités SI.
//!
//! Toutes les lois sont continues : Newton converge sans traitement
//! d'événement. Les valeurs non réglables par l'étudiant (sections maximales
//! des clapets, gradients de surpression…) sont ici, en constantes nommées.

/// Masse volumique de l'huile HLP 46 (kg/m³).
pub const RHO: f64 = 870.0;
/// Module de compressibilité effectif (huile + flexibles), Pa.
pub const BULK_MODULUS: f64 = 1.2e9;
/// Coefficient de débit des orifices.
pub const CD: f64 = 0.7;
/// Écart de pression sous lequel un orifice devient laminaire (Pa).
const LAMINAR_DP: f64 = 2.0e3;

/// Volume d'huile d'une conduite et de ses raccords (m³).
pub const PIPE_VOLUME: f64 = 0.05e-3;
/// Volume mort d'une chambre de vérin (m³).
pub const DEAD_VOLUME: f64 = 0.02e-3;
/// Pression de début de cavitation (relative, Pa) : en dessous, l'huile
/// dégaze et la vapeur occupe le volume que le circuit ne remplit plus.
pub const CAVITATION_PA: f64 = -0.8e5;
/// Vide absolu (relatif, Pa) : la pression n'y descend jamais.
const VACUUM_PA: f64 = -1.0e5;
/// Au-delà, prolongement linéaire (Newton peut y passer en cours d'itération).
const VACUUM_FLOOR_PA: f64 = -0.995e5;
/// Échelle du volume de vapeur rapporté au volume du nœud.
const VAPOUR_SCALE: f64 = 0.1;

/// Section de passage d'un distributeur ouvert (m²).
pub const VALVE_AREA: f64 = 20.0e-6;
/// Section maximale d'un clapet de pression ouvert (m²).
pub const PRESSURE_VALVE_AREA: f64 = 20.0e-6;
/// Surpression pour ouvrir en grand un limiteur ou un clapet de séquence (Pa).
pub const PRESSURE_OVERRIDE: f64 = 10.0e5;
/// Section d'un clapet anti-retour ouvert (m²).
pub const CHECK_AREA: f64 = 30.0e-6;
/// Plage d'ouverture d'un clapet anti-retour (Pa).
pub const CHECK_BAND: f64 = 0.5e5;
/// Δp maintenu par la balance d'un régulateur de débit (Pa).
pub const REGULATOR_DP: f64 = 7.0e5;
/// Perte de charge d'un filtre propre à son débit nominal (Pa).
pub const FILTER_DP: f64 = 0.2e5;

/// Masse de l'équipage mobile d'un vérin sans charge (kg).
pub const PISTON_MASS: f64 = 10.0;
/// Frottement visqueux d'un vérin (N·s/m) et frottement sec (N).
pub const VISCOUS_FRICTION: f64 = 2000.0;
pub const DRY_FRICTION: f64 = 100.0;
/// Raideur des butées de fin de course (N/m).
pub const STOP_STIFFNESS: f64 = 1.0e8;
/// Inertie d'un moteur hydraulique et de sa charge (kg·m²).
pub const MOTOR_INERTIA: f64 = 0.02;
/// Frottement visqueux d'un moteur hydraulique (N·m·s/rad).
pub const MOTOR_DAMPING: f64 = 0.01;
/// Exposant polytropique du gaz d'un accumulateur.
pub const POLYTROPIC: f64 = 1.4;

/// Débit au travers d'un orifice de section `area` sous `dp` (de l'amont
/// vers l'aval si positif). Turbulent, régularisé en laminaire près de 0.
pub fn orifice(area: f64, dp: f64) -> f64 {
    if area <= 0.0 {
        return 0.0;
    }
    CD * area * (2.0 / RHO).sqrt() * dp / (dp * dp + LAMINAR_DP * LAMINAR_DP).powf(0.25)
}

/// Ouverture relative (0 à 1) d'un clapet qui commence à s'ouvrir à `start`
/// et est grand ouvert à `start + band`.
pub fn opening(value: f64, start: f64, band: f64) -> f64 {
    ((value - start) / band).clamp(0.0, 1.0)
}

/// Frottement d'un équipage mobile à la vitesse `v` : visqueux et sec lissé.
pub fn friction(v: f64) -> f64 {
    VISCOUS_FRICTION * v + DRY_FRICTION * (v / 1.0e-3).tanh()
}

/// Effort des butées (positif vers la sortie de tige) hors de [0, course].
pub fn stop_force(x: f64, v: f64, stroke: f64, mass: f64) -> f64 {
    let damping = 2.0 * (STOP_STIFFNESS * mass).sqrt();
    if x < 0.0 {
        -STOP_STIFFNESS * x - damping * v.min(0.0)
    } else if x > stroke {
        -STOP_STIFFNESS * (x - stroke) - damping * v.max(0.0)
    } else {
        0.0
    }
}

/// Volume d'huile « stocké » par compressibilité dans un nœud de volume
/// `volume` à la pression `p` (m³). Sous le seuil de cavitation, le volume
/// de vapeur croît sans limite à l'approche du vide : la pression y tend
/// sans jamais l'atteindre.
pub fn stored_volume(volume: f64, p: f64) -> f64 {
    let c = volume / BULK_MODULUS;
    if p >= CAVITATION_PA {
        return c * p;
    }
    let vapour = |p: f64| VAPOUR_SCALE * (CAVITATION_PA - p) / (p - VACUUM_PA);
    let fraction = if p > VACUUM_FLOOR_PA {
        vapour(p)
    } else {
        let slope = VAPOUR_SCALE * (CAVITATION_PA - VACUUM_PA) / (VACUUM_FLOOR_PA - VACUUM_PA).powi(2);
        vapour(VACUUM_FLOOR_PA) + slope * (VACUUM_FLOOR_PA - p)
    };
    c * CAVITATION_PA - volume * fraction
}

/// Volume d'huile dans un accumulateur à gaz (m³) à la pression `p`.
pub fn accumulator_oil(volume: f64, precharge: f64, p: f64) -> f64 {
    // Pressions absolues pour la loi des gaz.
    let (p0, pa) = (precharge + 1.0e5, p + 1.0e5);
    if pa <= p0 {
        return 0.0;
    }
    volume * (1.0 - (p0 / pa).powf(1.0 / POLYTROPIC))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orifice_is_turbulent_far_from_zero_and_odd() {
        let a = 10.0e-6;
        let dp = 10.0e5;
        let turbulent = CD * a * (2.0 * dp / RHO).sqrt();
        assert!((orifice(a, dp) - turbulent).abs() / turbulent < 1e-3);
        assert_eq!(orifice(a, -dp), -orifice(a, dp));
        assert_eq!(orifice(a, 0.0), 0.0);
        assert_eq!(orifice(0.0, dp), 0.0);
    }

    #[test]
    fn stops_push_back_inside_the_stroke() {
        assert!(stop_force(-1e-4, 0.0, 0.5, 10.0) > 0.0);
        assert!(stop_force(0.5001, 0.0, 0.5, 10.0) < 0.0);
        assert_eq!(stop_force(0.2, 0.1, 0.5, 10.0), 0.0);
    }

    #[test]
    fn stored_volume_is_continuous_and_increasing() {
        let v = 1.0e-4;
        let mut last = f64::MIN;
        for i in 0..=400 {
            let p = -1.05e5 + i as f64 * 1.0e3;
            let s = stored_volume(v, p);
            assert!(s > last, "{p}");
            last = s;
        }
        let eps = 1.0;
        assert!((stored_volume(v, CAVITATION_PA + eps) - stored_volume(v, CAVITATION_PA - eps)).abs() < 1e-9);
        // Raccord du prolongement : continu (pente très forte près du vide).
        let eps = 1.0e-4;
        assert!((stored_volume(v, VACUUM_FLOOR_PA + eps) - stored_volume(v, VACUUM_FLOOR_PA - eps)).abs() < 1e-6);
    }

    #[test]
    fn accumulator_fills_above_its_precharge() {
        assert_eq!(accumulator_oil(1e-3, 30e5, 20e5), 0.0);
        let v = accumulator_oil(1e-3, 30e5, 100e5);
        assert!(v > 0.0 && v < 1e-3);
    }
}
