//! Catalogue des composants : nature, orifices, paramètres par défaut.
//!
//! Version 1 : les composants des montages du TP1 et de leurs corrigés
//! (docs/CADRAGE.md §1 et §2.4).

use serde::{Deserialize, Serialize};

/// Nature d'un composant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentKind {
    ElectricMotor,
    ThermalEngine,
    FixedPump,
    Valve22,
    Valve32,
    Valve42,
    Valve43,
    CheckValve,
    PilotCheckValve,
    ReliefValve,
    SequenceValve,
    PressureReducingValve,
    Throttle,
    FlowRestrictor,
    FlowRegulator,
    SingleActingCylinder,
    DoubleActingCylinder,
    DoubleRodCylinder,
    HydraulicMotor,
    Tank,
    Filter,
    Accumulator,
    Tee,
    PressureGauge,
    FlowMeter,
}

/// Famille d'un composant (groupes du ruban).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Sources,
    Distribution,
    Blocking,
    Pressure,
    Flow,
    Actuators,
    Conditioning,
    Fittings,
    Measurement,
}

impl Family {
    pub const ALL: [Family; 9] = [
        Family::Sources,
        Family::Distribution,
        Family::Blocking,
        Family::Pressure,
        Family::Flow,
        Family::Actuators,
        Family::Conditioning,
        Family::Fittings,
        Family::Measurement,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Family::Sources => "Sources",
            Family::Distribution => "Distribution",
            Family::Blocking => "Clapets",
            Family::Pressure => "Pression",
            Family::Flow => "Débit",
            Family::Actuators => "Actionneurs",
            Family::Conditioning => "Conditionnement",
            Family::Fittings => "Raccords",
            Family::Measurement => "Mesure",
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
const ONE_PORT: &[PortSpec] = &[hyd("port", "orifice")];
const CYLINDER_PORTS: &[PortSpec] = &[hyd("cap", "chambre côté fond"), hyd("rod", "chambre côté tige")];
const SINGLE_ACTING_PORTS: &[PortSpec] = &[hyd("cap", "chambre côté fond")];
const DOUBLE_ROD_PORTS: &[PortSpec] = &[hyd("a", "chambre basse"), hyd("b", "chambre haute")];
const MOTOR_HYD_PORTS: &[PortSpec] = &[hyd("A", "A"), hyd("B", "B")];
const VALVE43_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("T", "T"), hyd("A", "A"), hyd("B", "B")];
const VALVE32_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("T", "T"), hyd("A", "A")];
const VALVE22_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("A", "A")];
const INLINE_PORTS: &[PortSpec] = &[hyd("in", "entrée"), hyd("out", "sortie")];
const PILOT_CHECK_PORTS: &[PortSpec] = &[hyd("in", "entrée"), hyd("out", "sortie"), hyd("X", "pilotage X")];
const TEE_PORTS: &[PortSpec] = &[hyd("1", "voie 1"), hyd("2", "voie 2"), hyd("3", "voie 3")];

impl ComponentKind {
    pub const ALL: [ComponentKind; 25] = [
        ComponentKind::ElectricMotor,
        ComponentKind::ThermalEngine,
        ComponentKind::FixedPump,
        ComponentKind::Valve43,
        ComponentKind::Valve42,
        ComponentKind::Valve32,
        ComponentKind::Valve22,
        ComponentKind::CheckValve,
        ComponentKind::PilotCheckValve,
        ComponentKind::ReliefValve,
        ComponentKind::SequenceValve,
        ComponentKind::PressureReducingValve,
        ComponentKind::FlowRestrictor,
        ComponentKind::Throttle,
        ComponentKind::FlowRegulator,
        ComponentKind::DoubleActingCylinder,
        ComponentKind::SingleActingCylinder,
        ComponentKind::DoubleRodCylinder,
        ComponentKind::HydraulicMotor,
        ComponentKind::Tank,
        ComponentKind::Filter,
        ComponentKind::Accumulator,
        ComponentKind::Tee,
        ComponentKind::PressureGauge,
        ComponentKind::FlowMeter,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "Moteur électrique",
            ComponentKind::ThermalEngine => "Moteur thermique",
            ComponentKind::FixedPump => "Pompe à cylindrée fixe",
            ComponentKind::Valve22 => "Distributeur 2/2",
            ComponentKind::Valve32 => "Distributeur 3/2",
            ComponentKind::Valve42 => "Distributeur 4/2",
            ComponentKind::Valve43 => "Distributeur 4/3",
            ComponentKind::CheckValve => "Clapet anti-retour",
            ComponentKind::PilotCheckValve => "Clapet anti-retour piloté",
            ComponentKind::ReliefValve => "Limiteur de pression",
            ComponentKind::SequenceValve => "Clapet de séquence",
            ComponentKind::PressureReducingValve => "Réducteur de pression",
            ComponentKind::Throttle => "Étrangleur réglable",
            ComponentKind::FlowRestrictor => "Limiteur de débit unidirectionnel",
            ComponentKind::FlowRegulator => "Régulateur de débit à balance de pression",
            ComponentKind::SingleActingCylinder => "Vérin simple effet à rappel par ressort",
            ComponentKind::DoubleActingCylinder => "Vérin double effet",
            ComponentKind::DoubleRodCylinder => "Vérin double effet à double tige",
            ComponentKind::HydraulicMotor => "Moteur hydraulique",
            ComponentKind::Tank => "Réservoir",
            ComponentKind::Filter => "Filtre",
            ComponentKind::Accumulator => "Accumulateur",
            ComponentKind::Tee => "Raccord en T",
            ComponentKind::PressureGauge => "Manomètre",
            ComponentKind::FlowMeter => "Débitmètre",
        }
    }

    /// Libellé court, sur deux lignes au plus, pour le ruban.
    pub fn short_label(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "Moteur\nélectrique",
            ComponentKind::ThermalEngine => "Moteur\nthermique",
            ComponentKind::FixedPump => "Pompe",
            ComponentKind::Valve22 => "Distributeur\n2/2",
            ComponentKind::Valve32 => "Distributeur\n3/2",
            ComponentKind::Valve42 => "Distributeur\n4/2",
            ComponentKind::Valve43 => "Distributeur\n4/3",
            ComponentKind::CheckValve => "Anti-retour",
            ComponentKind::PilotCheckValve => "Anti-retour\npiloté",
            ComponentKind::ReliefValve => "Limiteur\nde pression",
            ComponentKind::SequenceValve => "Clapet de\nséquence",
            ComponentKind::PressureReducingValve => "Réducteur\nde pression",
            ComponentKind::Throttle => "Étrangleur",
            ComponentKind::FlowRestrictor => "Limiteur\nde débit",
            ComponentKind::FlowRegulator => "Régulateur\nde débit",
            ComponentKind::SingleActingCylinder => "Vérin\nsimple effet",
            ComponentKind::DoubleActingCylinder => "Vérin\ndouble effet",
            ComponentKind::DoubleRodCylinder => "Vérin\ndouble tige",
            ComponentKind::HydraulicMotor => "Moteur\nhydraulique",
            ComponentKind::Tank => "Réservoir",
            ComponentKind::Filter => "Filtre",
            ComponentKind::Accumulator => "Accumulateur",
            ComponentKind::Tee => "Raccord T",
            ComponentKind::PressureGauge => "Manomètre",
            ComponentKind::FlowMeter => "Débitmètre",
        }
    }

    /// Préfixe des repères (P1, VDE1…).
    pub fn tag_prefix(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "ME",
            ComponentKind::ThermalEngine => "MT",
            ComponentKind::FixedPump => "P",
            ComponentKind::Valve22 | ComponentKind::Valve32 | ComponentKind::Valve42 | ComponentKind::Valve43 => "DIS",
            ComponentKind::CheckValve => "CAR",
            ComponentKind::PilotCheckValve => "CAP",
            ComponentKind::ReliefValve => "LP",
            ComponentKind::SequenceValve => "SEQ",
            ComponentKind::PressureReducingValve => "RP",
            ComponentKind::Throttle => "ET",
            ComponentKind::FlowRestrictor => "LD",
            ComponentKind::FlowRegulator => "RD",
            ComponentKind::SingleActingCylinder => "VSE",
            ComponentKind::DoubleActingCylinder => "VDE",
            ComponentKind::DoubleRodCylinder => "VDT",
            ComponentKind::HydraulicMotor => "MH",
            ComponentKind::Tank => "R",
            ComponentKind::Filter => "F",
            ComponentKind::Accumulator => "ACC",
            ComponentKind::Tee => "T",
            ComponentKind::PressureGauge => "MA",
            ComponentKind::FlowMeter => "DB",
        }
    }

    pub fn family(self) -> Family {
        use ComponentKind as K;
        match self {
            K::ElectricMotor | K::ThermalEngine | K::FixedPump => Family::Sources,
            K::Valve22 | K::Valve32 | K::Valve42 | K::Valve43 => Family::Distribution,
            K::CheckValve | K::PilotCheckValve => Family::Blocking,
            K::ReliefValve | K::SequenceValve | K::PressureReducingValve => Family::Pressure,
            K::Throttle | K::FlowRestrictor | K::FlowRegulator => Family::Flow,
            K::SingleActingCylinder | K::DoubleActingCylinder | K::DoubleRodCylinder | K::HydraulicMotor => {
                Family::Actuators
            }
            K::Tank | K::Filter | K::Accumulator => Family::Conditioning,
            K::Tee => Family::Fittings,
            K::PressureGauge | K::FlowMeter => Family::Measurement,
        }
    }

    pub fn ports(self) -> &'static [PortSpec] {
        use ComponentKind as K;
        match self {
            K::ElectricMotor | K::ThermalEngine => MOTOR_PORTS,
            K::FixedPump => PUMP_PORTS,
            K::Tank | K::Accumulator | K::PressureGauge => ONE_PORT,
            K::DoubleActingCylinder => CYLINDER_PORTS,
            K::SingleActingCylinder => SINGLE_ACTING_PORTS,
            K::DoubleRodCylinder => DOUBLE_ROD_PORTS,
            K::HydraulicMotor => MOTOR_HYD_PORTS,
            K::Valve43 | K::Valve42 => VALVE43_PORTS,
            K::Valve32 => VALVE32_PORTS,
            K::Valve22 => VALVE22_PORTS,
            K::PilotCheckValve => PILOT_CHECK_PORTS,
            K::CheckValve
            | K::ReliefValve
            | K::SequenceValve
            | K::PressureReducingValve
            | K::Throttle
            | K::FlowRestrictor
            | K::FlowRegulator
            | K::Filter
            | K::FlowMeter => INLINE_PORTS,
            K::Tee => TEE_PORTS,
        }
    }

    pub fn port(self, id: &str) -> Option<&'static PortSpec> {
        self.ports().iter().find(|p| p.id == id)
    }

    /// Paramètres par défaut : ceux des montages du TP quand ils existent.
    pub fn default_params(self) -> Params {
        use ComponentKind as K;
        match self {
            K::ElectricMotor => Params::ElectricMotor {
                rated_power_kw: 3.0,
                rated_speed_rpm: 1500.0,
            },
            K::ThermalEngine => Params::ThermalEngine {
                rated_power_kw: 15.0,
                rated_speed_rpm: 2000.0,
            },
            K::FixedPump => Params::FixedPump {
                displacement_cm3: 5.0,
                volumetric_efficiency_pct: 92.0,
                mechanical_efficiency_pct: 97.0,
            },
            K::Valve22 => Params::Valve22 {
                normally_open: false,
                actuated: false,
                controls: Controls::two_position(),
            },
            K::Valve32 => Params::Valve32 {
                normally_open: false,
                actuated: false,
                controls: Controls::two_position(),
            },
            K::Valve42 => Params::Valve42 {
                actuated: false,
                controls: Controls::two_position(),
            },
            K::Valve43 => Params::Valve43 {
                center: ValveCenter::Closed,
                position: ValvePosition::Center,
                controls: Controls::three_position(),
            },
            K::CheckValve => Params::CheckValve {
                cracking_pressure_bar: 0.5,
            },
            K::PilotCheckValve => Params::PilotCheckValve {
                cracking_pressure_bar: 0.5,
                pilot_ratio: 3.0,
            },
            K::ReliefValve => Params::ReliefValve {
                cracking_pressure_bar: 100.0,
            },
            K::SequenceValve => Params::SequenceValve {
                opening_pressure_bar: 40.0,
            },
            K::PressureReducingValve => Params::PressureReducingValve { set_pressure_bar: 50.0 },
            K::Throttle => Params::Throttle { section_mm2: 1.0 },
            K::FlowRestrictor => Params::FlowRestrictor { section_mm2: 1.0 },
            K::FlowRegulator => Params::FlowRegulator { section_mm2: 1.0 },
            K::SingleActingCylinder => Params::SingleActingCylinder {
                piston_diameter_mm: 50.0,
                rod_diameter_mm: 20.0,
                stroke_mm: 200.0,
                spring_force_n: 500.0,
                load_mass_kg: 0.0,
            },
            K::DoubleActingCylinder => Params::DoubleActingCylinder {
                piston_diameter_mm: 100.0,
                rod_diameter_mm: 40.0,
                stroke_mm: 500.0,
                load_mass_kg: 0.0,
                driving_load: false,
                cushioned: false,
            },
            K::DoubleRodCylinder => Params::DoubleRodCylinder {
                piston_diameter_mm: 100.0,
                rod_diameter_mm: 40.0,
                stroke_mm: 500.0,
                load_mass_kg: 0.0,
            },
            K::HydraulicMotor => Params::HydraulicMotor {
                displacement_cm3: 20.0,
                load_torque_nm: 20.0,
                volumetric_efficiency_pct: 95.0,
                mechanical_efficiency_pct: 90.0,
            },
            K::Tank => Params::Tank,
            K::Filter => Params::Filter {
                rating_um: 20.0,
                nominal_flow_lpm: 50.0,
                clogging_pct: 50.0,
            },
            K::Accumulator => Params::Accumulator {
                volume_l: 1.0,
                precharge_bar: 30.0,
            },
            K::Tee => Params::Tee,
            K::PressureGauge => Params::PressureGauge,
            K::FlowMeter => Params::FlowMeter,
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
    pub const ALL: [ValvePosition; 3] = [ValvePosition::Left, ValvePosition::Center, ValvePosition::Right];

    pub fn label(self) -> &'static str {
        match self {
            ValvePosition::Left => "gauche (P→A, B→T)",
            ValvePosition::Center => "centre",
            ValvePosition::Right => "droite (P→B, A→T)",
        }
    }
}

/// Case centrale d'un distributeur 4/3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValveCenter {
    /// Les quatre orifices obturés.
    #[default]
    Closed,
    /// P relié à T, A et B obturés (mise à la bâche de la pompe).
    Tandem,
    /// Les quatre orifices reliés.
    Open,
    /// A et B reliés à T, P obturé (vérin libre).
    Float,
}

impl ValveCenter {
    pub const ALL: [ValveCenter; 4] = [
        ValveCenter::Closed,
        ValveCenter::Tandem,
        ValveCenter::Open,
        ValveCenter::Float,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ValveCenter::Closed => "fermé (tous orifices obturés)",
            ValveCenter::Tandem => "tandem (P→T, A et B obturés)",
            ValveCenter::Open => "ouvert (P, A, B, T reliés)",
            ValveCenter::Float => "flottant (A, B → T, P obturé)",
        }
    }
}

/// Commande d'un côté de distributeur (ISO 1219-1).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Command {
    #[default]
    None,
    /// Levier : le distributeur reste où on l'a mis (sans ressort).
    Lever,
    PushButton,
    Pedal,
    /// Galet, actionné par une came ou la tige d'un vérin.
    Roller,
    /// Électroaimant, commandé par un signal électrique (ELEN, GRAFCET).
    Solenoid,
    /// Pilotage hydraulique.
    Pilot,
}

impl Command {
    pub const ALL: [Command; 7] = [
        Command::None,
        Command::Lever,
        Command::PushButton,
        Command::Pedal,
        Command::Roller,
        Command::Solenoid,
        Command::Pilot,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Command::None => "aucune",
            Command::Lever => "levier",
            Command::PushButton => "bouton-poussoir",
            Command::Pedal => "pédale",
            Command::Roller => "galet",
            Command::Solenoid => "électroaimant",
            Command::Pilot => "pilotage hydraulique",
        }
    }
}

/// Un côté de distributeur : une commande et, éventuellement, un ressort.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Side {
    #[serde(default)]
    pub command: Command,
    #[serde(default)]
    pub spring: bool,
}

/// Commandes des deux côtés. La commande de gauche amène la case de gauche,
/// celle de droite la case de droite ; un ressort ramène vers sa case.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Controls {
    pub left: Side,
    pub right: Side,
}

impl Controls {
    /// Distributeur à deux positions : levier à gauche, rappel par ressort à droite.
    pub fn two_position() -> Self {
        Self {
            left: Side {
                command: Command::Lever,
                spring: false,
            },
            right: Side {
                command: Command::None,
                spring: true,
            },
        }
    }

    /// Distributeur 4/3 du TP : un levier de chaque côté, sans ressort.
    pub fn three_position() -> Self {
        let lever = Side {
            command: Command::Lever,
            spring: false,
        };
        Self {
            left: lever,
            right: lever,
        }
    }
}

/// Commandes types proposées dans les propriétés d'un distributeur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlPreset {
    /// Leviers sans ressort : le tiroir reste où on le met.
    Levers,
    /// Bouton-poussoir à gauche, ressort à droite (2 positions) ou centrage
    /// par ressorts avec un bouton de chaque côté (3 positions) : actif tant
    /// qu'on appuie.
    PushButtonSpring,
    /// Un bouton-poussoir de chaque côté, sans ressort : une impulsion fait
    /// basculer le tiroir, qui garde sa position (mémoire).
    Bistable,
}

impl ControlPreset {
    pub const ALL: [ControlPreset; 3] = [
        ControlPreset::Levers,
        ControlPreset::PushButtonSpring,
        ControlPreset::Bistable,
    ];

    pub fn label(self, three_position: bool) -> &'static str {
        match (self, three_position) {
            (ControlPreset::Levers, _) => "leviers (position gardée)",
            (ControlPreset::PushButtonSpring, false) => "bouton-poussoir, rappel par ressort",
            (ControlPreset::PushButtonSpring, true) => "boutons-poussoirs, centrage par ressorts",
            (ControlPreset::Bistable, _) => "bistable : deux boutons-poussoirs",
        }
    }

    pub fn controls(self, three_position: bool) -> Controls {
        let side = |command, spring| Side { command, spring };
        match (self, three_position) {
            (ControlPreset::Levers, _) => Controls {
                left: side(Command::Lever, false),
                right: side(Command::Lever, false),
            },
            (ControlPreset::PushButtonSpring, false) => Controls {
                left: side(Command::PushButton, false),
                right: side(Command::None, true),
            },
            (ControlPreset::PushButtonSpring, true) => Controls {
                left: side(Command::PushButton, true),
                right: side(Command::PushButton, true),
            },
            (ControlPreset::Bistable, _) => Controls {
                left: side(Command::PushButton, false),
                right: side(Command::PushButton, false),
            },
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
    ThermalEngine {
        rated_power_kw: f64,
        rated_speed_rpm: f64,
    },
    FixedPump {
        displacement_cm3: f64,
        volumetric_efficiency_pct: f64,
        mechanical_efficiency_pct: f64,
    },
    #[serde(rename = "valve22")]
    Valve22 {
        #[serde(default)]
        normally_open: bool,
        /// Vrai : case de gauche (actionnée) ; faux : case de droite (repos).
        #[serde(alias = "open")]
        actuated: bool,
        #[serde(default = "Controls::two_position")]
        controls: Controls,
    },
    #[serde(rename = "valve32")]
    Valve32 {
        #[serde(default)]
        normally_open: bool,
        actuated: bool,
        #[serde(default = "Controls::two_position")]
        controls: Controls,
    },
    #[serde(rename = "valve42")]
    Valve42 {
        actuated: bool,
        #[serde(default = "Controls::two_position")]
        controls: Controls,
    },
    #[serde(rename = "valve43")]
    Valve43 {
        #[serde(default)]
        center: ValveCenter,
        position: ValvePosition,
        #[serde(default = "Controls::three_position")]
        controls: Controls,
    },
    CheckValve {
        cracking_pressure_bar: f64,
    },
    PilotCheckValve {
        cracking_pressure_bar: f64,
        /// Rapport des sections pilote / clapet.
        pilot_ratio: f64,
    },
    ReliefValve {
        cracking_pressure_bar: f64,
    },
    SequenceValve {
        opening_pressure_bar: f64,
    },
    PressureReducingValve {
        set_pressure_bar: f64,
    },
    Throttle {
        section_mm2: f64,
    },
    FlowRestrictor {
        section_mm2: f64,
    },
    FlowRegulator {
        section_mm2: f64,
    },
    SingleActingCylinder {
        piston_diameter_mm: f64,
        rod_diameter_mm: f64,
        stroke_mm: f64,
        /// Effort du ressort de rappel, tige rentrée.
        spring_force_n: f64,
        load_mass_kg: f64,
    },
    DoubleActingCylinder {
        piston_diameter_mm: f64,
        rod_diameter_mm: f64,
        stroke_mm: f64,
        load_mass_kg: f64,
        /// Charge motrice : elle entraîne la tige au lieu de s'y opposer.
        #[serde(default)]
        driving_load: bool,
        /// Amortisseurs de fin de course.
        #[serde(default)]
        cushioned: bool,
    },
    DoubleRodCylinder {
        piston_diameter_mm: f64,
        rod_diameter_mm: f64,
        stroke_mm: f64,
        load_mass_kg: f64,
    },
    HydraulicMotor {
        displacement_cm3: f64,
        load_torque_nm: f64,
        volumetric_efficiency_pct: f64,
        mechanical_efficiency_pct: f64,
    },
    Tank,
    Filter {
        rating_um: f64,
        nominal_flow_lpm: f64,
        clogging_pct: f64,
    },
    Accumulator {
        volume_l: f64,
        precharge_bar: f64,
    },
    Tee,
    /// Manomètre : affiche la pression de la conduite où il est piqué.
    PressureGauge,
    /// Débitmètre en ligne : affiche le débit qui le traverse (entrée → sortie).
    FlowMeter,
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
        use ComponentKind as K;
        match self {
            Params::ElectricMotor { .. } => K::ElectricMotor,
            Params::ThermalEngine { .. } => K::ThermalEngine,
            Params::FixedPump { .. } => K::FixedPump,
            Params::Valve22 { .. } => K::Valve22,
            Params::Valve32 { .. } => K::Valve32,
            Params::Valve42 { .. } => K::Valve42,
            Params::Valve43 { .. } => K::Valve43,
            Params::CheckValve { .. } => K::CheckValve,
            Params::PilotCheckValve { .. } => K::PilotCheckValve,
            Params::ReliefValve { .. } => K::ReliefValve,
            Params::SequenceValve { .. } => K::SequenceValve,
            Params::PressureReducingValve { .. } => K::PressureReducingValve,
            Params::Throttle { .. } => K::Throttle,
            Params::FlowRestrictor { .. } => K::FlowRestrictor,
            Params::FlowRegulator { .. } => K::FlowRegulator,
            Params::SingleActingCylinder { .. } => K::SingleActingCylinder,
            Params::DoubleActingCylinder { .. } => K::DoubleActingCylinder,
            Params::DoubleRodCylinder { .. } => K::DoubleRodCylinder,
            Params::HydraulicMotor { .. } => K::HydraulicMotor,
            Params::Tank => K::Tank,
            Params::Filter { .. } => K::Filter,
            Params::Accumulator { .. } => K::Accumulator,
            Params::Tee => K::Tee,
            Params::PressureGauge => K::PressureGauge,
            Params::FlowMeter => K::FlowMeter,
        }
    }

    /// Paramètres numériques, dans les unités de l'atelier, avec leurs bornes.
    pub fn fields_mut(&mut self) -> Vec<Field<'_>> {
        match self {
            Params::ElectricMotor {
                rated_power_kw,
                rated_speed_rpm,
            }
            | Params::ThermalEngine {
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
            Params::CheckValve { cracking_pressure_bar } => {
                vec![field("Pression d'ouverture", "bar", cracking_pressure_bar, 0.0, 50.0)]
            }
            Params::PilotCheckValve {
                cracking_pressure_bar,
                pilot_ratio,
            } => vec![
                field("Pression d'ouverture", "bar", cracking_pressure_bar, 0.0, 50.0),
                field("Rapport de pilotage", "", pilot_ratio, 1.0, 20.0),
            ],
            Params::ReliefValve { cracking_pressure_bar } => {
                vec![field("Pression d'ouverture", "bar", cracking_pressure_bar, 1.0, 700.0)]
            }
            Params::SequenceValve { opening_pressure_bar } => {
                vec![field("Pression d'ouverture", "bar", opening_pressure_bar, 1.0, 700.0)]
            }
            Params::PressureReducingValve { set_pressure_bar } => {
                vec![field("Pression réduite", "bar", set_pressure_bar, 1.0, 700.0)]
            }
            Params::Throttle { section_mm2 } | Params::FlowRestrictor { section_mm2 } => {
                vec![field("Section d'étranglement", "mm²", section_mm2, 0.01, 100.0)]
            }
            Params::FlowRegulator { section_mm2 } => {
                vec![field("Section de réglage", "mm²", section_mm2, 0.01, 100.0)]
            }
            Params::SingleActingCylinder {
                piston_diameter_mm,
                rod_diameter_mm,
                stroke_mm,
                spring_force_n,
                load_mass_kg,
            } => vec![
                field("Diamètre du piston", "mm", piston_diameter_mm, 10.0, 500.0),
                field("Diamètre de la tige", "mm", rod_diameter_mm, 5.0, 400.0),
                field("Course", "mm", stroke_mm, 10.0, 3000.0),
                field("Effort du ressort", "N", spring_force_n, 0.0, 100_000.0),
                field("Masse en bout de tige", "kg", load_mass_kg, 0.0, 100_000.0),
            ],
            Params::DoubleActingCylinder {
                piston_diameter_mm,
                rod_diameter_mm,
                stroke_mm,
                load_mass_kg,
                ..
            }
            | Params::DoubleRodCylinder {
                piston_diameter_mm,
                rod_diameter_mm,
                stroke_mm,
                load_mass_kg,
            } => vec![
                field("Diamètre du piston", "mm", piston_diameter_mm, 10.0, 500.0),
                field("Diamètre de la tige", "mm", rod_diameter_mm, 5.0, 400.0),
                field("Course", "mm", stroke_mm, 10.0, 3000.0),
                field("Masse en bout de tige", "kg", load_mass_kg, 0.0, 100_000.0),
            ],
            Params::HydraulicMotor {
                displacement_cm3,
                load_torque_nm,
                volumetric_efficiency_pct,
                mechanical_efficiency_pct,
            } => vec![
                field("Cylindrée", "cm³/tr", displacement_cm3, 0.1, 2000.0),
                field("Couple résistant", "N·m", load_torque_nm, 0.0, 10_000.0),
                field("Rendement volumétrique", "%", volumetric_efficiency_pct, 50.0, 100.0),
                field("Rendement mécanique", "%", mechanical_efficiency_pct, 50.0, 100.0),
            ],
            Params::Filter {
                rating_um,
                nominal_flow_lpm,
                clogging_pct,
            } => vec![
                field("Précision", "µm", rating_um, 1.0, 200.0),
                field("Débit nominal", "L/min", nominal_flow_lpm, 1.0, 1000.0),
                field("Colmatage", "%", clogging_pct, 0.0, 100.0),
            ],
            Params::Accumulator {
                volume_l,
                precharge_bar,
            } => vec![
                field("Volume", "L", volume_l, 0.1, 100.0),
                field("Pression de gonflage", "bar", precharge_bar, 1.0, 300.0),
            ],
            Params::Tank
            | Params::Tee
            | Params::PressureGauge
            | Params::FlowMeter
            | Params::Valve22 { .. }
            | Params::Valve32 { .. }
            | Params::Valve42 { .. }
            | Params::Valve43 { .. } => Vec::new(),
        }
    }

    /// Commandes d'un distributeur.
    pub fn controls_mut(&mut self) -> Option<&mut Controls> {
        match self {
            Params::Valve22 { controls, .. }
            | Params::Valve32 { controls, .. }
            | Params::Valve42 { controls, .. }
            | Params::Valve43 { controls, .. } => Some(controls),
            _ => None,
        }
    }

    pub fn controls(&self) -> Option<&Controls> {
        match self {
            Params::Valve22 { controls, .. }
            | Params::Valve32 { controls, .. }
            | Params::Valve42 { controls, .. }
            | Params::Valve43 { controls, .. } => Some(controls),
            _ => None,
        }
    }

    /// Nombre de cases d'un distributeur.
    pub fn cell_count(&self) -> Option<usize> {
        match self {
            Params::Valve43 { .. } => Some(3),
            Params::Valve22 { .. } | Params::Valve32 { .. } | Params::Valve42 { .. } => Some(2),
            _ => None,
        }
    }

    /// Case où les ressorts ramènent le tiroir, s'il y en a : celle du côté
    /// du ressort, la case centrale si les deux côtés en ont (3 positions).
    pub fn rest_cell(&self) -> Option<usize> {
        let c = self.controls()?;
        let last = self.cell_count()? - 1;
        match (c.left.spring, c.right.spring) {
            (true, true) if last == 2 => Some(1),
            (true, false) => Some(0),
            (false, true) => Some(last),
            _ => None,
        }
    }

    /// Vrai si la case n'est tenue que tant qu'on appuie : amenée par un
    /// bouton-poussoir ou une pédale, contre un ressort qui ramène ailleurs.
    /// Un levier garde sa position (levier à crans), comme les distributeurs
    /// des montages Hydro+Pneu.
    pub fn is_momentary(&self, cell: usize) -> bool {
        let (Some(c), Some(rest), Some(n)) = (self.controls(), self.rest_cell(), self.cell_count()) else {
            return false;
        };
        let side = match cell {
            _ if cell == rest => return false,
            0 => c.left,
            _ if cell == n - 1 => c.right,
            _ => return false,
        };
        matches!(side.command, Command::PushButton | Command::Pedal)
    }

    /// Commande type correspondant aux commandes actuelles, si c'en est une.
    pub fn control_preset(&self) -> Option<ControlPreset> {
        let three = self.cell_count()? == 3;
        let c = *self.controls()?;
        ControlPreset::ALL.into_iter().find(|p| p.controls(three) == c)
    }

    /// Case active d'un distributeur (0 = la plus à gauche).
    pub fn active_cell(&self) -> Option<usize> {
        match self {
            Params::Valve43 { position, .. } => ValvePosition::ALL.iter().position(|p| p == position),
            Params::Valve22 { actuated, .. } | Params::Valve32 { actuated, .. } | Params::Valve42 { actuated, .. } => {
                Some(if *actuated { 0 } else { 1 })
            }
            _ => None,
        }
    }

    /// Manœuvre un distributeur sur une case. Renvoie vrai si l'état a changé.
    pub fn set_cell(&mut self, cell: usize) -> bool {
        let before = self.active_cell();
        match self {
            Params::Valve43 { position, .. } => {
                if let Some(p) = ValvePosition::ALL.get(cell) {
                    *position = *p;
                }
            }
            Params::Valve22 { actuated, .. } | Params::Valve32 { actuated, .. } | Params::Valve42 { actuated, .. }
                if cell < 2 =>
            {
                *actuated = cell == 0
            }
            _ => {}
        }
        before != self.active_cell()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spring_return_of_push_buttons() {
        let valve = |three: bool, preset: ControlPreset| {
            let mut p = if three {
                ComponentKind::Valve43.default_params()
            } else {
                ComponentKind::Valve22.default_params()
            };
            *p.controls_mut().unwrap() = preset.controls(three);
            p
        };
        // 2/2, bouton-poussoir contre ressort : la case actionnée est momentanée.
        let p = valve(false, ControlPreset::PushButtonSpring);
        assert_eq!(p.rest_cell(), Some(1));
        assert!(p.is_momentary(0) && !p.is_momentary(1));
        assert_eq!(p.control_preset(), Some(ControlPreset::PushButtonSpring));
        // 4/3 centré par ressorts : les deux cases extrêmes.
        let p = valve(true, ControlPreset::PushButtonSpring);
        assert_eq!(p.rest_cell(), Some(1));
        assert!(p.is_momentary(0) && !p.is_momentary(1) && p.is_momentary(2));
        // Bistable et leviers : rien ne revient.
        for three in [false, true] {
            for preset in [ControlPreset::Bistable, ControlPreset::Levers] {
                let p = valve(three, preset);
                assert_eq!(p.rest_cell(), None);
                assert!((0..3).all(|c| !p.is_momentary(c)), "{preset:?}");
                assert_eq!(p.control_preset(), Some(preset));
            }
        }
        // Levier contre ressort (défaut des 2/2 importés) : position gardée.
        let p = ComponentKind::Valve22.default_params();
        assert_eq!(p.rest_cell(), Some(1));
        assert!(!p.is_momentary(0));
        assert_eq!(p.control_preset(), None);
    }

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

    #[test]
    fn old_valve22_files_still_load() {
        let p: Params = serde_json::from_str(r#"{"type":"valve22","open":true}"#).unwrap();
        assert_eq!(
            p,
            Params::Valve22 {
                normally_open: false,
                actuated: true,
                controls: Controls::two_position(),
            }
        );
    }

    #[test]
    fn valves_are_actuated_by_cell() {
        let mut v = ComponentKind::Valve43.default_params();
        assert_eq!(v.active_cell(), Some(1));
        assert!(v.set_cell(2));
        assert!(!v.set_cell(2));
        assert!(matches!(
            v,
            Params::Valve43 {
                position: ValvePosition::Right,
                ..
            }
        ));
        let mut v = ComponentKind::Valve22.default_params();
        assert!(v.set_cell(0));
        assert!(matches!(v, Params::Valve22 { actuated: true, .. }));
        assert!(!ComponentKind::Tank.default_params().set_cell(0));
    }
}
