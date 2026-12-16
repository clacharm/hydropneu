//! Catalogue des composants : nature, orifices, paramètres par défaut.
//!
//! Version 1 : les composants du montage 1 du TP (docs/CADRAGE.md §1).

use serde::{Deserialize, Serialize};

/// Nature d'un composant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentKind {
    ElectricMotor,
    FixedPump,
    Tank,
    DoubleActingCylinder,
    Valve43ClosedCenter,
    ReliefValve,
    Filter,
    Tee,
}

/// Famille d'un composant (groupes du ruban).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Sources,
    Distribution,
    Regulation,
    Actuators,
    Conditioning,
    Fittings,
}

impl Family {
    pub const ALL: [Family; 6] = [
        Family::Sources,
        Family::Distribution,
        Family::Regulation,
        Family::Actuators,
        Family::Conditioning,
        Family::Fittings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Family::Sources => "Sources",
            Family::Distribution => "Distribution",
            Family::Regulation => "Régulation",
            Family::Actuators => "Actionneurs",
            Family::Conditioning => "Conditionnement",
            Family::Fittings => "Raccords",
        }
    }
}

/// Domaine physique d'un orifice : il faut le même aux deux bouts d'une liaison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortDomain {
    Hydraulic,
    /// Arbre en rotation (moteur ↔ pompe).
    Mechanical,
}

/// Orifice (ou arbre) d'un composant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub domain: PortDomain,
}

const fn hyd(id: &'static str, label: &'static str) -> PortSpec {
    PortSpec {
        id,
        label,
        domain: PortDomain::Hydraulic,
    }
}

const SHAFT: PortSpec = PortSpec {
    id: "shaft",
    label: "arbre",
    domain: PortDomain::Mechanical,
};

const MOTOR_PORTS: &[PortSpec] = &[SHAFT];
const PUMP_PORTS: &[PortSpec] = &[SHAFT, hyd("in", "aspiration"), hyd("out", "refoulement")];
const TANK_PORTS: &[PortSpec] = &[hyd("port", "orifice")];
const CYLINDER_PORTS: &[PortSpec] = &[hyd("cap", "chambre côté fond"), hyd("rod", "chambre côté tige")];
const VALVE43_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("T", "T"), hyd("A", "A"), hyd("B", "B")];
const INLINE_PORTS: &[PortSpec] = &[hyd("in", "entrée"), hyd("out", "sortie")];
const TEE_PORTS: &[PortSpec] = &[hyd("1", "voie 1"), hyd("2", "voie 2"), hyd("3", "voie 3")];

impl ComponentKind {
    pub const ALL: [ComponentKind; 8] = [
        ComponentKind::ElectricMotor,
        ComponentKind::FixedPump,
        ComponentKind::Valve43ClosedCenter,
        ComponentKind::ReliefValve,
        ComponentKind::DoubleActingCylinder,
        ComponentKind::Filter,
        ComponentKind::Tank,
        ComponentKind::Tee,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "Moteur électrique",
            ComponentKind::FixedPump => "Pompe à cylindrée fixe",
            ComponentKind::Tank => "Réservoir",
            ComponentKind::DoubleActingCylinder => "Vérin double effet",
            ComponentKind::Valve43ClosedCenter => "Distributeur 4/3 centre fermé",
            ComponentKind::ReliefValve => "Limiteur de pression",
            ComponentKind::Filter => "Filtre",
            ComponentKind::Tee => "Raccord en T",
        }
    }

    /// Libellé court, sur deux lignes au plus, pour le ruban.
    pub fn short_label(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "Moteur",
            ComponentKind::FixedPump => "Pompe",
            ComponentKind::Tank => "Réservoir",
            ComponentKind::DoubleActingCylinder => "Vérin\ndouble effet",
            ComponentKind::Valve43ClosedCenter => "4/3\ncentre fermé",
            ComponentKind::ReliefValve => "Limiteur\nde pression",
            ComponentKind::Filter => "Filtre",
            ComponentKind::Tee => "Raccord T",
        }
    }

    /// Préfixe des repères (P1, VDE1…).
    pub fn tag_prefix(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "ME",
            ComponentKind::FixedPump => "P",
            ComponentKind::Tank => "R",
            ComponentKind::DoubleActingCylinder => "VDE",
            ComponentKind::Valve43ClosedCenter => "DIS",
            ComponentKind::ReliefValve => "LP",
            ComponentKind::Filter => "F",
            ComponentKind::Tee => "T",
        }
    }

    pub fn family(self) -> Family {
        match self {
            ComponentKind::ElectricMotor | ComponentKind::FixedPump => Family::Sources,
            ComponentKind::Valve43ClosedCenter => Family::Distribution,
            ComponentKind::ReliefValve => Family::Regulation,
            ComponentKind::DoubleActingCylinder => Family::Actuators,
            ComponentKind::Filter | ComponentKind::Tank => Family::Conditioning,
            ComponentKind::Tee => Family::Fittings,
        }
    }

    pub fn ports(self) -> &'static [PortSpec] {
        match self {
            ComponentKind::ElectricMotor => MOTOR_PORTS,
            ComponentKind::FixedPump => PUMP_PORTS,
            ComponentKind::Tank => TANK_PORTS,
            ComponentKind::DoubleActingCylinder => CYLINDER_PORTS,
            ComponentKind::Valve43ClosedCenter => VALVE43_PORTS,
            ComponentKind::ReliefValve | ComponentKind::Filter => INLINE_PORTS,
            ComponentKind::Tee => TEE_PORTS,
        }
    }

    pub fn port(self, id: &str) -> Option<&'static PortSpec> {
        self.ports().iter().find(|p| p.id == id)
    }

    /// Paramètres par défaut : ceux du montage 1 du TP.
    pub fn default_params(self) -> Params {
        match self {
            ComponentKind::ElectricMotor => Params::ElectricMotor {
                rated_power_kw: 3.0,
                rated_speed_rpm: 1500.0,
            },
            ComponentKind::FixedPump => Params::FixedPump {
                displacement_cm3: 5.0,
                volumetric_efficiency_pct: 92.0,
                mechanical_efficiency_pct: 97.0,
            },
            ComponentKind::Tank => Params::Tank,
            ComponentKind::DoubleActingCylinder => Params::DoubleActingCylinder {
                piston_diameter_mm: 100.0,
                rod_diameter_mm: 40.0,
                stroke_mm: 500.0,
                load_mass_kg: 0.0,
            },
            ComponentKind::Valve43ClosedCenter => Params::Valve43ClosedCenter {
                position: ValvePosition::Center,
            },
            ComponentKind::ReliefValve => Params::ReliefValve {
                cracking_pressure_bar: 100.0,
            },
            ComponentKind::Filter => Params::Filter {
                rating_um: 20.0,
                nominal_flow_lpm: 50.0,
                clogging_pct: 50.0,
            },
            ComponentKind::Tee => Params::Tee,
        }
    }
}

/// Case d'un distributeur à trois positions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValvePosition {
    /// Case de gauche (passages parallèles : P→A, B→T).
    Left,
    #[default]
    Center,
    /// Case de droite (passages croisés : P→B, A→T).
    Right,
}

impl ValvePosition {
    pub fn label(self) -> &'static str {
        match self {
            ValvePosition::Left => "gauche (P→A, B→T)",
            ValvePosition::Center => "centre (fermé)",
            ValvePosition::Right => "droite (P→B, A→T)",
        }
    }
}

/// Paramètres d'un composant ; la variante donne sa nature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Params {
    ElectricMotor {
        rated_power_kw: f64,
        rated_speed_rpm: f64,
    },
    FixedPump {
        displacement_cm3: f64,
        volumetric_efficiency_pct: f64,
        mechanical_efficiency_pct: f64,
    },
    Tank,
    DoubleActingCylinder {
        piston_diameter_mm: f64,
        rod_diameter_mm: f64,
        stroke_mm: f64,
        load_mass_kg: f64,
    },
    Valve43ClosedCenter {
        position: ValvePosition,
    },
    ReliefValve {
        cracking_pressure_bar: f64,
    },
    Filter {
        rating_um: f64,
        nominal_flow_lpm: f64,
        clogging_pct: f64,
    },
    Tee,
}

/// Paramètre numérique modifiable, pour le panneau de propriétés.
pub struct Field<'a> {
    pub label: &'static str,
    pub unit: &'static str,
    pub value: &'a mut f64,
    pub min: f64,
    pub max: f64,
}

fn field<'a>(label: &'static str, unit: &'static str, value: &'a mut f64, min: f64, max: f64) -> Field<'a> {
    Field {
        label,
        unit,
        value,
        min,
        max,
    }
}

impl Params {
    pub fn kind(&self) -> ComponentKind {
        match self {
            Params::ElectricMotor { .. } => ComponentKind::ElectricMotor,
            Params::FixedPump { .. } => ComponentKind::FixedPump,
            Params::Tank => ComponentKind::Tank,
            Params::DoubleActingCylinder { .. } => ComponentKind::DoubleActingCylinder,
            Params::Valve43ClosedCenter { .. } => ComponentKind::Valve43ClosedCenter,
            Params::ReliefValve { .. } => ComponentKind::ReliefValve,
            Params::Filter { .. } => ComponentKind::Filter,
            Params::Tee => ComponentKind::Tee,
        }
    }

    /// Paramètres numériques, dans les unités de l'atelier, avec leurs bornes.
    pub fn fields_mut(&mut self) -> Vec<Field<'_>> {
        match self {
            Params::ElectricMotor {
                rated_power_kw,
                rated_speed_rpm,
            } => vec![
                field("Puissance", "kW", rated_power_kw, 0.1, 500.0),
                field("Vitesse de rotation", "tr/min", rated_speed_rpm, 100.0, 6000.0),
            ],
            Params::FixedPump {
                displacement_cm3,
                volumetric_efficiency_pct,
                mechanical_efficiency_pct,
            } => vec![
                field("Cylindrée", "cm³/tr", displacement_cm3, 0.1, 500.0),
                field("Rendement volumétrique", "%", volumetric_efficiency_pct, 50.0, 100.0),
                field("Rendement mécanique", "%", mechanical_efficiency_pct, 50.0, 100.0),
            ],
            Params::DoubleActingCylinder {
                piston_diameter_mm,
                rod_diameter_mm,
                stroke_mm,
                load_mass_kg,
            } => vec![
                field("Diamètre du piston", "mm", piston_diameter_mm, 10.0, 500.0),
                field("Diamètre de la tige", "mm", rod_diameter_mm, 5.0, 400.0),
                field("Course", "mm", stroke_mm, 10.0, 3000.0),
                field("Masse en bout de tige", "kg", load_mass_kg, 0.0, 50_000.0),
            ],
            Params::ReliefValve { cracking_pressure_bar } => {
                vec![field("Pression d'ouverture", "bar", cracking_pressure_bar, 1.0, 400.0)]
            }
            Params::Filter {
                rating_um,
                nominal_flow_lpm,
                clogging_pct,
            } => vec![
                field("Précision", "µm", rating_um, 1.0, 200.0),
                field("Débit nominal", "L/min", nominal_flow_lpm, 1.0, 1000.0),
                field("Colmatage", "%", clogging_pct, 0.0, 100.0),
            ],
            Params::Tank | Params::Tee | Params::Valve43ClosedCenter { .. } => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_params_match_kind() {
        for kind in ComponentKind::ALL {
            assert_eq!(kind.default_params().kind(), kind);
        }
    }

    #[test]
    fn port_ids_are_unique() {
        for kind in ComponentKind::ALL {
            let ports = kind.ports();
            for (i, a) in ports.iter().enumerate() {
                assert!(ports[i + 1..].iter().all(|b| b.id != a.id), "{kind:?}");
            }
        }
    }

    #[test]
    fn every_family_has_a_component() {
        for family in Family::ALL {
            assert!(ComponentKind::ALL.iter().any(|k| k.family() == family), "{family:?}");
        }
    }

    #[test]
    fn fields_stay_within_bounds_by_default() {
        for kind in ComponentKind::ALL {
            let mut params = kind.default_params();
            for f in params.fields_mut() {
                assert!(*f.value >= f.min && *f.value <= f.max, "{kind:?} {}", f.label);
            }
        }
    }
}
