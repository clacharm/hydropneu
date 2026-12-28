//! Simulation d'un document : moteur, marche/pause, vitesse du temps.

use hydropneu_core::sim::{SimError, Simulation};
use hydropneu_core::{Circuit, Params, PortRef};

use crate::recording::Recording;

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
    /// Mesures enregistrées depuis le départ.
    pub recording: Recording,
}

impl Run {
    pub fn new(circuit: &Circuit, speed: f64) -> Self {
        let engine = Simulation::new(circuit);
        let mut recording = Recording::new(circuit);
        recording.sample(circuit, &engine);
        Self {
            engine,
            running: true,
            speed,
            recording,
        }
    }

    /// Débit de la conduite `index` et son sens : « 6,90 L/min  P1 → T1 » ;
    /// « — » si le montage ne le fixe pas.
    pub fn pipe_flow_text(&self, circuit: &Circuit, index: usize) -> String {
        let flow = self.engine.pipe_flow_lpm(circuit, index);
        let (Some(q), Some(conn)) = (flow, circuit.connections.get(index)) else {
            return "—".to_owned();
        };
        if q.abs() < 0.005 {
            return format!("{} L/min", fr(0.0, 2));
        }
        let (from, to) = if q > 0.0 {
            (&conn.a, &conn.b)
        } else {
            (&conn.b, &conn.a)
        };
        let tag = |r: &PortRef| circuit.component(r.component).map_or("?", |c| c.tag.as_str());
        format!("{} L/min  {} → {}", fr(q.abs(), 2), tag(from), tag(to))
    }

    /// Avance d'une image de durée `frame_s` (temps réel) si la simulation
    /// est en marche.
    pub fn tick(&mut self, circuit: &mut Circuit, frame_s: f64) -> Result<(), SimError> {
        if !self.running {
            return Ok(());
        }
        self.advance(circuit, (frame_s * self.speed).min(MAX_FRAME_S))
    }

    /// Avance de `dt` secondes simulées en relevant les mesures à chaque
    /// période d'échantillonnage (indépendant de la cadence d'affichage).
    /// Les distributeurs manœuvrés par le calcul (pilotage, galet) sont
    /// recopiés dans le montage à chaque période.
    pub fn advance(&mut self, circuit: &mut Circuit, dt: f64) -> Result<(), SimError> {
        let end = self.engine.time() + dt;
        while self.engine.time() < end - 1.0e-9 {
            let next = self.recording.next_sample();
            let t = self.engine.time();
            self.engine.advance(circuit, (next - t).min(end - t).max(1.0e-9))?;
            for (id, cell) in self.engine.valve_cells() {
                if let Some(c) = circuit.component_mut(id) {
                    c.params.set_cell(cell);
                }
            }
            if self.engine.time() >= next - 1.0e-9 {
                self.recording.sample(circuit, &self.engine);
            }
        }
        Ok(())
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

/// Classe de pression d'une conduite, colorée selon le code usuel des
/// schémas animés (rouge : pression de service, orange : intermédiaire,
/// bleu : retour, violet : surpression, vert : aspiration / dépression).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PressureClass {
    Over,
    High,
    Intermediate,
    Ambient,
    Depression,
}

/// Sous ce seuil (bar), la pression est basse : un retour au réservoir, ou une
/// conduite qui alimente un récepteur peu chargé.
const AMBIENT_MAX_BAR: f64 = 1.0;
/// Fraction du tarage à partir de laquelle la pression est « haute ».
const HIGH_FRACTION: f64 = 0.85;
/// Au-delà du tarage (marge de la surpression d'ouverture), surpression.
const OVER_FRACTION: f64 = 1.1;
/// Sous ce seuil (bar), dépression (cavitation).
const DEPRESSION_BAR: f64 = -0.3;

impl PressureClass {
    /// Ordre de la légende, de la plus haute à la plus basse.
    pub const ALL: [PressureClass; 5] = [
        PressureClass::Over,
        PressureClass::High,
        PressureClass::Intermediate,
        PressureClass::Ambient,
        PressureClass::Depression,
    ];

    /// Classe d'une pression `bar` pour un circuit taré à `scale` bar.
    pub fn of(bar: f64, scale: f64) -> Self {
        if bar < DEPRESSION_BAR {
            PressureClass::Depression
        } else if bar < AMBIENT_MAX_BAR {
            PressureClass::Ambient
        } else if bar > scale * OVER_FRACTION {
            PressureClass::Over
        } else if bar >= scale * HIGH_FRACTION {
            PressureClass::High
        } else {
            PressureClass::Intermediate
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PressureClass::Over => "Surpression",
            PressureClass::High => "Haute pression",
            PressureClass::Intermediate => "Pression intermédiaire",
            PressureClass::Ambient => "Basse pression",
            PressureClass::Depression => "Dépression",
        }
    }

    /// Plage de la classe, en bar, pour la légende.
    pub fn range(self, scale: f64) -> String {
        let b = |v: f64| {
            let v = (v * 10.0).round() / 10.0;
            fr(v, if v.fract() == 0.0 { 0 } else { 1 })
        };
        match self {
            PressureClass::Over => format!("> {} bar", b(scale * OVER_FRACTION)),
            PressureClass::High => format!("{} à {} bar", b(scale * HIGH_FRACTION), b(scale * OVER_FRACTION)),
            PressureClass::Intermediate => format!("{} à {} bar", b(AMBIENT_MAX_BAR), b(scale * HIGH_FRACTION)),
            PressureClass::Ambient => format!("{} à {} bar", b(DEPRESSION_BAR), b(AMBIENT_MAX_BAR)),
            PressureClass::Depression => format!("< {} bar", b(DEPRESSION_BAR)),
        }
    }

    pub fn color(self) -> egui::Color32 {
        use egui::Color32;
        match self {
            PressureClass::Over => Color32::from_rgb(0xa8, 0x5c, 0xf0),
            PressureClass::High => Color32::from_rgb(0xe5, 0x48, 0x4d),
            PressureClass::Intermediate => Color32::from_rgb(0xf0, 0x9a, 0x2a),
            PressureClass::Ambient => Color32::from_rgb(0x3e, 0x8e, 0xde),
            PressureClass::Depression => Color32::from_rgb(0x30, 0xa4, 0x6c),
        }
    }
}

/// Pression de référence pour colorer les conduites : le plus haut tarage
/// des limiteurs du montage ; en pneumatique, la pression du réseau ; 100 bar
/// à défaut.
pub fn color_scale_bar(circuit: &Circuit) -> f64 {
    let max = |f: fn(&Params) -> Option<f64>| circuit.components.iter().filter_map(|c| f(&c.params)).reduce(f64::max);
    // Tarage du limiteur en hydraulique, pression du réseau en pneumatique.
    max(|p| match p {
        Params::ReliefValve { cracking_pressure_bar } => Some(*cracking_pressure_bar),
        _ => None,
    })
    .or_else(|| {
        max(|p| match p {
            Params::AirSource { pressure_bar } => Some(*pressure_bar),
            _ => None,
        })
    })
    .unwrap_or(100.0)
    .max(0.5)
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
        let mut c = montage1();
        let mut run = Run::new(&c, 1.0);
        run.tick(&mut c, 0.05).unwrap();
        assert!((run.time() - 0.05).abs() < 1e-9);
        run.running = false;
        run.tick(&mut c, 0.05).unwrap();
        assert!((run.time() - 0.05).abs() < 1e-9);
    }

    /// Distributeur bloqué : le débit de la pompe se lit avant, dans et après
    /// la branche du limiteur, et il est nul vers le distributeur.
    #[test]
    fn the_flow_text_follows_the_oil_through_the_tee() {
        let mut c = montage1();
        let mut run = Run::new(&c, 1.0);
        run.advance(&mut c, 1.0).unwrap();
        let tag = |r: &PortRef| c.component(r.component).unwrap().tag.clone();
        let mut full = 0;
        for (k, conn) in c.connections.iter().enumerate() {
            let text = run.pipe_flow_text(&c, k);
            let (a, b) = (tag(&conn.a), tag(&conn.b));
            if [&a, &b].iter().any(|t| t.starts_with("T1")) && [&a, &b].iter().any(|t| t.starts_with("DIS")) {
                assert_eq!(text, "0,00 L/min", "{a} – {b}");
            }
            full += usize::from(text.starts_with("6,90 L/min  "));
        }
        // Réservoir → pompe, pompe → T, T → limiteur, limiteur → réservoir.
        assert_eq!(full, 4);
    }

    #[test]
    fn a_slow_frame_does_not_block() {
        let mut c = montage1();
        let mut run = Run::new(&c, 10.0);
        run.tick(&mut c, 2.0).unwrap();
        assert!((run.time() - MAX_FRAME_S).abs() < 1e-9);
        // Un échantillon par milliseconde, quelle que soit la durée de l'image.
        let expected = (MAX_FRAME_S / crate::recording::PERIOD_S).round() as usize + 1;
        assert_eq!(run.recording.times.len(), expected);
    }

    #[test]
    fn scale_follows_the_relief_valve() {
        assert_eq!(color_scale_bar(&montage1()), 100.0);
        assert_eq!(format_time(1.5), "t = 1,50 s");
        use PressureClass as P;
        let classes: Vec<_> = [-0.8, 0.2, 40.0, 100.5, 178.0]
            .iter()
            .map(|b| P::of(*b, 100.0))
            .collect();
        assert_eq!(classes, [P::Depression, P::Ambient, P::Intermediate, P::High, P::Over]);
        assert_eq!(P::High.range(100.0), "85 à 110 bar");
        assert_eq!(P::Ambient.range(100.0), "-0,3 à 1 bar");
        let labels: Vec<String> = SPEEDS.iter().map(|s| speed_label(*s)).collect();
        assert_eq!(labels, ["× 0,1", "× 0,25", "× 1", "× 2", "× 5", "× 10"]);
    }
}
