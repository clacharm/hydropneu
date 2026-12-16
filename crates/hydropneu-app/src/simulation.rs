//! Simulation d'un document : moteur, marche/pause, vitesse du temps.

use hydropneu_core::sim::{SimError, Simulation};
use hydropneu_core::{Circuit, Params, PortRef};

/// Facteurs de vitesse proposés (temps simulé / temps réel).
pub const SPEEDS: [f64; 6] = [0.1, 0.25, 1.0, 2.0, 5.0, 10.0];

/// Durée d'un pas à pas (s).
pub const STEP_S: f64 = 0.1;

/// Pas simulé maximal en une image : au-delà (fenêtre en arrière-plan,
/// image lente), le temps simulé prend du retard plutôt que de bloquer.
const MAX_FRAME_S: f64 = 0.1;

/// État affiché par le ruban et la barre flottante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Status {
    pub started: bool,
    pub running: bool,
    pub speed: f64,
    pub time: f64,
}

impl Status {
    pub const STOPPED: Self = Self {
        started: false,
        running: false,
        speed: 1.0,
        time: 0.0,
    };
}

/// Libellé d'un facteur de vitesse.
pub fn speed_label(speed: f64) -> String {
    // Le plus court des affichages exacts : 0,1 ; 0,25 ; 1 ; 10.
    let text = (0..=3)
        .map(|d| fr(speed, d))
        .find(|t| (t.replace(',', ".").parse::<f64>().unwrap_or(f64::NAN) - speed).abs() < 1e-9)
        .unwrap_or_else(|| fr(speed, 2));
    format!("× {text}")
}

pub struct Run {
    pub engine: Simulation,
    pub running: bool,
    pub speed: f64,
}

impl Run {
    pub fn new(circuit: &Circuit, speed: f64) -> Self {
        Self {
            engine: Simulation::new(circuit),
            running: true,
            speed,
        }
    }

    /// Avance d'une image de durée `frame_s` (temps réel) si la simulation
    /// est en marche.
    pub fn tick(&mut self, circuit: &Circuit, frame_s: f64) -> Result<(), SimError> {
        if !self.running {
            return Ok(());
        }
        self.engine.advance(circuit, (frame_s * self.speed).min(MAX_FRAME_S))
    }

    pub fn time(&self) -> f64 {
        self.engine.time()
    }

    pub fn status(&self) -> Status {
        Status {
            started: true,
            running: self.running,
            speed: self.speed,
            time: self.time(),
        }
    }

    /// Pression à un orifice (bar), 0 si inconnu.
    pub fn pressure(&self, circuit: &Circuit, port: &PortRef) -> f64 {
        self.engine.pressure_bar(circuit, port).unwrap_or(0.0)
    }
}

/// Pression de référence pour colorer les conduites : le plus haut tarage
/// des limiteurs du montage, 100 bar à défaut.
pub fn color_scale_bar(circuit: &Circuit) -> f64 {
    circuit
        .components
        .iter()
        .filter_map(|c| match c.params {
            Params::ReliefValve { cracking_pressure_bar } => Some(cracking_pressure_bar),
            _ => None,
        })
        .reduce(f64::max)
        .unwrap_or(100.0)
        .max(1.0)
}

/// Temps simulé affiché (s), à la française.
pub fn format_time(t: f64) -> String {
    format!("t = {t:.2} s").replace('.', ",")
}

/// Nombre affiché avec une virgule décimale.
pub fn fr(value: f64, decimals: usize) -> String {
    format!("{value:.decimals$}").replace('.', ",")
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydropneu_core::examples::montage1;

    #[test]
    fn runs_only_when_started() {
        let c = montage1();
        let mut run = Run::new(&c, 1.0);
        run.tick(&c, 0.05).unwrap();
        assert!((run.time() - 0.05).abs() < 1e-9);
        run.running = false;
        run.tick(&c, 0.05).unwrap();
        assert!((run.time() - 0.05).abs() < 1e-9);
    }

    #[test]
    fn a_slow_frame_does_not_block() {
        let c = montage1();
        let mut run = Run::new(&c, 10.0);
        run.tick(&c, 2.0).unwrap();
        assert!((run.time() - MAX_FRAME_S).abs() < 1e-9);
    }

    #[test]
    fn scale_follows_the_relief_valve() {
        assert_eq!(color_scale_bar(&montage1()), 100.0);
        assert_eq!(format_time(1.5), "t = 1,50 s");
        let labels: Vec<String> = SPEEDS.iter().map(|s| speed_label(*s)).collect();
        assert_eq!(labels, ["× 0,1", "× 0,25", "× 1", "× 2", "× 5", "× 10"]);
    }
}
