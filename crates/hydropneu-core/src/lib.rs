//! Modèle de circuit et moteur de calcul d'HYDROPNEU.
//!
//! Cette crate n'a aucune dépendance d'interface : elle est appelée par
//! l'application (`hydropneu-app`), et pourra l'être par le lanceur ELEXIA ou
//! un moteur WebAssembly. Voir `docs/CADRAGE.md` §3.
//!
//! Les paramètres des composants sont saisis dans les unités de l'atelier
//! (bar, L/min, cm³/tr, mm) ; le solveur travaillera en SI (module [`units`]).

pub mod calc;
pub mod catalog;
pub mod circuit;
pub mod examples;
pub mod load;
pub mod settings;
pub mod sim;
pub mod units;

pub use catalog::{
    Cam, CoilSide, Command, ComponentKind, ControlPreset, Controls, Family, Field, Params, PneuCenter, PortDomain,
    PortSpec, Side, TimerMode, ValveCenter, ValvePosition, WorkFluid, Workspace,
};
pub use circuit::{
    Circuit, CircuitError, Component, ComponentId, Connection, CouplingLink, GridPos, Issue, PortRef, Rotation,
};
pub use load::LoadLaw;
pub use settings::Settings;
