//! Paramètres du calcul d'un montage : grandeurs que l'étudiant ne règle pas
//! sur les composants (fluide, sections internes des clapets, frottements…).
//!
//! Ils sont enregistrés avec le montage (`.hpn`) : un montage distribué donne
//! les mêmes résultats partout. Unités de l'atelier ; le moteur les convertit
//! en SI (`sim::laws::Laws`).

use serde::{Deserialize, Serialize};

use crate::catalog::{Field, WorkFluid, Workspace};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Masse volumique de l'huile (kg/m³).
    pub density_kg_m3: f64,
    /// Module de compressibilité effectif, huile et flexibles (bar).
    pub bulk_modulus_bar: f64,
    /// Coefficient de débit des orifices.
    pub discharge_coefficient: f64,
    /// Section de passage d'un distributeur ouvert (mm²).
    pub valve_section_mm2: f64,
    /// Section d'un clapet de pression grand ouvert (mm²).
    pub pressure_valve_section_mm2: f64,
    /// Surpression pour ouvrir en grand un limiteur ou un clapet de séquence (bar).
    pub pressure_override_bar: f64,
    /// Section d'un clapet anti-retour ouvert (mm²).
    pub check_section_mm2: f64,
    /// Plage d'ouverture d'un clapet anti-retour (bar).
    pub check_band_bar: f64,
    /// Δp maintenu par la balance d'un régulateur de débit (bar).
    pub regulator_dp_bar: f64,
    /// Perte de charge d'un filtre propre à son débit nominal (bar).
    pub filter_dp_bar: f64,
    /// Volume d'huile d'une conduite et de ses raccords (cm³).
    pub pipe_volume_cm3: f64,
    /// Volume mort d'une chambre de vérin (cm³).
    pub dead_volume_cm3: f64,
    /// Masse de l'équipage mobile d'un vérin sans charge (kg).
    pub piston_mass_kg: f64,
    /// Frottement visqueux d'un vérin (N·s/m).
    pub viscous_friction_ns_m: f64,
    /// Frottement sec d'un vérin (N).
    pub dry_friction_n: f64,
    /// Inertie d'un moteur hydraulique et de sa charge (kg·m²).
    pub motor_inertia_kgm2: f64,
    /// Frottement visqueux d'un moteur hydraulique (N·m·s/rad).
    pub motor_damping_nms: f64,
    /// Exposant polytropique du gaz des accumulateurs.
    pub polytropic_exponent: f64,
    /// Pas de temps maximal du calcul (ms).
    pub max_step_ms: f64,
    /// Air comprimé (montages pneumatiques).
    pub air: AirSettings,
}

/// Réglages du calcul pneumatique (docs/CADRAGE.md §3.4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AirSettings {
    /// Température de l'air, constante (°C).
    pub temperature_c: f64,
    /// Conductance sonique d'un distributeur ouvert, ISO 6358 (L/(s·bar)).
    pub valve_conductance: f64,
    /// Rapport critique des orifices, ISO 6358.
    pub critical_ratio: f64,
    /// Conductance de la source d'air (réseau et flexible d'arrivée).
    pub source_conductance: f64,
    /// Conductance d'un clapet anti-retour ouvert (réducteur de débit).
    pub check_conductance: f64,
    /// Conductance d'un silencieux.
    pub silencer_conductance: f64,
    /// Plage de réglage d'un régulateur de pression ou d'une cellule (bar).
    pub regulator_band_bar: f64,
    /// Volume d'un tube et de ses raccords (cm³).
    pub pipe_volume_cm3: f64,
    /// Volume mort d'une chambre de vérin (cm³).
    pub dead_volume_cm3: f64,
    /// Masse du piston et de la tige sans charge (kg).
    pub piston_mass_kg: f64,
    /// Frottement visqueux d'un vérin (N·s/m).
    pub viscous_friction_ns_m: f64,
    /// Frottement sec d'un vérin (N).
    pub dry_friction_n: f64,
    /// Pression de pilotage qui fait basculer un distributeur (bar).
    pub pilot_pressure_bar: f64,
}

impl Default for AirSettings {
    fn default() -> Self {
        Self {
            temperature_c: 20.0,
            valve_conductance: 2.0,
            critical_ratio: 0.3,
            source_conductance: 10.0,
            check_conductance: 1.0,
            silencer_conductance: 3.0,
            regulator_band_bar: 0.2,
            pipe_volume_cm3: 5.0,
            dead_volume_cm3: 2.0,
            piston_mass_kg: 0.3,
            viscous_friction_ns_m: 20.0,
            dry_friction_n: 10.0,
            pilot_pressure_bar: 2.0,
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            density_kg_m3: 870.0,
            bulk_modulus_bar: 12_000.0,
            discharge_coefficient: 0.7,
            valve_section_mm2: 20.0,
            pressure_valve_section_mm2: 20.0,
            pressure_override_bar: 10.0,
            check_section_mm2: 30.0,
            check_band_bar: 0.5,
            regulator_dp_bar: 7.0,
            filter_dp_bar: 0.2,
            pipe_volume_cm3: 50.0,
            dead_volume_cm3: 20.0,
            piston_mass_kg: 10.0,
            viscous_friction_ns_m: 2000.0,
            dry_friction_n: 100.0,
            motor_inertia_kgm2: 0.02,
            motor_damping_nms: 0.01,
            polytropic_exponent: 1.4,
            max_step_ms: 2.0,
            air: AirSettings::default(),
        }
    }
}

/// Groupe de réglages, pour la fenêtre « Paramètres du calcul ».
pub struct SettingsGroup<'a> {
    pub title: &'static str,
    pub fields: Vec<Field<'a>>,
}

fn f<'a>(label: &'static str, unit: &'static str, value: &'a mut f64, min: f64, max: f64) -> Field<'a> {
    Field {
        label,
        unit,
        value,
        min,
        max,
    }
}

impl Settings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Réglages d'un espace de travail, par groupe, avec leurs bornes.
    pub fn groups_mut(&mut self, workspace: Workspace) -> Vec<SettingsGroup<'_>> {
        if workspace.fluid() == WorkFluid::Air {
            let a = &mut self.air;
            return vec![
                SettingsGroup {
                    title: "Air comprimé",
                    fields: vec![f("Température de l'air", "°C", &mut a.temperature_c, -20.0, 80.0)],
                },
                SettingsGroup {
                    title: "Orifices (ISO 6358)",
                    fields: vec![
                        f(
                            "Conductance d'un distributeur",
                            "L/(s·bar)",
                            &mut a.valve_conductance,
                            0.05,
                            50.0,
                        ),
                        f("Rapport critique b", "", &mut a.critical_ratio, 0.05, 0.6),
                        f(
                            "Conductance de la source",
                            "L/(s·bar)",
                            &mut a.source_conductance,
                            0.1,
                            200.0,
                        ),
                        f(
                            "Conductance d'un anti-retour",
                            "L/(s·bar)",
                            &mut a.check_conductance,
                            0.05,
                            50.0,
                        ),
                        f(
                            "Conductance d'un silencieux",
                            "L/(s·bar)",
                            &mut a.silencer_conductance,
                            0.05,
                            50.0,
                        ),
                        f(
                            "Plage d'un régulateur ou d'une cellule",
                            "bar",
                            &mut a.regulator_band_bar,
                            0.01,
                            2.0,
                        ),
                        f(
                            "Pression de pilotage d'un distributeur",
                            "bar",
                            &mut a.pilot_pressure_bar,
                            0.5,
                            6.0,
                        ),
                    ],
                },
                SettingsGroup {
                    title: "Volumes",
                    fields: vec![
                        f("Tube et raccords", "cm³", &mut a.pipe_volume_cm3, 0.1, 1000.0),
                        f("Volume mort d'une chambre", "cm³", &mut a.dead_volume_cm3, 0.1, 500.0),
                    ],
                },
                SettingsGroup {
                    title: "Vérins",
                    fields: vec![
                        f(
                            "Masse du piston et de la tige",
                            "kg",
                            &mut a.piston_mass_kg,
                            0.01,
                            100.0,
                        ),
                        f(
                            "Frottement visqueux",
                            "N·s/m",
                            &mut a.viscous_friction_ns_m,
                            0.0,
                            10_000.0,
                        ),
                        f("Frottement sec", "N", &mut a.dry_friction_n, 0.0, 1000.0),
                    ],
                },
                SettingsGroup {
                    title: "Calcul",
                    fields: vec![f("Pas de temps maximal", "ms", &mut self.max_step_ms, 0.1, 20.0)],
                },
            ];
        }
        vec![
            SettingsGroup {
                title: "Fluide",
                fields: vec![
                    f("Masse volumique", "kg/m³", &mut self.density_kg_m3, 700.0, 1100.0),
                    f(
                        "Compressibilité (module)",
                        "bar",
                        &mut self.bulk_modulus_bar,
                        1000.0,
                        20_000.0,
                    ),
                ],
            },
            SettingsGroup {
                title: "Orifices et clapets",
                fields: vec![
                    f("Coefficient de débit", "", &mut self.discharge_coefficient, 0.3, 1.0),
                    f(
                        "Section d'un distributeur",
                        "mm²",
                        &mut self.valve_section_mm2,
                        1.0,
                        500.0,
                    ),
                    f(
                        "Section d'un clapet de pression",
                        "mm²",
                        &mut self.pressure_valve_section_mm2,
                        1.0,
                        500.0,
                    ),
                    f(
                        "Surpression d'ouverture totale",
                        "bar",
                        &mut self.pressure_override_bar,
                        0.5,
                        50.0,
                    ),
                    f(
                        "Section d'un anti-retour",
                        "mm²",
                        &mut self.check_section_mm2,
                        1.0,
                        500.0,
                    ),
                    f(
                        "Plage d'ouverture d'un anti-retour",
                        "bar",
                        &mut self.check_band_bar,
                        0.05,
                        5.0,
                    ),
                    f(
                        "Δp d'un régulateur de débit",
                        "bar",
                        &mut self.regulator_dp_bar,
                        1.0,
                        30.0,
                    ),
                    f("Perte de charge d'un filtre", "bar", &mut self.filter_dp_bar, 0.01, 5.0),
                ],
            },
            SettingsGroup {
                title: "Volumes",
                fields: vec![
                    f("Conduite et raccords", "cm³", &mut self.pipe_volume_cm3, 1.0, 5000.0),
                    f(
                        "Volume mort d'une chambre",
                        "cm³",
                        &mut self.dead_volume_cm3,
                        1.0,
                        1000.0,
                    ),
                ],
            },
            SettingsGroup {
                title: "Vérins et moteurs",
                fields: vec![
                    f(
                        "Masse du piston et de la tige",
                        "kg",
                        &mut self.piston_mass_kg,
                        0.1,
                        1000.0,
                    ),
                    f(
                        "Frottement visqueux",
                        "N·s/m",
                        &mut self.viscous_friction_ns_m,
                        0.0,
                        100_000.0,
                    ),
                    f("Frottement sec", "N", &mut self.dry_friction_n, 0.0, 10_000.0),
                    f(
                        "Inertie d'un moteur hydraulique",
                        "kg·m²",
                        &mut self.motor_inertia_kgm2,
                        0.001,
                        10.0,
                    ),
                    f(
                        "Frottement d'un moteur hydraulique",
                        "N·m·s/rad",
                        &mut self.motor_damping_nms,
                        0.0,
                        10.0,
                    ),
                    f(
                        "Exposant polytropique (accumulateur)",
                        "",
                        &mut self.polytropic_exponent,
                        1.0,
                        1.67,
                    ),
                ],
            },
            SettingsGroup {
                title: "Calcul",
                fields: vec![f("Pas de temps maximal", "ms", &mut self.max_step_ms, 0.1, 20.0)],
            },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_lie_within_their_bounds() {
        for w in Workspace::ALL {
            let mut s = Settings::default();
            for g in s.groups_mut(w) {
                for field in g.fields {
                    assert!((field.min..=field.max).contains(field.value), "{}", field.label);
                }
            }
        }
    }

    /// Les espaces électriques ont les réglages de leur fluide, à l'identique.
    #[test]
    fn electrical_workspaces_keep_the_settings_of_their_fluid() {
        let list = |w| {
            let mut s = Settings::default();
            let groups = s.groups_mut(w).into_iter();
            let fields = groups.flat_map(|g| g.fields.into_iter().map(move |f| (g.title, f.label, *f.value)));
            fields.collect::<Vec<_>>()
        };
        assert_eq!(list(Workspace::ElectroHydraulic), list(Workspace::Hydraulic));
        assert_eq!(list(Workspace::ElectroPneumatic), list(Workspace::Pneumatic));
        assert_ne!(list(Workspace::Hydraulic), list(Workspace::Pneumatic));
    }

    #[test]
    fn missing_values_take_their_default() {
        let s: Settings = serde_json::from_str(r#"{"density_kg_m3": 900.0}"#).unwrap();
        assert_eq!(s.density_kg_m3, 900.0);
        assert_eq!(s.discharge_coefficient, 0.7);
    }
}
