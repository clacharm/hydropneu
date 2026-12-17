//! Lois des composants (docs/CADRAGE.md §3.3), en unités SI.
//!
//! Toutes les lois sont continues : Newton converge sans traitement
//! d'événement. Les grandeurs physiques réglables (fluide, sections internes,
//! frottements…) viennent des paramètres du montage ([`Settings`]) ; seules
//! les constantes de lissage numérique restent ici.

use crate::settings::Settings;

/// Écart de pression sous lequel un orifice devient laminaire (Pa).
const LAMINAR_DP: f64 = 2.0e3;
/// Pression de début de cavitation (relative, Pa) : en dessous, l'huile
/// dégaze et la vapeur occupe le volume que le circuit ne remplit plus.
pub const CAVITATION_PA: f64 = -0.8e5;
/// Vide absolu (relatif, Pa) : la pression n'y descend jamais.
const VACUUM_PA: f64 = -1.0e5;
/// Au-delà, prolongement linéaire (Newton peut y passer en cours d'itération).
const VACUUM_FLOOR_PA: f64 = -0.995e5;
/// Échelle du volume de vapeur rapporté au volume du nœud.
const VAPOUR_SCALE: f64 = 0.1;
/// Raideur des butées de fin de course (N/m).
const STOP_STIFFNESS: f64 = 1.0e9;
/// Vitesse sous laquelle le frottement sec est lissé (m/s).
const DRY_SMOOTHING: f64 = 1.0e-3;

/// Pression atmosphérique (Pa) : les pressions du moteur sont relatives.
pub const P_ATM: f64 = 1.013_25e5;
/// Constante de l'air sec (J/(kg·K)).
pub const R_AIR: f64 = 287.05;
/// Conditions de référence ISO 6358 et ISO 8778 (ANR) : 20 °C, 1 bar,
/// 65 % d'humidité relative.
pub const RHO_ANR: f64 = 1.185;
const T_ANR: f64 = 293.15;
/// Rapport de pressions au-delà duquel un orifice pneumatique devient
/// laminaire (dérivée finie à débit nul).
const AIR_LAMINAR_RATIO: f64 = 0.995;

/// Paramètres du calcul convertis en SI.
#[derive(Clone, Debug, PartialEq)]
pub struct Laws {
    pub rho: f64,
    pub beta: f64,
    pub cd: f64,
    pub valve_area: f64,
    pub pressure_valve_area: f64,
    pub pressure_override: f64,
    pub check_area: f64,
    pub check_band: f64,
    pub regulator_dp: f64,
    pub filter_dp: f64,
    pub pipe_volume: f64,
    pub dead_volume: f64,
    pub piston_mass: f64,
    pub viscous_friction: f64,
    pub dry_friction: f64,
    pub motor_inertia: f64,
    pub motor_damping: f64,
    pub polytropic: f64,
    pub h_max: f64,
    pub air: AirLaws,
}

/// Réglages pneumatiques en SI. Conductances en m³/(s·Pa).
#[derive(Clone, Debug, PartialEq)]
pub struct AirLaws {
    pub temperature: f64,
    pub valve_c: f64,
    pub critical_ratio: f64,
    pub source_c: f64,
    pub check_c: f64,
    pub silencer_c: f64,
    pub band: f64,
    pub pipe_volume: f64,
    pub dead_volume: f64,
    pub piston_mass: f64,
    pub viscous_friction: f64,
    pub dry_friction: f64,
    /// Pression de pilotage (Pa) ; retombée 0,5 bar plus bas.
    pub pilot: f64,
}

/// Conductance sonique en L/(s·bar) vers m³/(s·Pa).
pub fn conductance(l_s_bar: f64) -> f64 {
    l_s_bar * 1.0e-3 / 1.0e5
}

/// Conductance d'un étranglement de section `mm2` (ISO 6358 : S ≈ 5 C).
pub fn restriction_conductance(mm2: f64) -> f64 {
    conductance(mm2 / 5.0)
}

impl Default for Laws {
    fn default() -> Self {
        Self::from(&Settings::default())
    }
}

impl From<&Settings> for Laws {
    fn from(s: &Settings) -> Self {
        // Bornes de sécurité : un réglage absurde ne doit pas faire diverger.
        let pos = |v: f64, min: f64| if v.is_finite() { v.max(min) } else { min };
        Self {
            rho: pos(s.density_kg_m3, 1.0),
            beta: pos(s.bulk_modulus_bar, 1.0) * 1.0e5,
            cd: pos(s.discharge_coefficient, 0.01),
            valve_area: pos(s.valve_section_mm2, 1.0e-3) * 1.0e-6,
            pressure_valve_area: pos(s.pressure_valve_section_mm2, 1.0e-3) * 1.0e-6,
            pressure_override: pos(s.pressure_override_bar, 0.01) * 1.0e5,
            check_area: pos(s.check_section_mm2, 1.0e-3) * 1.0e-6,
            check_band: pos(s.check_band_bar, 0.001) * 1.0e5,
            regulator_dp: pos(s.regulator_dp_bar, 0.1) * 1.0e5,
            filter_dp: pos(s.filter_dp_bar, 0.001) * 1.0e5,
            pipe_volume: pos(s.pipe_volume_cm3, 0.01) * 1.0e-6,
            dead_volume: pos(s.dead_volume_cm3, 0.01) * 1.0e-6,
            piston_mass: pos(s.piston_mass_kg, 0.01),
            viscous_friction: pos(s.viscous_friction_ns_m, 0.0),
            dry_friction: pos(s.dry_friction_n, 0.0),
            motor_inertia: pos(s.motor_inertia_kgm2, 1.0e-5),
            motor_damping: pos(s.motor_damping_nms, 0.0),
            polytropic: pos(s.polytropic_exponent, 1.0),
            h_max: pos(s.max_step_ms, 0.01) * 1.0e-3,
            air: {
                let a = &s.air;
                AirLaws {
                    temperature: if a.temperature_c.is_finite() {
                        a.temperature_c.max(-100.0) + 273.15
                    } else {
                        T_ANR
                    },
                    valve_c: conductance(pos(a.valve_conductance, 1.0e-3)),
                    critical_ratio: pos(a.critical_ratio, 0.01).min(0.9),
                    source_c: conductance(pos(a.source_conductance, 1.0e-3)),
                    check_c: conductance(pos(a.check_conductance, 1.0e-3)),
                    silencer_c: conductance(pos(a.silencer_conductance, 1.0e-3)),
                    band: pos(a.regulator_band_bar, 0.001) * 1.0e5,
                    pipe_volume: pos(a.pipe_volume_cm3, 0.01) * 1.0e-6,
                    dead_volume: pos(a.dead_volume_cm3, 0.01) * 1.0e-6,
                    piston_mass: pos(a.piston_mass_kg, 0.001),
                    viscous_friction: pos(a.viscous_friction_ns_m, 0.0),
                    dry_friction: pos(a.dry_friction_n, 0.0),
                    pilot: pos(a.pilot_pressure_bar, 0.1) * 1.0e5,
                }
            },
        }
    }
}

/// Ouverture relative (0 à 1) d'un clapet qui commence à s'ouvrir à `start`
/// et est grand ouvert à `start + band`.
pub fn opening(value: f64, start: f64, band: f64) -> f64 {
    ((value - start) / band).clamp(0.0, 1.0)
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

impl AirLaws {
    /// Débit massique (kg/s) au travers d'un orifice de conductance sonique
    /// `c` (m³/(s·Pa)) de `p_up` vers `p_down` (pressions relatives, Pa ;
    /// négatif si l'air passe dans l'autre sens). ISO 6358 : sonique sous le
    /// rapport critique, ellipse au-delà, laminaire près de l'égalité.
    pub fn orifice(&self, c: f64, p_up: f64, p_down: f64) -> f64 {
        if c <= 0.0 {
            return 0.0;
        }
        let (a, b, sign) = if p_up >= p_down {
            (p_up + P_ATM, p_down + P_ATM, 1.0)
        } else {
            (p_down + P_ATM, p_up + P_ATM, -1.0)
        };
        let a = a.max(1.0);
        let r = (b / a).clamp(0.0, 1.0);
        let crit = self.critical_ratio;
        let ellipse = |r: f64| (1.0 - ((r - crit) / (1.0 - crit)).powi(2)).max(0.0).sqrt();
        let psi = if r <= crit {
            1.0
        } else if r < AIR_LAMINAR_RATIO {
            ellipse(r)
        } else {
            ellipse(AIR_LAMINAR_RATIO) * (1.0 - r) / (1.0 - AIR_LAMINAR_RATIO)
        };
        sign * c * RHO_ANR * a * (T_ANR / self.temperature).sqrt() * psi
    }

    /// Masse volumique de l'air à la pression relative `p` (kg/m³).
    pub fn density(&self, p: f64) -> f64 {
        (p + P_ATM).max(1.0) / (R_AIR * self.temperature)
    }

    /// Frottement d'un vérin pneumatique à la vitesse `v`.
    pub fn friction(&self, v: f64) -> f64 {
        self.viscous_friction * v + self.dry_friction * (v / DRY_SMOOTHING).tanh()
    }
}

impl Laws {
    /// Débit au travers d'un orifice de section `area` sous `dp` (de l'amont
    /// vers l'aval si positif). Turbulent, régularisé en laminaire près de 0.
    pub fn orifice(&self, area: f64, dp: f64) -> f64 {
        if area <= 0.0 {
            return 0.0;
        }
        self.cd * area * (2.0 / self.rho).sqrt() * dp / (dp * dp + LAMINAR_DP * LAMINAR_DP).powf(0.25)
    }

    /// Frottement d'un équipage mobile à la vitesse `v` : visqueux et sec lissé.
    pub fn friction(&self, v: f64) -> f64 {
        self.viscous_friction * v + self.dry_friction * (v / DRY_SMOOTHING).tanh()
    }

    /// Volume d'huile « stocké » par compressibilité dans un nœud de volume
    /// `volume` à la pression `p` (m³). Sous le seuil de cavitation, le volume
    /// de vapeur croît sans limite à l'approche du vide : la pression y tend
    /// sans jamais l'atteindre.
    pub fn stored_volume(&self, volume: f64, p: f64) -> f64 {
        let c = volume / self.beta;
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
    pub fn accumulator_oil(&self, volume: f64, precharge: f64, p: f64) -> f64 {
        // Pressions absolues pour la loi des gaz.
        let (p0, pa) = (precharge + 1.0e5, p + 1.0e5);
        if pa <= p0 {
            return 0.0;
        }
        volume * (1.0 - (p0 / pa).powf(1.0 / self.polytropic))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_documented_values() {
        let l = Laws::default();
        assert_eq!(l.beta, 1.2e9);
        assert!((l.valve_area - 20.0e-6).abs() < 1e-15);
        assert!((l.h_max - 2.0e-3).abs() < 1e-15);
    }

    #[test]
    fn absurd_settings_are_clamped() {
        let s = Settings {
            density_kg_m3: -5.0,
            bulk_modulus_bar: f64::NAN,
            ..Settings::default()
        };
        let l = Laws::from(&s);
        assert!(l.rho > 0.0 && l.beta > 0.0);
    }

    #[test]
    fn orifice_is_turbulent_far_from_zero_and_odd() {
        let l = Laws::default();
        let a = 10.0e-6;
        let dp = 10.0e5;
        let turbulent = l.cd * a * (2.0 * dp / l.rho).sqrt();
        assert!((l.orifice(a, dp) - turbulent).abs() / turbulent < 1e-3);
        assert_eq!(l.orifice(a, -dp), -l.orifice(a, dp));
        assert_eq!(l.orifice(a, 0.0), 0.0);
        assert_eq!(l.orifice(0.0, dp), 0.0);
    }

    #[test]
    fn air_orifice_follows_iso_6358() {
        let l = Laws::default().air;
        let c = conductance(2.0);
        // Sonique : débit proportionnel à la pression amont, indépendant de l'aval.
        let choked = l.orifice(c, 6.0e5, 0.0);
        assert!((choked - l.orifice(c, 6.0e5, 1.0e5)).abs() < 1e-12);
        let expected = c * RHO_ANR * (6.0e5 + P_ATM) * (T_ANR / 293.15_f64).sqrt();
        assert!((choked - expected).abs() / expected < 1e-9);
        // Débit nominal 6 → 5 bar relatifs : ≈ 500 L/min normaux pour 2 L/(s·bar).
        let nominal = l.orifice(c, 6.0e5, 5.0e5) / RHO_ANR * 60_000.0;
        assert!((nominal - 509.0).abs() < 10.0, "{nominal}");
        // Impair, nul à l'égalité, continu au raccord laminaire.
        assert_eq!(l.orifice(c, 2.0e5, 3.0e5), -l.orifice(c, 3.0e5, 2.0e5));
        assert_eq!(l.orifice(c, 3.0e5, 3.0e5), 0.0);
        let at = |r: f64| l.orifice(c, 5.0e5, r * (5.0e5 + P_ATM) - P_ATM);
        assert!((at(AIR_LAMINAR_RATIO - 1e-9) - at(AIR_LAMINAR_RATIO + 1e-9)).abs() < 1e-9);
    }

    #[test]
    fn stops_push_back_inside_the_stroke() {
        assert!(stop_force(-1e-4, 0.0, 0.5, 10.0) > 0.0);
        assert!(stop_force(0.5001, 0.0, 0.5, 10.0) < 0.0);
        assert_eq!(stop_force(0.2, 0.1, 0.5, 10.0), 0.0);
    }

    #[test]
    fn stored_volume_is_continuous_and_increasing() {
        let l = Laws::default();
        let v = 1.0e-4;
        let mut last = f64::MIN;
        for i in 0..=400 {
            let p = -1.05e5 + i as f64 * 1.0e3;
            let s = l.stored_volume(v, p);
            assert!(s > last, "{p}");
            last = s;
        }
        let eps = 1.0;
        assert!((l.stored_volume(v, CAVITATION_PA + eps) - l.stored_volume(v, CAVITATION_PA - eps)).abs() < 1e-9);
        // Raccord du prolongement : continu (pente très forte près du vide).
        let eps = 1.0e-4;
        assert!((l.stored_volume(v, VACUUM_FLOOR_PA + eps) - l.stored_volume(v, VACUUM_FLOOR_PA - eps)).abs() < 1e-6);
    }

    #[test]
    fn accumulator_fills_above_its_precharge() {
        let l = Laws::default();
        assert_eq!(l.accumulator_oil(1e-3, 30e5, 20e5), 0.0);
        let v = l.accumulator_oil(1e-3, 30e5, 100e5);
        assert!(v > 0.0 && v < 1e-3);
    }
}
