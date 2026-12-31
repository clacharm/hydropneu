//! Catalogue des composants : nature, orifices, paramètres par défaut.
//!
//! Version 1 : les composants des montages du TP1 et de leurs corrigés
//! (docs/CADRAGE.md §1 et §2.4). Pneumatique : premier lot du §3.4.

use serde::{Deserialize, Serialize};

use crate::circuit::ComponentId;
use crate::load::LoadLaw;

/// Nature d'un composant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ComponentKind {
    ElectricMotor,
    ThermalEngine,
    FixedPump,
    VariablePump,
    Valve22,
    Valve32,
    Valve42,
    Valve43,
    CheckValve,
    PilotCheckValve,
    ReliefValve,
    SequenceValve,
    PressureReducingValve,
    CounterbalanceValve,
    Throttle,
    FlowRestrictor,
    FlowRegulator,
    ShutoffValve,
    FlowDivider,
    SingleActingCylinder,
    DoubleActingCylinder,
    DoubleRodCylinder,
    HydraulicMotor,
    RotaryActuator,
    Load,
    Tank,
    Filter,
    Accumulator,
    Tee,
    PressureGauge,
    FlowMeter,
    Tachometer,
    Wattmeter,
    AirSource,
    AirServiceUnit,
    PneuValve32,
    PneuValve52,
    PneuValve53,
    PneuFlowRestrictor,
    PneuThrottle,
    PneuSingleActingCylinder,
    PneuDoubleActingCylinder,
    ShuttleValve,
    TwoPressureValve,
    Silencer,
    AirTank,
    QuickExhaust,
    VacuumGenerator,
    SuctionCup,
    PowerSupply,
    ManualSwitch,
    RelayCoil,
    TimerCoil,
    RelayContact,
    LimitSwitch,
    PressureSwitch,
    SolenoidCoil,
    Lamp,
}

/// Fluide d'un espace de travail.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WorkFluid {
    Oil,
    Air,
}

/// Espace de travail : le catalogue que propose le ruban. Un montage garde le
/// sien (champ `workspace` du `.hpn`). Deux questions séparées : quel fluide
/// ([`Workspace::fluid`] : réglages, couleurs, calcul) et y a-t-il une
/// commande électrique ([`Workspace::is_electrical`] : ruban, distributeurs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Workspace {
    #[default]
    Hydraulic,
    Pneumatic,
    /// Huile, distributeurs à électroaimants.
    ElectroHydraulic,
    /// Air, distributeurs à électroaimants.
    ElectroPneumatic,
}

impl Workspace {
    pub const ALL: [Workspace; 4] = [
        Workspace::Hydraulic,
        Workspace::Pneumatic,
        Workspace::ElectroHydraulic,
        Workspace::ElectroPneumatic,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Workspace::Hydraulic => "Hydraulique",
            Workspace::Pneumatic => "Pneumatique",
            Workspace::ElectroHydraulic => "Électrohydraulique",
            Workspace::ElectroPneumatic => "Électropneumatique",
        }
    }

    pub fn fluid(self) -> WorkFluid {
        match self {
            Workspace::Hydraulic | Workspace::ElectroHydraulic => WorkFluid::Oil,
            Workspace::Pneumatic | Workspace::ElectroPneumatic => WorkFluid::Air,
        }
    }

    /// Commande électrique : les composants 24 V sont sous la main et les
    /// distributeurs se posent avec des électroaimants.
    pub fn is_electrical(self) -> bool {
        match self {
            Workspace::Hydraulic | Workspace::Pneumatic => false,
            Workspace::ElectroHydraulic | Workspace::ElectroPneumatic => true,
        }
    }

    /// Espace omis du fichier (`&self` : demandé par serde).
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Famille d'un composant (groupes du ruban).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Sources,
    Distribution,
    Blocking,
    Pressure,
    Flow,
    /// Cellules logiques pneumatiques (OU, ET).
    Logic,
    Actuators,
    Conditioning,
    Fittings,
    Measurement,
    /// Partie commande électrique (24 V).
    Electrical,
}

impl Family {
    pub const ALL: [Family; 11] = [
        Family::Sources,
        Family::Distribution,
        Family::Blocking,
        Family::Pressure,
        Family::Flow,
        Family::Logic,
        Family::Actuators,
        Family::Conditioning,
        Family::Fittings,
        Family::Measurement,
        Family::Electrical,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Family::Sources => "Sources",
            Family::Distribution => "Distribution",
            Family::Blocking => "Clapets",
            Family::Pressure => "Pression",
            Family::Flow => "Débit",
            Family::Logic => "Logique",
            Family::Actuators => "Actionneurs",
            Family::Conditioning => "Conditionnement",
            Family::Fittings => "Raccords",
            Family::Measurement => "Mesure",
            Family::Electrical => "Électricité",
        }
    }
}

/// Domaine physique d'un orifice : il faut le même aux deux bouts d'une liaison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortDomain {
    Hydraulic,
    Pneumatic,
    /// Huile ou air : prend le domaine de la conduite (raccord en T,
    /// manomètre, débitmètre).
    Fluid,
    /// Arbre en rotation (moteur ↔ pompe).
    Mechanical,
    /// Borne électrique (24 V continu) ; une borne reçoit plusieurs fils.
    Electrical,
}

impl PortDomain {
    /// Vrai pour un orifice où passe un fluide (huile ou air).
    pub fn is_fluid(self) -> bool {
        matches!(self, PortDomain::Hydraulic | PortDomain::Pneumatic | PortDomain::Fluid)
    }

    /// Deux orifices de ces domaines peuvent-ils être reliés ?
    pub fn joins(self, other: PortDomain) -> bool {
        match (self, other) {
            (a, b) if !a.is_fluid() || !b.is_fluid() => a == b,
            (PortDomain::Fluid, _) | (_, PortDomain::Fluid) => true,
            (a, b) => a == b,
        }
    }
}

/// Orifice (ou arbre) d'un composant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub domain: PortDomain,
    /// Échappement : laissé libre, il s'ouvre à l'atmosphère (orifices 3 et 5
    /// d'un distributeur pneumatique) ; on peut y raccorder un silencieux ou
    /// un réducteur de débit.
    pub vent: bool,
}

const fn port(id: &'static str, label: &'static str, domain: PortDomain) -> PortSpec {
    PortSpec {
        id,
        label,
        domain,
        vent: false,
    }
}

const fn hyd(id: &'static str, label: &'static str) -> PortSpec {
    port(id, label, PortDomain::Hydraulic)
}

const fn air(id: &'static str, label: &'static str) -> PortSpec {
    port(id, label, PortDomain::Pneumatic)
}

const fn fluid(id: &'static str, label: &'static str) -> PortSpec {
    port(id, label, PortDomain::Fluid)
}

const fn exhaust(id: &'static str, label: &'static str) -> PortSpec {
    PortSpec {
        vent: true,
        ..air(id, label)
    }
}

const SHAFT: PortSpec = port("shaft", "arbre", PortDomain::Mechanical);

const MOTOR_PORTS: &[PortSpec] = &[SHAFT];
const PUMP_PORTS: &[PortSpec] = &[SHAFT, hyd("in", "aspiration"), hyd("out", "refoulement")];
const ONE_PORT: &[PortSpec] = &[hyd("port", "orifice")];
const CYLINDER_PORTS: &[PortSpec] = &[hyd("cap", "chambre côté fond"), hyd("rod", "chambre côté tige")];
const SINGLE_ACTING_PORTS: &[PortSpec] = &[hyd("cap", "chambre côté fond")];
const DOUBLE_ROD_PORTS: &[PortSpec] = &[hyd("a", "chambre basse"), hyd("b", "chambre haute")];
const MOTOR_HYD_PORTS: &[PortSpec] = &[hyd("A", "A"), hyd("B", "B")];
const VALVE43_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("T", "T"), hyd("A", "A"), hyd("B", "B")];
/// 4/3 : X et Y, pilotages hydrauliques gauche et droit, présents si la
/// commande de ce côté est un pilotage (voir [`Params::has_port`]).
const VALVE43_PILOT_PORTS: &[PortSpec] = &[
    hyd("P", "P"),
    hyd("T", "T"),
    hyd("A", "A"),
    hyd("B", "B"),
    hyd("X", "pilotage X"),
    hyd("Y", "pilotage Y"),
];
const DIVIDER_PORTS: &[PortSpec] = &[hyd("P", "P (entrée)"), hyd("A", "A"), hyd("B", "B")];
const COUNTERBALANCE_PORTS: &[PortSpec] = &[
    hyd("in", "côté vérin"),
    hyd("out", "côté distributeur"),
    hyd("X", "pilotage X"),
];
const VALVE32_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("T", "T"), hyd("A", "A")];
const VALVE22_PORTS: &[PortSpec] = &[hyd("P", "P"), hyd("A", "A")];
const INLINE_PORTS: &[PortSpec] = &[hyd("in", "entrée"), hyd("out", "sortie")];
const PILOT_CHECK_PORTS: &[PortSpec] = &[hyd("in", "entrée"), hyd("out", "sortie"), hyd("X", "pilotage X")];
const TEE_PORTS: &[PortSpec] = &[fluid("1", "voie 1"), fluid("2", "voie 2"), fluid("3", "voie 3")];
const GAUGE_PORTS: &[PortSpec] = &[fluid("port", "orifice")];
const FLOW_METER_PORTS: &[PortSpec] = &[fluid("in", "entrée"), fluid("out", "sortie")];
const AIR_SOURCE_PORTS: &[PortSpec] = &[air("out", "sortie")];
const AIR_ONE_PORT: &[PortSpec] = &[air("port", "orifice")];
const AIR_INLINE_PORTS: &[PortSpec] = &[air("in", "entrée"), air("out", "sortie")];
/// Orifices ISO 5599 : 1 alimentation, 2 et 4 utilisations, 3 et 5
/// échappements, 12 / 14 / 10 pilotages (présents si la commande de ce côté
/// est un pilotage pneumatique, voir [`Params::has_port`]).
const PNEU_VALVE32_PORTS: &[PortSpec] = &[
    air("1", "1 (alimentation)"),
    air("2", "2 (utilisation)"),
    exhaust("3", "3 (échappement)"),
    air("12", "pilotage gauche"),
    air("10", "pilotage droit"),
];
const PNEU_VALVE52_PORTS: &[PortSpec] = &[
    air("1", "1 (alimentation)"),
    air("2", "2 (utilisation)"),
    air("4", "4 (utilisation)"),
    exhaust("3", "3 (échappement)"),
    exhaust("5", "5 (échappement)"),
    air("14", "pilotage 14"),
    air("12", "pilotage 12"),
];
const PNEU_CYLINDER_PORTS: &[PortSpec] = &[air("cap", "chambre côté fond"), air("rod", "chambre côté tige")];
const PNEU_SINGLE_ACTING_PORTS: &[PortSpec] = &[air("cap", "chambre côté fond")];
const QUICK_EXHAUST_PORTS: &[PortSpec] = &[
    air("1", "1 (alimentation)"),
    air("2", "2 (vers le vérin)"),
    exhaust("3", "3 (échappement)"),
];
const VACUUM_PORTS: &[PortSpec] = &[
    air("1", "1 (alimentation)"),
    air("2", "2 (vide)"),
    exhaust("3", "3 (échappement)"),
];
const fn elec(id: &'static str, label: &'static str) -> PortSpec {
    port(id, label, PortDomain::Electrical)
}

const SUPPLY_PORTS: &[PortSpec] = &[elec("+", "+24 V"), elec("0V", "0 V")];
const CONTACT_PORTS: &[PortSpec] = &[elec("1", "borne 1"), elec("2", "borne 2")];
const COIL_PORTS: &[PortSpec] = &[elec("A1", "A1"), elec("A2", "A2")];
const PRESSURE_SWITCH_PORTS: &[PortSpec] = &[
    fluid("p", "prise de pression"),
    elec("1", "borne 1"),
    elec("2", "borne 2"),
];
const LOGIC_PORTS: &[PortSpec] = &[air("a", "entrée a"), air("b", "entrée b"), air("out", "sortie")];

impl ComponentKind {
    pub const ALL: [ComponentKind; 58] = [
        ComponentKind::ElectricMotor,
        ComponentKind::ThermalEngine,
        ComponentKind::FixedPump,
        ComponentKind::VariablePump,
        ComponentKind::Valve43,
        ComponentKind::Valve42,
        ComponentKind::Valve32,
        ComponentKind::Valve22,
        ComponentKind::CheckValve,
        ComponentKind::PilotCheckValve,
        ComponentKind::ReliefValve,
        ComponentKind::SequenceValve,
        ComponentKind::PressureReducingValve,
        ComponentKind::CounterbalanceValve,
        ComponentKind::FlowRestrictor,
        ComponentKind::Throttle,
        ComponentKind::FlowRegulator,
        ComponentKind::ShutoffValve,
        ComponentKind::FlowDivider,
        ComponentKind::DoubleActingCylinder,
        ComponentKind::SingleActingCylinder,
        ComponentKind::DoubleRodCylinder,
        ComponentKind::HydraulicMotor,
        ComponentKind::RotaryActuator,
        ComponentKind::Load,
        ComponentKind::Tank,
        ComponentKind::Filter,
        ComponentKind::Accumulator,
        ComponentKind::Tee,
        ComponentKind::PressureGauge,
        ComponentKind::FlowMeter,
        ComponentKind::Tachometer,
        ComponentKind::Wattmeter,
        ComponentKind::AirSource,
        ComponentKind::AirServiceUnit,
        ComponentKind::PneuValve32,
        ComponentKind::PneuValve52,
        ComponentKind::PneuValve53,
        ComponentKind::PneuFlowRestrictor,
        ComponentKind::PneuThrottle,
        ComponentKind::ShuttleValve,
        ComponentKind::TwoPressureValve,
        ComponentKind::PneuDoubleActingCylinder,
        ComponentKind::PneuSingleActingCylinder,
        ComponentKind::Silencer,
        ComponentKind::AirTank,
        ComponentKind::QuickExhaust,
        ComponentKind::VacuumGenerator,
        ComponentKind::SuctionCup,
        ComponentKind::PowerSupply,
        ComponentKind::ManualSwitch,
        ComponentKind::RelayCoil,
        ComponentKind::TimerCoil,
        ComponentKind::RelayContact,
        ComponentKind::LimitSwitch,
        ComponentKind::PressureSwitch,
        ComponentKind::SolenoidCoil,
        ComponentKind::Lamp,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "Moteur électrique",
            ComponentKind::ThermalEngine => "Moteur thermique",
            ComponentKind::FixedPump => "Pompe à cylindrée fixe",
            ComponentKind::VariablePump => "Pompe à cylindrée variable",
            ComponentKind::CounterbalanceValve => "Valve d'équilibrage",
            ComponentKind::ShutoffValve => "Robinet d'arrêt",
            ComponentKind::FlowDivider => "Diviseur de débit",
            ComponentKind::RotaryActuator => "Vérin rotatif",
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
            ComponentKind::Tachometer => "Tachymètre",
            ComponentKind::Load => "Charge au bout de la tige",
            ComponentKind::Wattmeter => "Wattmètre hydraulique",
            ComponentKind::AirSource => "Source d'air comprimé",
            ComponentKind::AirServiceUnit => "Unité de conditionnement (FRL)",
            ComponentKind::PneuValve32 => "Distributeur pneumatique 3/2",
            ComponentKind::PneuValve52 => "Distributeur pneumatique 5/2",
            ComponentKind::PneuValve53 => "Distributeur pneumatique 5/3",
            ComponentKind::PneuFlowRestrictor => "Réducteur de débit unidirectionnel",
            ComponentKind::PneuThrottle => "Étrangleur bidirectionnel",
            ComponentKind::PneuSingleActingCylinder => "Vérin pneumatique simple effet",
            ComponentKind::PneuDoubleActingCylinder => "Vérin pneumatique double effet",
            ComponentKind::ShuttleValve => "Cellule OU (sélecteur de circuit)",
            ComponentKind::TwoPressureValve => "Cellule ET",
            ComponentKind::Silencer => "Silencieux",
            ComponentKind::AirTank => "Réservoir d'air",
            ComponentKind::QuickExhaust => "Soupape d'échappement rapide",
            ComponentKind::VacuumGenerator => "Générateur de vide (venturi)",
            ComponentKind::SuctionCup => "Ventouse",
            ComponentKind::PowerSupply => "Alimentation 24 V",
            ComponentKind::ManualSwitch => "Bouton-poussoir ou interrupteur",
            ComponentKind::RelayCoil => "Bobine de relais",
            ComponentKind::TimerCoil => "Bobine de relais temporisé",
            ComponentKind::RelayContact => "Contact de relais",
            ComponentKind::LimitSwitch => "Fin de course électrique",
            ComponentKind::PressureSwitch => "Pressostat",
            ComponentKind::SolenoidCoil => "Bobine de distributeur (électroaimant)",
            ComponentKind::Lamp => "Voyant",
        }
    }

    /// Libellé court, sur deux lignes au plus, pour le ruban.
    pub fn short_label(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "Moteur\nélectrique",
            ComponentKind::ThermalEngine => "Moteur\nthermique",
            ComponentKind::FixedPump => "Pompe",
            ComponentKind::VariablePump => "Pompe\nvariable",
            ComponentKind::CounterbalanceValve => "Valve\nd'équilibrage",
            ComponentKind::ShutoffValve => "Robinet\nd'arrêt",
            ComponentKind::FlowDivider => "Diviseur\nde débit",
            ComponentKind::RotaryActuator => "Vérin\nrotatif",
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
            ComponentKind::Tachometer => "Tachymètre",
            ComponentKind::Load => "Charge",
            ComponentKind::Wattmeter => "Wattmètre",
            ComponentKind::AirSource => "Source\nd'air",
            ComponentKind::AirServiceUnit => "FRL",
            ComponentKind::PneuValve32 => "Distributeur\n3/2",
            ComponentKind::PneuValve52 => "Distributeur\n5/2",
            ComponentKind::PneuValve53 => "Distributeur\n5/3",
            ComponentKind::PneuFlowRestrictor => "Réducteur\nde débit",
            ComponentKind::PneuThrottle => "Étrangleur",
            ComponentKind::PneuSingleActingCylinder => "Vérin\nsimple effet",
            ComponentKind::PneuDoubleActingCylinder => "Vérin\ndouble effet",
            ComponentKind::ShuttleValve => "Cellule\nOU",
            ComponentKind::TwoPressureValve => "Cellule\nET",
            ComponentKind::Silencer => "Silencieux",
            ComponentKind::AirTank => "Réservoir\nd'air",
            ComponentKind::QuickExhaust => "Échappement\nrapide",
            ComponentKind::VacuumGenerator => "Générateur\nde vide",
            ComponentKind::SuctionCup => "Ventouse",
            ComponentKind::PowerSupply => "Alimentation\n24 V",
            ComponentKind::ManualSwitch => "Bouton,\ninterrupteur",
            ComponentKind::RelayCoil => "Bobine\nde relais",
            ComponentKind::TimerCoil => "Relais\ntemporisé",
            ComponentKind::RelayContact => "Contact\nde relais",
            ComponentKind::LimitSwitch => "Fin de\ncourse",
            ComponentKind::PressureSwitch => "Pressostat",
            ComponentKind::SolenoidCoil => "Bobine\nd'électrovanne",
            ComponentKind::Lamp => "Voyant",
        }
    }

    /// Préfixe des repères (P1, VDE1…).
    pub fn tag_prefix(self) -> &'static str {
        match self {
            ComponentKind::ElectricMotor => "ME",
            ComponentKind::ThermalEngine => "MT",
            ComponentKind::FixedPump | ComponentKind::VariablePump => "P",
            ComponentKind::CounterbalanceValve => "VEQ",
            ComponentKind::ShutoffValve => "RA",
            ComponentKind::FlowDivider => "DD",
            ComponentKind::RotaryActuator => "VR",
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
            ComponentKind::Tachometer => "TA",
            ComponentKind::Load => "CH",
            ComponentKind::Wattmeter => "W",
            ComponentKind::AirSource => "SA",
            ComponentKind::AirServiceUnit => "FRL",
            ComponentKind::PneuValve32 | ComponentKind::PneuValve52 | ComponentKind::PneuValve53 => "DIS",
            ComponentKind::PneuFlowRestrictor => "RDU",
            ComponentKind::PneuThrottle => "ETR",
            ComponentKind::PneuSingleActingCylinder => "VSE",
            ComponentKind::PneuDoubleActingCylinder => "VDE",
            ComponentKind::ShuttleValve => "OU",
            ComponentKind::TwoPressureValve => "ET",
            ComponentKind::Silencer => "SIL",
            ComponentKind::AirTank => "RES",
            ComponentKind::QuickExhaust => "SER",
            ComponentKind::VacuumGenerator => "GV",
            ComponentKind::SuctionCup => "VEN",
            // Repérage IEC 81346 : G alimentation, S commande manuelle, K
            // relais (ses contacts : C, avec le repère du relais affiché), B
            // capteur, Y électroaimant, H voyant.
            ComponentKind::PowerSupply => "G",
            ComponentKind::ManualSwitch => "S",
            ComponentKind::RelayCoil => "K",
            ComponentKind::TimerCoil => "KT",
            ComponentKind::RelayContact => "C",
            ComponentKind::LimitSwitch | ComponentKind::PressureSwitch => "B",
            ComponentKind::SolenoidCoil => "Y",
            ComponentKind::Lamp => "H",
        }
    }

    /// Composant proposé dans le ruban de cet espace de travail (raccord en
    /// T, appareils de mesure et composants électriques : dans tous).
    pub fn in_workspace(self, workspace: Workspace) -> bool {
        if self == ComponentKind::Load {
            return true;
        }
        match self
            .ports()
            .iter()
            .find(|p| p.domain != PortDomain::Mechanical)
            .map(|p| p.domain)
        {
            Some(PortDomain::Pneumatic) => workspace.fluid() == WorkFluid::Air,
            Some(PortDomain::Fluid | PortDomain::Electrical) => true,
            _ => workspace.fluid() == WorkFluid::Oil,
        }
    }

    pub fn family(self) -> Family {
        use ComponentKind as K;
        match self {
            K::ElectricMotor | K::ThermalEngine | K::FixedPump | K::VariablePump => Family::Sources,
            K::Valve22 | K::Valve32 | K::Valve42 | K::Valve43 => Family::Distribution,
            K::CheckValve | K::PilotCheckValve => Family::Blocking,
            K::ReliefValve | K::SequenceValve | K::PressureReducingValve | K::CounterbalanceValve => Family::Pressure,
            K::Throttle | K::FlowRestrictor | K::FlowRegulator | K::ShutoffValve | K::FlowDivider => Family::Flow,
            K::SingleActingCylinder
            | K::DoubleActingCylinder
            | K::DoubleRodCylinder
            | K::HydraulicMotor
            | K::RotaryActuator
            | K::Load => Family::Actuators,
            K::Tank | K::Filter | K::Accumulator => Family::Conditioning,
            K::Tee => Family::Fittings,
            K::PressureGauge | K::FlowMeter | K::Tachometer | K::Wattmeter => Family::Measurement,
            K::AirSource => Family::Sources,
            K::AirServiceUnit => Family::Conditioning,
            K::PneuValve32 | K::PneuValve52 | K::PneuValve53 => Family::Distribution,
            K::PneuFlowRestrictor | K::PneuThrottle | K::QuickExhaust => Family::Flow,
            K::PneuSingleActingCylinder | K::PneuDoubleActingCylinder | K::SuctionCup => Family::Actuators,
            K::VacuumGenerator => Family::Sources,
            K::AirTank => Family::Conditioning,
            K::ShuttleValve | K::TwoPressureValve => Family::Logic,
            K::Silencer => Family::Conditioning,
            K::PowerSupply
            | K::ManualSwitch
            | K::RelayCoil
            | K::TimerCoil
            | K::RelayContact
            | K::LimitSwitch
            | K::PressureSwitch
            | K::SolenoidCoil
            | K::Lamp => Family::Electrical,
        }
    }

    pub fn ports(self) -> &'static [PortSpec] {
        use ComponentKind as K;
        match self {
            K::ElectricMotor | K::ThermalEngine => MOTOR_PORTS,
            K::FixedPump | K::VariablePump => PUMP_PORTS,
            K::Tank | K::Accumulator => ONE_PORT,
            K::PressureGauge => GAUGE_PORTS,
            K::DoubleActingCylinder => CYLINDER_PORTS,
            K::SingleActingCylinder => SINGLE_ACTING_PORTS,
            K::DoubleRodCylinder => DOUBLE_ROD_PORTS,
            K::HydraulicMotor | K::RotaryActuator => MOTOR_HYD_PORTS,
            K::Valve43 => VALVE43_PILOT_PORTS,
            K::Valve42 => VALVE43_PORTS,
            K::FlowDivider => DIVIDER_PORTS,
            K::CounterbalanceValve => COUNTERBALANCE_PORTS,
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
            | K::ShutoffValve
            | K::Filter => INLINE_PORTS,
            K::FlowMeter => FLOW_METER_PORTS,
            // Le tachymètre désigne l'arbre mesuré dans ses propriétés.
            K::Tachometer => &[],
            // La charge désigne son vérin.
            K::Load => &[],
            K::Wattmeter => INLINE_PORTS,
            K::Tee => TEE_PORTS,
            K::AirSource => AIR_SOURCE_PORTS,
            K::Silencer => AIR_ONE_PORT,
            K::AirServiceUnit | K::PneuFlowRestrictor | K::PneuThrottle => AIR_INLINE_PORTS,
            K::PneuValve32 => PNEU_VALVE32_PORTS,
            K::PneuValve52 | K::PneuValve53 => PNEU_VALVE52_PORTS,
            K::AirTank | K::SuctionCup => AIR_ONE_PORT,
            K::QuickExhaust => QUICK_EXHAUST_PORTS,
            K::VacuumGenerator => VACUUM_PORTS,
            K::PneuDoubleActingCylinder => PNEU_CYLINDER_PORTS,
            K::PneuSingleActingCylinder => PNEU_SINGLE_ACTING_PORTS,
            K::ShuttleValve | K::TwoPressureValve => LOGIC_PORTS,
            K::PowerSupply => SUPPLY_PORTS,
            K::ManualSwitch | K::RelayContact | K::LimitSwitch => CONTACT_PORTS,
            K::RelayCoil | K::TimerCoil | K::SolenoidCoil | K::Lamp => COIL_PORTS,
            K::PressureSwitch => PRESSURE_SWITCH_PORTS,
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
                efficiency_pct: default_motor_efficiency(),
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
            K::VariablePump => Params::VariablePump {
                displacement_cm3: 10.0,
                setting_pct: 100.0,
                compensated: false,
                compensator_bar: 80.0,
                volumetric_efficiency_pct: 92.0,
                mechanical_efficiency_pct: 97.0,
            },
            K::CounterbalanceValve => Params::CounterbalanceValve {
                set_pressure_bar: 100.0,
                pilot_ratio: 4.0,
            },
            K::ShutoffValve => Params::ShutoffValve {
                section_mm2: 20.0,
                opening_pct: 100.0,
            },
            K::FlowDivider => Params::FlowDivider { split_pct: 50.0 },
            K::RotaryActuator => Params::RotaryActuator {
                displacement_cm3: 100.0,
                angle_deg: 180.0,
                load_torque_nm: 20.0,
                inertia_kgm2: 0.05,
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
            K::Tachometer => Params::Tachometer { shaft: None },
            K::Load => Params::Load {
                cylinder: None,
                law: LoadLaw::Constant { force_n: 200.0 },
            },
            K::Wattmeter => Params::Wattmeter,
            K::AirSource => Params::AirSource { pressure_bar: 7.0 },
            K::AirServiceUnit => Params::AirServiceUnit { set_pressure_bar: 6.0 },
            K::PneuValve32 => Params::PneuValve32 {
                normally_open: false,
                actuated: false,
                controls: ControlPreset::PushButtonSpring.controls(false),
                cam: None,
            },
            K::PneuValve52 => Params::PneuValve52 {
                actuated: false,
                controls: ControlPreset::PushButtonSpring.controls(false),
                cam: None,
            },
            K::PneuValve53 => Params::PneuValve53 {
                center: PneuCenter::Closed,
                position: ValvePosition::Center,
                controls: ControlPreset::PushButtonSpring.controls(true),
            },
            K::AirTank => Params::AirTank { volume_l: 1.0 },
            K::QuickExhaust => Params::QuickExhaust,
            K::VacuumGenerator => Params::VacuumGenerator,
            K::SuctionCup => Params::SuctionCup {
                diameter_mm: 40.0,
                load_mass_kg: 2.0,
            },
            K::PneuFlowRestrictor => Params::PneuFlowRestrictor { section_mm2: 1.0 },
            K::PneuThrottle => Params::PneuThrottle { section_mm2: 1.0 },
            K::PneuSingleActingCylinder => Params::PneuSingleActingCylinder {
                piston_diameter_mm: 20.0,
                rod_diameter_mm: 8.0,
                stroke_mm: 50.0,
                spring_force_n: 20.0,
                load_mass_kg: 0.0,
            },
            K::PneuDoubleActingCylinder => Params::PneuDoubleActingCylinder {
                piston_diameter_mm: 32.0,
                rod_diameter_mm: 12.0,
                stroke_mm: 100.0,
                load_mass_kg: 0.0,
                cushioned: false,
            },
            K::ShuttleValve => Params::ShuttleValve,
            K::TwoPressureValve => Params::TwoPressureValve,
            K::Silencer => Params::Silencer,
            K::PowerSupply => Params::PowerSupply,
            K::ManualSwitch => Params::ManualSwitch {
                normally_open: true,
                latching: false,
                actuated: false,
            },
            K::RelayCoil => Params::RelayCoil,
            K::TimerCoil => Params::TimerCoil {
                mode: TimerMode::OnDelay,
                delay_s: 3.0,
            },
            K::RelayContact => Params::RelayContact {
                relay: None,
                normally_open: true,
            },
            K::LimitSwitch => Params::LimitSwitch {
                cam: None,
                normally_open: true,
            },
            K::PressureSwitch => Params::PressureSwitch {
                set_pressure_bar: 50.0,
                normally_open: true,
            },
            K::SolenoidCoil => Params::SolenoidCoil {
                valve: None,
                side: CoilSide::Left,
            },
            K::Lamp => Params::Lamp,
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
    /// Pilotage par la pression (hydraulique ou pneumatique).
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
            Command::Pilot => "pilotage",
        }
    }
}

/// Position centrale d'un distributeur pneumatique 5/3.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PneuCenter {
    /// Les cinq orifices obturés : le vérin s'arrête et reste en pression.
    #[default]
    Closed,
    /// 2 et 4 à l'échappement, 1 obturé : le vérin est libre.
    Exhaust,
    /// 1 vers 2 et 4, échappements obturés : pression des deux côtés.
    Pressure,
}

impl PneuCenter {
    pub const ALL: [PneuCenter; 3] = [PneuCenter::Closed, PneuCenter::Exhaust, PneuCenter::Pressure];

    pub fn label(self) -> &'static str {
        match self {
            PneuCenter::Closed => "fermé",
            PneuCenter::Exhaust => "à l'échappement",
            PneuCenter::Pressure => "sous pression",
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

    /// Électroaimants : à deux positions, un à gauche et rappel par ressort ;
    /// à trois positions, un de chaque côté et centrage par ressorts.
    pub fn solenoids(three_position: bool) -> Self {
        let side = |command, spring| Side { command, spring };
        if three_position {
            Self {
                left: side(Command::Solenoid, true),
                right: side(Command::Solenoid, true),
            }
        } else {
            Self {
                left: side(Command::Solenoid, false),
                right: side(Command::None, true),
            }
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

/// Came d'un distributeur à galet : la tige d'un vérin l'actionne en fin de
/// course (capteur de fin de course a0, a1…).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cam {
    pub cylinder: ComponentId,
    /// Vrai : actionné tige sortie (a1) ; faux : tige rentrée (a0).
    pub extended: bool,
    /// Galet escamotable : actionné seulement quand la tige va vers lui
    /// (impulsion au passage), pas quand elle repart ni à l'arrêt.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub one_way: bool,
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
    /// Pneumatique : pilotage à gauche, rappel par ressort (monostable).
    PilotSpring,
    /// Pneumatique : un pilotage de chaque côté, sans ressort (mémoire).
    DoublePilot,
}

impl ControlPreset {
    pub const ALL: [ControlPreset; 5] = [
        ControlPreset::Levers,
        ControlPreset::PushButtonSpring,
        ControlPreset::Bistable,
        ControlPreset::PilotSpring,
        ControlPreset::DoublePilot,
    ];

    /// Commandes types proposées pour un distributeur de cette nature.
    pub fn for_kind(kind: ComponentKind) -> &'static [ControlPreset] {
        if kind == ComponentKind::PneuValve53 {
            &[
                ControlPreset::PushButtonSpring,
                ControlPreset::Levers,
                ControlPreset::PilotSpring,
            ]
        } else if kind.in_workspace(Workspace::Pneumatic) {
            &[
                ControlPreset::PushButtonSpring,
                ControlPreset::Levers,
                ControlPreset::Bistable,
                ControlPreset::PilotSpring,
                ControlPreset::DoublePilot,
            ]
        } else if kind == ComponentKind::Valve43 {
            &[
                ControlPreset::Levers,
                ControlPreset::PushButtonSpring,
                ControlPreset::Bistable,
                ControlPreset::PilotSpring,
            ]
        } else {
            &[
                ControlPreset::Levers,
                ControlPreset::PushButtonSpring,
                ControlPreset::Bistable,
            ]
        }
    }

    pub fn label(self, three_position: bool) -> &'static str {
        match (self, three_position) {
            (ControlPreset::Levers, _) => "leviers (position gardée)",
            (ControlPreset::PushButtonSpring, false) => "bouton-poussoir, rappel par ressort",
            (ControlPreset::PushButtonSpring, true) => "boutons-poussoirs, centrage par ressorts",
            (ControlPreset::Bistable, _) => "bistable : deux boutons-poussoirs",
            (ControlPreset::PilotSpring, false) => "pilotage pneumatique, rappel par ressort",
            (ControlPreset::PilotSpring, true) => "pilotages par la pression, centrage par ressorts",
            (ControlPreset::DoublePilot, _) => "bistable : double pilotage pneumatique",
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
            (ControlPreset::PilotSpring, false) => Controls {
                left: side(Command::Pilot, false),
                right: side(Command::None, true),
            },
            (ControlPreset::PilotSpring, true) => Controls {
                left: side(Command::Pilot, true),
                right: side(Command::Pilot, true),
            },
            (ControlPreset::DoublePilot, _) => Controls {
                left: side(Command::Pilot, false),
                right: side(Command::Pilot, false),
            },
        }
    }
}

/// Sens de la temporisation d'un relais.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimerMode {
    /// Au travail : les contacts basculent après la durée, bobine alimentée
    /// sans coupure ; ils reviennent aussitôt à la coupure.
    #[default]
    OnDelay,
    /// Au repos : les contacts basculent aussitôt et reviennent quand la
    /// bobine est restée hors tension toute la durée.
    OffDelay,
}

impl TimerMode {
    pub const ALL: [TimerMode; 2] = [TimerMode::OnDelay, TimerMode::OffDelay];

    pub fn label(self) -> &'static str {
        match self {
            TimerMode::OnDelay => "au travail (retard à l'enclenchement)",
            TimerMode::OffDelay => "au repos (retard au déclenchement)",
        }
    }
}

/// Côté d'un distributeur que manœuvre une bobine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CoilSide {
    /// Amène la case de gauche (Y1, 14).
    #[default]
    Left,
    /// Amène la case de droite (Y2, 12).
    Right,
}

/// Rendement d'un moteur asynchrone de 3 kW, 4 pôles, classe IE3 (%) ; aussi
/// celui des montages enregistrés avant ce réglage.
pub fn default_motor_efficiency() -> f64 {
    87.7
}

/// Paramètres d'un composant ; la variante donne sa nature.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Params {
    /// Puissance utile (sur l'arbre) ; rendement supposé constant.
    ElectricMotor {
        rated_power_kw: f64,
        rated_speed_rpm: f64,
        #[serde(default = "default_motor_efficiency")]
        efficiency_pct: f64,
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
    /// Pompe à cylindrée variable : cylindrée maximale, réglage en % ;
    /// compensée, sa cylindrée s'annule quand la pression de refoulement
    /// atteint `compensator_bar`.
    VariablePump {
        displacement_cm3: f64,
        setting_pct: f64,
        #[serde(default)]
        compensated: bool,
        compensator_bar: f64,
        volumetric_efficiency_pct: f64,
        mechanical_efficiency_pct: f64,
    },
    /// Valve d'équilibrage : clapet libre vers le vérin (sortie → entrée) ;
    /// du vérin vers le distributeur, s'ouvre quand p_entrée + rapport ·
    /// p_X atteint le tarage (charge motrice retenue).
    CounterbalanceValve {
        set_pressure_bar: f64,
        pilot_ratio: f64,
    },
    /// Robinet d'arrêt (vanne) : section pleine ouverture et ouverture en %.
    ShutoffValve {
        section_mm2: f64,
        opening_pct: f64,
    },
    /// Diviseur de débit à engrenages : deux éléments liés sur un arbre, la
    /// part `split_pct` du débit d'entrée vers A, le reste vers B, quelles
    /// que soient les charges.
    FlowDivider {
        split_pct: f64,
    },
    /// Vérin rotatif (à palette) : cylindrée par tour, angle de rotation,
    /// couple résistant, inertie de la charge.
    RotaryActuator {
        displacement_cm3: f64,
        angle_deg: f64,
        load_torque_nm: f64,
        inertia_kgm2: f64,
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
    /// Tachymètre : vitesse de rotation de l'arbre d'un composant (pompe,
    /// moteur), désigné dans ses propriétés.
    Tachometer {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        shaft: Option<ComponentId>,
    },
    /// Wattmètre hydraulique en ligne : puissance p · Q qui le traverse.
    Wattmeter,
    /// Réseau d'air comprimé : pression relative maintenue à la sortie.
    AirSource {
        pressure_bar: f64,
    },
    /// Filtre, régulateur de pression à décharge et lubrificateur.
    AirServiceUnit {
        set_pressure_bar: f64,
    },
    #[serde(rename = "pneu_valve32")]
    PneuValve32 {
        #[serde(default)]
        normally_open: bool,
        /// Vrai : case de gauche (actionnée) ; faux : case de droite (repos).
        actuated: bool,
        controls: Controls,
        /// Galet : vérin qui l'actionne.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cam: Option<Cam>,
    },
    #[serde(rename = "pneu_valve52")]
    PneuValve52 {
        actuated: bool,
        controls: Controls,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cam: Option<Cam>,
    },
    /// Étranglement réglable, clapet libre de la sortie vers l'entrée.
    PneuFlowRestrictor {
        section_mm2: f64,
    },
    /// Distributeur 5/3 : centre fermé, à l'échappement ou sous pression.
    #[serde(rename = "pneu_valve53")]
    PneuValve53 {
        center: PneuCenter,
        position: ValvePosition,
        controls: Controls,
    },
    /// Réservoir d'air : volume ajouté au nœud où il est raccordé.
    AirTank {
        volume_l: f64,
    },
    /// Soupape d'échappement rapide : 1 → 2 vers le vérin, 2 → 3 à l'air
    /// libre dès que l'alimentation tombe.
    QuickExhaust,
    /// Générateur de vide à effet venturi : 1 alimentation, 2 vide, 3
    /// échappement.
    VacuumGenerator,
    /// Ventouse qui tient une pièce de `load_mass_kg` par le vide.
    SuctionCup {
        diameter_mm: f64,
        load_mass_kg: f64,
    },
    /// Étrangleur pneumatique, réglable, sans clapet (les deux sens).
    PneuThrottle {
        section_mm2: f64,
    },
    PneuSingleActingCylinder {
        piston_diameter_mm: f64,
        rod_diameter_mm: f64,
        stroke_mm: f64,
        /// Effort du ressort de rappel, tige rentrée.
        spring_force_n: f64,
        load_mass_kg: f64,
    },
    PneuDoubleActingCylinder {
        piston_diameter_mm: f64,
        rod_diameter_mm: f64,
        stroke_mm: f64,
        load_mass_kg: f64,
        /// Amortisseurs de fin de course.
        #[serde(default)]
        cushioned: bool,
    },
    /// Cellule OU : la sortie prend la plus forte des deux pressions d'entrée.
    ShuttleValve,
    /// Cellule ET : la sortie prend la plus faible des deux pressions d'entrée.
    TwoPressureValve,
    Silencer,
    /// Alimentation continue 24 V : bornes + et 0 V.
    PowerSupply,
    /// Contact manœuvré à la main : bouton-poussoir (revient au repos quand
    /// on le lâche) ou interrupteur à accrochage (`latching`).
    ManualSwitch {
        normally_open: bool,
        #[serde(default)]
        latching: bool,
        #[serde(default)]
        actuated: bool,
    },
    /// Bobine de relais (K) : ses contacts la désignent.
    RelayCoil,
    /// Bobine de relais temporisé (KT) : tous ses contacts sont temporisés.
    TimerCoil {
        mode: TimerMode,
        delay_s: f64,
    },
    /// Contact d'un relais, ouvert (NO) ou fermé (NF) au repos ; temporisé
    /// s'il désigne une bobine de relais temporisé.
    RelayContact {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        relay: Option<ComponentId>,
        normally_open: bool,
    },
    /// Fin de course électrique : la tige d'un vérin l'actionne, comme un
    /// galet.
    LimitSwitch {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cam: Option<Cam>,
        normally_open: bool,
    },
    /// Pressostat : contact actionné au-dessus du seuil.
    PressureSwitch {
        set_pressure_bar: f64,
        normally_open: bool,
    },
    /// Bobine d'électroaimant (Y) : manœuvre un côté d'un distributeur.
    SolenoidCoil {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        valve: Option<ComponentId>,
        #[serde(default)]
        side: CoilSide,
    },
    /// Voyant lumineux (H).
    Lamp,
    /// Charge au bout de la tige d'un vérin.
    Load {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cylinder: Option<ComponentId>,
        law: LoadLaw,
    },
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
            Params::VariablePump { .. } => K::VariablePump,
            Params::CounterbalanceValve { .. } => K::CounterbalanceValve,
            Params::ShutoffValve { .. } => K::ShutoffValve,
            Params::FlowDivider { .. } => K::FlowDivider,
            Params::RotaryActuator { .. } => K::RotaryActuator,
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
            Params::Tachometer { .. } => K::Tachometer,
            Params::Load { .. } => K::Load,
            Params::Wattmeter => K::Wattmeter,
            Params::AirSource { .. } => K::AirSource,
            Params::AirServiceUnit { .. } => K::AirServiceUnit,
            Params::PneuValve32 { .. } => K::PneuValve32,
            Params::PneuValve52 { .. } => K::PneuValve52,
            Params::PneuFlowRestrictor { .. } => K::PneuFlowRestrictor,
            Params::PneuValve53 { .. } => K::PneuValve53,
            Params::AirTank { .. } => K::AirTank,
            Params::QuickExhaust => K::QuickExhaust,
            Params::VacuumGenerator => K::VacuumGenerator,
            Params::SuctionCup { .. } => K::SuctionCup,
            Params::PneuThrottle { .. } => K::PneuThrottle,
            Params::PneuSingleActingCylinder { .. } => K::PneuSingleActingCylinder,
            Params::PneuDoubleActingCylinder { .. } => K::PneuDoubleActingCylinder,
            Params::ShuttleValve => K::ShuttleValve,
            Params::TwoPressureValve => K::TwoPressureValve,
            Params::Silencer => K::Silencer,
            Params::PowerSupply => K::PowerSupply,
            Params::ManualSwitch { .. } => K::ManualSwitch,
            Params::RelayCoil => K::RelayCoil,
            Params::TimerCoil { .. } => K::TimerCoil,
            Params::RelayContact { .. } => K::RelayContact,
            Params::LimitSwitch { .. } => K::LimitSwitch,
            Params::PressureSwitch { .. } => K::PressureSwitch,
            Params::SolenoidCoil { .. } => K::SolenoidCoil,
            Params::Lamp => K::Lamp,
        }
    }

    /// Orifice présent sur le symbole : les pilotages d'un distributeur
    /// pneumatique n'existent que si la commande de leur côté est un
    /// pilotage pneumatique.
    pub fn has_port(&self, id: &str) -> bool {
        let pilot = |side: &Side| side.command == Command::Pilot;
        match (self, id) {
            (Params::PneuValve32 { controls, .. }, "12")
            | (Params::Valve43 { controls, .. }, "X")
            | (Params::PneuValve52 { controls, .. } | Params::PneuValve53 { controls, .. }, "14") => {
                pilot(&controls.left)
            }
            (Params::PneuValve32 { controls, .. }, "10")
            | (Params::Valve43 { controls, .. }, "Y")
            | (Params::PneuValve52 { controls, .. } | Params::PneuValve53 { controls, .. }, "12") => {
                pilot(&controls.right)
            }
            _ => self.kind().port(id).is_some(),
        }
    }

    /// Distributeur dont la position suit des signaux (pilotage, galet) :
    /// le moteur de calcul le manœuvre lui-même.
    pub fn is_automatic(&self) -> bool {
        let auto = |s: &Side| matches!(s.command, Command::Pilot | Command::Roller | Command::Solenoid);
        match self {
            Params::Valve22 { controls, .. }
            | Params::Valve32 { controls, .. }
            | Params::Valve42 { controls, .. }
            | Params::Valve43 { controls, .. }
            | Params::PneuValve32 { controls, .. }
            | Params::PneuValve52 { controls, .. }
            | Params::PneuValve53 { controls, .. } => auto(&controls.left) || auto(&controls.right),
            _ => false,
        }
    }

    /// Masse en bout de tige réglée dans un vérin (kg).
    pub fn rod_mass_kg(&self) -> f64 {
        match *self {
            Params::DoubleActingCylinder { load_mass_kg, .. }
            | Params::SingleActingCylinder { load_mass_kg, .. }
            | Params::DoubleRodCylinder { load_mass_kg, .. }
            | Params::PneuDoubleActingCylinder { load_mass_kg, .. }
            | Params::PneuSingleActingCylinder { load_mass_kg, .. } => load_mass_kg.max(0.0),
            _ => 0.0,
        }
    }

    /// Came d'un distributeur à galet.
    pub fn cam(&self) -> Option<Cam> {
        match self {
            Params::PneuValve32 { cam, .. } | Params::PneuValve52 { cam, .. } | Params::LimitSwitch { cam, .. } => *cam,
            _ => None,
        }
    }

    pub fn cam_mut(&mut self) -> Option<&mut Option<Cam>> {
        match self {
            Params::PneuValve32 { cam, .. } | Params::PneuValve52 { cam, .. } | Params::LimitSwitch { cam, .. } => {
                Some(cam)
            }
            _ => None,
        }
    }

    /// Orifices de pilotage gauche et droit d'un distributeur.
    pub fn pilot_ports(&self) -> Option<(&'static str, &'static str)> {
        match self {
            Params::Valve43 { .. } => Some(("X", "Y")),
            Params::PneuValve32 { .. } => Some(("12", "10")),
            Params::PneuValve52 { .. } | Params::PneuValve53 { .. } => Some(("14", "12")),
            _ => None,
        }
    }

    /// Orifices présents sur le symbole (voir [`Params::has_port`]).
    pub fn ports(&self) -> impl Iterator<Item = &'static PortSpec> + '_ {
        self.kind().ports().iter().filter(|p| self.has_port(p.id))
    }

    /// Paramètres numériques, dans les unités de l'atelier, avec leurs bornes.
    pub fn fields_mut(&mut self) -> Vec<Field<'_>> {
        match self {
            Params::ElectricMotor {
                rated_power_kw,
                rated_speed_rpm,
                efficiency_pct,
            } => vec![
                field("Puissance utile", "kW", rated_power_kw, 0.1, 500.0),
                field("Vitesse de rotation", "tr/min", rated_speed_rpm, 100.0, 6000.0),
                field("Rendement", "%", efficiency_pct, 30.0, 100.0),
            ],
            Params::ThermalEngine {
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
            Params::VariablePump {
                displacement_cm3,
                setting_pct,
                compensator_bar,
                volumetric_efficiency_pct,
                mechanical_efficiency_pct,
                ..
            } => vec![
                field("Cylindrée maximale", "cm³/tr", displacement_cm3, 0.1, 500.0),
                field("Réglage de la cylindrée", "%", setting_pct, 0.0, 100.0),
                field("Tarage du compensateur", "bar", compensator_bar, 5.0, 400.0),
                field("Rendement volumétrique", "%", volumetric_efficiency_pct, 50.0, 100.0),
                field("Rendement mécanique", "%", mechanical_efficiency_pct, 50.0, 100.0),
            ],
            Params::CounterbalanceValve {
                set_pressure_bar,
                pilot_ratio,
            } => vec![
                field("Tarage", "bar", set_pressure_bar, 5.0, 400.0),
                field("Rapport de pilotage", "", pilot_ratio, 1.0, 20.0),
            ],
            Params::ShutoffValve {
                section_mm2,
                opening_pct,
            } => vec![
                field("Section pleine ouverture", "mm²", section_mm2, 0.1, 500.0),
                field("Ouverture", "%", opening_pct, 0.0, 100.0),
            ],
            Params::FlowDivider { split_pct } => vec![field("Part du débit vers A", "%", split_pct, 10.0, 90.0)],
            Params::RotaryActuator {
                displacement_cm3,
                angle_deg,
                load_torque_nm,
                inertia_kgm2,
            } => vec![
                field("Cylindrée", "cm³/tr", displacement_cm3, 1.0, 5000.0),
                field("Angle de rotation", "°", angle_deg, 10.0, 360.0),
                field("Couple résistant", "N·m", load_torque_nm, 0.0, 10_000.0),
                field("Inertie de la charge", "kg·m²", inertia_kgm2, 0.001, 100.0),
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
            Params::AirSource { pressure_bar } => vec![field("Pression du réseau", "bar", pressure_bar, 0.5, 12.0)],
            Params::AirServiceUnit { set_pressure_bar } => {
                vec![field("Pression réglée", "bar", set_pressure_bar, 0.5, 10.0)]
            }
            Params::AirTank { volume_l } => vec![field("Volume", "L", volume_l, 0.01, 100.0)],
            Params::PressureSwitch { set_pressure_bar, .. } => {
                vec![field("Seuil", "bar", set_pressure_bar, 0.1, 400.0)]
            }
            Params::TimerCoil { delay_s, .. } => vec![field("Temporisation", "s", delay_s, 0.1, 3600.0)],
            Params::SuctionCup {
                diameter_mm,
                load_mass_kg,
            } => vec![
                field("Diamètre", "mm", diameter_mm, 5.0, 300.0),
                field("Masse de la pièce", "kg", load_mass_kg, 0.0, 200.0),
            ],
            Params::PneuFlowRestrictor { section_mm2 } | Params::PneuThrottle { section_mm2 } => {
                vec![field("Section d'étranglement", "mm²", section_mm2, 0.01, 20.0)]
            }
            Params::PneuSingleActingCylinder {
                piston_diameter_mm,
                rod_diameter_mm,
                stroke_mm,
                spring_force_n,
                load_mass_kg,
            } => vec![
                field("Diamètre du piston", "mm", piston_diameter_mm, 6.0, 320.0),
                field("Diamètre de la tige", "mm", rod_diameter_mm, 3.0, 100.0),
                field("Course", "mm", stroke_mm, 5.0, 2000.0),
                field("Effort du ressort", "N", spring_force_n, 0.0, 5_000.0),
                field("Masse en bout de tige", "kg", load_mass_kg, 0.0, 1_000.0),
            ],
            Params::PneuDoubleActingCylinder {
                piston_diameter_mm,
                rod_diameter_mm,
                stroke_mm,
                load_mass_kg,
                ..
            } => vec![
                field("Diamètre du piston", "mm", piston_diameter_mm, 6.0, 320.0),
                field("Diamètre de la tige", "mm", rod_diameter_mm, 3.0, 100.0),
                field("Course", "mm", stroke_mm, 5.0, 2000.0),
                field("Masse en bout de tige", "kg", load_mass_kg, 0.0, 1_000.0),
            ],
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
            Params::Load { law, .. } => match law {
                LoadLaw::Mass { mass_kg } => vec![field("Masse", "kg", mass_kg, 0.0, 100_000.0)],
                LoadLaw::Constant { force_n } => {
                    vec![field("Effort résistant", "N", force_n, -1.0e6, 1.0e6)]
                }
                LoadLaw::Spring {
                    force_n,
                    stiffness_n_mm,
                } => vec![
                    field("Effort tige rentrée", "N", force_n, 0.0, 1.0e6),
                    field("Raideur", "N/mm", stiffness_n_mm, 0.0, 10_000.0),
                ],
                LoadLaw::Stop {
                    position_mm,
                    stiffness_n_mm,
                } => vec![
                    field("Contact à", "mm", position_mm, 0.0, 3000.0),
                    field("Raideur de la pièce", "N/mm", stiffness_n_mm, 1.0, 100_000.0),
                ],
                // Tableau de points, dans le panneau de propriétés.
                LoadLaw::Curve { .. } => Vec::new(),
            },
            Params::Tank
            | Params::Tee
            | Params::PressureGauge
            | Params::FlowMeter
            | Params::Tachometer { .. }
            | Params::Wattmeter
            | Params::Valve22 { .. }
            | Params::Valve32 { .. }
            | Params::Valve42 { .. }
            | Params::Valve43 { .. }
            | Params::PneuValve32 { .. }
            | Params::PneuValve52 { .. }
            | Params::PneuValve53 { .. }
            | Params::QuickExhaust
            | Params::VacuumGenerator
            | Params::ShuttleValve
            | Params::TwoPressureValve
            | Params::Silencer
            | Params::PowerSupply
            | Params::ManualSwitch { .. }
            | Params::RelayCoil
            | Params::RelayContact { .. }
            | Params::LimitSwitch { .. }
            | Params::SolenoidCoil { .. }
            | Params::Lamp => Vec::new(),
        }
    }

    /// Commandes d'un distributeur.
    pub fn controls_mut(&mut self) -> Option<&mut Controls> {
        match self {
            Params::Valve22 { controls, .. }
            | Params::Valve32 { controls, .. }
            | Params::Valve42 { controls, .. }
            | Params::Valve43 { controls, .. }
            | Params::PneuValve32 { controls, .. }
            | Params::PneuValve52 { controls, .. }
            | Params::PneuValve53 { controls, .. } => Some(controls),
            _ => None,
        }
    }

    pub fn controls(&self) -> Option<&Controls> {
        match self {
            Params::Valve22 { controls, .. }
            | Params::Valve32 { controls, .. }
            | Params::Valve42 { controls, .. }
            | Params::Valve43 { controls, .. }
            | Params::PneuValve32 { controls, .. }
            | Params::PneuValve52 { controls, .. }
            | Params::PneuValve53 { controls, .. } => Some(controls),
            _ => None,
        }
    }

    /// Nombre de cases d'un distributeur.
    pub fn cell_count(&self) -> Option<usize> {
        match self {
            Params::Valve43 { .. } | Params::PneuValve53 { .. } => Some(3),
            Params::ManualSwitch { .. } => Some(2),
            Params::Valve22 { .. }
            | Params::Valve32 { .. }
            | Params::Valve42 { .. }
            | Params::PneuValve32 { .. }
            | Params::PneuValve52 { .. } => Some(2),
            _ => None,
        }
    }

    /// Case où les ressorts ramènent le tiroir, s'il y en a : celle du côté
    /// du ressort, la case centrale si les deux côtés en ont (3 positions).
    pub fn rest_cell(&self) -> Option<usize> {
        if let Params::ManualSwitch { latching, .. } = self {
            return (!latching).then_some(1);
        }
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
        if let Params::ManualSwitch { latching, .. } = self {
            return !latching && cell == 0;
        }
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
        ControlPreset::for_kind(self.kind())
            .iter()
            .copied()
            .find(|p| p.controls(three) == c)
    }

    /// Paramètres d'un composant posé depuis cet espace de travail : avec une
    /// commande électrique, un distributeur reçoit des électroaimants.
    pub fn placed_in(mut self, workspace: Workspace) -> Self {
        let three = self.cell_count() == Some(3);
        if workspace.is_electrical() {
            if let Some(c) = self.controls_mut() {
                *c = Controls::solenoids(three);
            }
        }
        self
    }

    /// Case active d'un distributeur (0 = la plus à gauche).
    pub fn active_cell(&self) -> Option<usize> {
        match self {
            Params::Valve43 { position, .. } | Params::PneuValve53 { position, .. } => {
                ValvePosition::ALL.iter().position(|p| p == position)
            }
            Params::Valve22 { actuated, .. }
            | Params::Valve32 { actuated, .. }
            | Params::Valve42 { actuated, .. }
            | Params::PneuValve32 { actuated, .. }
            | Params::PneuValve52 { actuated, .. }
            | Params::ManualSwitch { actuated, .. } => Some(if *actuated { 0 } else { 1 }),
            _ => None,
        }
    }

    /// Manœuvre un distributeur sur une case. Renvoie vrai si l'état a changé.
    pub fn set_cell(&mut self, cell: usize) -> bool {
        let before = self.active_cell();
        match self {
            Params::Valve43 { position, .. } | Params::PneuValve53 { position, .. } => {
                if let Some(p) = ValvePosition::ALL.get(cell) {
                    *position = *p;
                }
            }
            Params::Valve22 { actuated, .. }
            | Params::Valve32 { actuated, .. }
            | Params::Valve42 { actuated, .. }
            | Params::PneuValve32 { actuated, .. }
            | Params::PneuValve52 { actuated, .. }
            | Params::ManualSwitch { actuated, .. }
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
    fn domains_join_like_the_pipes() {
        use PortDomain as D;
        assert!(D::Hydraulic.joins(D::Fluid) && D::Fluid.joins(D::Pneumatic));
        assert!(!D::Hydraulic.joins(D::Pneumatic));
        assert!(!D::Mechanical.joins(D::Fluid) && D::Mechanical.joins(D::Mechanical));
        assert!(ComponentKind::Tee.in_workspace(Workspace::Pneumatic));
        assert!(ComponentKind::Tee.in_workspace(Workspace::Hydraulic));
        assert!(!ComponentKind::PneuValve52.in_workspace(Workspace::Hydraulic));
        assert!(!ComponentKind::FixedPump.in_workspace(Workspace::Pneumatic));
    }

    /// Chaque espace électrique a exactement le catalogue de son fluide.
    #[test]
    fn electrical_workspaces_keep_the_catalogue_of_their_fluid() {
        for (electrical, plain) in [
            (Workspace::ElectroHydraulic, Workspace::Hydraulic),
            (Workspace::ElectroPneumatic, Workspace::Pneumatic),
        ] {
            assert!(electrical.is_electrical() && !plain.is_electrical());
            assert_eq!(electrical.fluid(), plain.fluid());
            for k in ComponentKind::ALL {
                assert_eq!(k.in_workspace(electrical), k.in_workspace(plain), "{k:?}");
            }
        }
        assert_ne!(Workspace::Hydraulic.fluid(), Workspace::Pneumatic.fluid());
    }

    /// Posé depuis un espace électrique, tout distributeur a des
    /// électroaimants et part de sa case de repos ; ailleurs, rien ne change.
    #[test]
    fn valves_get_solenoids_in_electrical_workspaces() {
        let mut valves = 0;
        for k in ComponentKind::ALL {
            for w in Workspace::ALL {
                let p = k.default_params().placed_in(w);
                if !w.is_electrical() || p.controls().is_none() {
                    assert_eq!(p, k.default_params(), "{k:?} {w:?}");
                    continue;
                }
                valves += 1;
                let c = p.controls().unwrap();
                assert_eq!(c.left.command, Command::Solenoid, "{k:?}");
                let three = p.cell_count() == Some(3);
                assert_eq!(c.right.command == Command::Solenoid, three, "{k:?}");
                assert!(c.right.spring && c.left.spring == three, "{k:?}");
                assert_eq!(p.rest_cell(), p.active_cell(), "{k:?}");
            }
        }
        // 2/2, 3/2, 4/2, 4/3 à l'huile ; 3/2, 5/2, 5/3 à l'air.
        assert_eq!(valves, 7 * 2);
    }

    #[test]
    fn pilot_ports_follow_the_commands() {
        let mut v = ComponentKind::PneuValve52.default_params();
        assert!(!v.has_port("14") && !v.has_port("12") && v.has_port("5"));
        *v.controls_mut().unwrap() = ControlPreset::DoublePilot.controls(false);
        assert!(v.has_port("14") && v.has_port("12"));
        assert_eq!(v.control_preset(), Some(ControlPreset::DoublePilot));
        assert_eq!(v.ports().count(), 7);
        let mut v = ComponentKind::PneuValve32.default_params();
        *v.controls_mut().unwrap() = ControlPreset::PilotSpring.controls(false);
        assert!(v.has_port("12") && !v.has_port("10"));
        assert_eq!(v.rest_cell(), Some(1));
        // Les commandes pneumatiques ne sont pas proposées en hydraulique,
        // sauf le pilotage du 4/3 (orifices X et Y).
        assert!(!ControlPreset::for_kind(ComponentKind::Valve42).contains(&ControlPreset::PilotSpring));
        let mut v = ComponentKind::Valve43.default_params();
        assert!(!v.has_port("X") && v.ports().count() == 4);
        *v.controls_mut().unwrap() = ControlPreset::PilotSpring.controls(true);
        assert!(v.has_port("X") && v.has_port("Y") && v.is_automatic());
        assert_eq!(v.rest_cell(), Some(1));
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
