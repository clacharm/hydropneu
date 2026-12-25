//! Enregistrement des mesures pendant la simulation : manomètres,
//! débitmètres, wattmètres, tachymètres, vérins (position, vitesse de tige) et moteurs hydrauliques,
//! échantillonnés à pas de temps simulé fixe, puis exportés en CSV.

use hydropneu_core::sim::Simulation;
use hydropneu_core::{Circuit, ComponentId, ComponentKind, Params, PortRef};

/// Période d'échantillonnage au départ (s de temps simulé) : 1 ms, sous le
/// pas maximal du calcul (2 ms), pour suivre les transitoires (à-coups au
/// démarrage d'un vérin, arrivée en butée). Le moteur s'arrête exactement à
/// chaque échantillon : ce sont des états calculés, pas des interpolations.
pub const PERIOD_S: f64 = 0.001;

/// Au-delà de ce nombre d'échantillons (2 min à 1 ms), un sur deux est
/// retiré et la période doublée : la mémoire reste bornée quelle que soit la
/// durée du TP.
const MAX_SAMPLES: usize = 120_000;

/// Unité d'une voie ; une bande de courbes par unité.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Unit {
    Bar,
    Lpm,
    Mm,
    CmPerS,
    Rpm,
    Watt,
    Degree,
    Newton,
}

impl Unit {
    /// Ordre des bandes, de haut en bas.
    pub const ALL: [Unit; 8] = [
        Unit::Bar,
        Unit::Lpm,
        Unit::Watt,
        Unit::Newton,
        Unit::Mm,
        Unit::CmPerS,
        Unit::Degree,
        Unit::Rpm,
    ];

    pub fn symbol(self) -> &'static str {
        match self {
            Unit::Bar => "bar",
            Unit::Lpm => "L/min",
            Unit::Mm => "mm",
            Unit::CmPerS => "cm/s",
            Unit::Rpm => "tr/min",
            Unit::Watt => "W",
            Unit::Degree => "°",
            Unit::Newton => "N",
        }
    }

    /// Grandeur tracée dans la bande.
    pub fn quantity(self) -> &'static str {
        match self {
            Unit::Bar => "Pression",
            Unit::Lpm => "Débit",
            Unit::Mm => "Position de tige",
            Unit::CmPerS => "Vitesse de tige",
            Unit::Rpm => "Vitesse de rotation",
            Unit::Watt => "Puissance",
            Unit::Degree => "Angle",
            Unit::Newton => "Effort",
        }
    }

    /// Décimales des valeurs affichées et exportées.
    pub fn decimals(self) -> usize {
        match self {
            Unit::Bar | Unit::Mm => 2,
            Unit::Lpm | Unit::CmPerS => 3,
            Unit::Rpm | Unit::Watt | Unit::Degree | Unit::Newton => 1,
        }
    }
}

/// Ce que mesure une voie.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Probe {
    /// Manomètre.
    Gauge,
    /// Débitmètre (débit qui le traverse de « in » vers « out »).
    Flow,
    RodPosition,
    RodSpeed,
    MotorSpeed,
    /// Tachymètre : vitesse de l'arbre qu'il désigne.
    Tachometer,
    /// Wattmètre : puissance hydraulique qui le traverse.
    Power,
    /// Vérin rotatif : angle de la palette.
    Angle,
    /// Charge : effort opposé à la tige.
    Load,
}

impl Probe {
    pub fn unit(self) -> Unit {
        match self {
            Probe::Gauge => Unit::Bar,
            Probe::Flow => Unit::Lpm,
            Probe::RodPosition => Unit::Mm,
            Probe::RodSpeed => Unit::CmPerS,
            Probe::MotorSpeed | Probe::Tachometer => Unit::Rpm,
            Probe::Power => Unit::Watt,
            Probe::Angle => Unit::Degree,
            Probe::Load => Unit::Newton,
        }
    }

    fn read(self, circuit: &Circuit, engine: &Simulation, id: ComponentId) -> f64 {
        let v = match self {
            Probe::Gauge => engine.pressure_bar(circuit, &PortRef::new(id, "port")),
            Probe::Flow => engine.flow_lpm(circuit, &PortRef::new(id, "in")),
            Probe::RodPosition => engine.rod(id).map(|r| r.position_mm),
            Probe::RodSpeed => engine.rod(id).map(|r| r.velocity_mm_s / 10.0),
            Probe::MotorSpeed => engine.motor_speed_rpm(id),
            Probe::Tachometer => match circuit.component(id).map(|c| &c.params) {
                Some(Params::Tachometer { shaft: Some(shaft) }) => engine.shaft_speed_rpm(*shaft),
                _ => None,
            },
            Probe::Power => engine.power_w(circuit, id),
            Probe::Angle => engine.rotation(id).map(|(a, _)| a),
            Probe::Load => engine.load_force_n(circuit, id),
        };
        v.unwrap_or(f64::NAN)
    }
}

/// Une grandeur enregistrée.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub component: ComponentId,
    pub probe: Probe,
    /// Repère du composant au départ de la simulation (MA1, V1…).
    pub tag: String,
    /// Rang de la voie dans l'enregistrement : fixe sa couleur par défaut,
    /// qui ne change pas quand on masque les autres.
    pub slot: usize,
}

/// Identité d'une voie d'un essai à l'autre (l'affichage la retrouve).
pub type ChannelKey = (ComponentId, Probe);

impl Channel {
    pub fn unit(&self) -> Unit {
        self.probe.unit()
    }

    pub fn key(&self) -> ChannelKey {
        (self.component, self.probe)
    }

    /// Libellé court, dans la liste et les bulles : « MA1 », « V1 position ».
    pub fn label(&self) -> String {
        match self.probe {
            Probe::Gauge
            | Probe::Flow
            | Probe::MotorSpeed
            | Probe::Tachometer
            | Probe::Power
            | Probe::Angle
            | Probe::Load => self.tag.clone(),
            Probe::RodPosition => format!("{} position", self.tag),
            Probe::RodSpeed => format!("{} vitesse", self.tag),
        }
    }

    /// En-tête de colonne CSV : « MA1 pression (bar) ».
    fn column(&self) -> String {
        let what = match self.probe {
            Probe::Gauge => "pression",
            Probe::Flow => "débit",
            Probe::RodPosition => "position tige",
            Probe::RodSpeed => "vitesse tige",
            Probe::MotorSpeed | Probe::Tachometer => "vitesse",
            Probe::Power => "puissance",
            Probe::Angle => "angle",
            Probe::Load => "effort",
        };
        format!("{} {what} ({})", self.tag, self.unit().symbol())
    }
}

/// Fenêtre de temps affichée.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Window {
    #[default]
    All,
    Last(f64),
}

impl Window {
    pub const ALL: [Window; 3] = [Window::All, Window::Last(30.0), Window::Last(10.0)];

    pub fn label(self) -> String {
        match self {
            Window::All => "Tout".to_owned(),
            Window::Last(s) => format!("{s:.0} s"),
        }
    }
}

pub struct Recording {
    pub channels: Vec<Channel>,
    pub times: Vec<f64>,
    /// Une série par voie, alignée sur `times` ; NaN si la grandeur manque.
    pub values: Vec<Vec<f64>>,
    period: f64,
}

impl Recording {
    /// Voies de tous les appareils du montage, dans l'ordre du circuit.
    pub fn new(circuit: &Circuit) -> Self {
        let mut channels: Vec<Channel> = Vec::new();
        let mut push = |c: &hydropneu_core::Component, probe: Probe| {
            let slot = channels.len();
            channels.push(Channel {
                component: c.id,
                probe,
                tag: c.tag.clone(),
                slot,
            });
        };
        for c in &circuit.components {
            match c.kind() {
                ComponentKind::PressureGauge => push(c, Probe::Gauge),
                ComponentKind::FlowMeter => push(c, Probe::Flow),
                ComponentKind::Wattmeter => push(c, Probe::Power),
                ComponentKind::Tachometer => push(c, Probe::Tachometer),
                ComponentKind::HydraulicMotor => push(c, Probe::MotorSpeed),
                ComponentKind::RotaryActuator => push(c, Probe::Angle),
                ComponentKind::Load => push(c, Probe::Load),
                ComponentKind::SingleActingCylinder
                | ComponentKind::DoubleActingCylinder
                | ComponentKind::DoubleRodCylinder
                | ComponentKind::PneuSingleActingCylinder
                | ComponentKind::PneuDoubleActingCylinder => {
                    push(c, Probe::RodPosition);
                    push(c, Probe::RodSpeed);
                }
                _ => {}
            }
        }
        let values = vec![Vec::new(); channels.len()];
        Self {
            channels,
            times: Vec::new(),
            values,
            period: PERIOD_S,
        }
    }

    /// Instant du prochain échantillon (s).
    pub fn next_sample(&self) -> f64 {
        // Multiples exacts de la période : pas de dérive des instants.
        self.times
            .last()
            .map_or(0.0, |t| ((t / self.period).round() + 1.0) * self.period)
    }

    /// Relève toutes les voies à l'instant courant du moteur.
    pub fn sample(&mut self, circuit: &Circuit, engine: &Simulation) {
        self.times.push(engine.time());
        for (ch, series) in self.channels.iter().zip(&mut self.values) {
            series.push(ch.probe.read(circuit, engine, ch.component));
        }
        if self.times.len() > MAX_SAMPLES {
            self.decimate();
        }
    }

    fn decimate(&mut self) {
        let keep_even = |v: &mut Vec<f64>| {
            let mut i = 0;
            v.retain(|_| {
                i += 1;
                i % 2 == 1
            });
        };
        keep_even(&mut self.times);
        for series in &mut self.values {
            keep_even(series);
        }
        self.period *= 2.0;
    }

    pub fn duration(&self) -> f64 {
        self.times.last().copied().unwrap_or(0.0)
    }

    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }

    /// Indice de l'échantillon le plus proche de `t`.
    pub fn index_at(&self, t: f64) -> Option<usize> {
        if self.times.is_empty() {
            return None;
        }
        let i = self.times.partition_point(|x| *x < t);
        if i == 0 {
            return Some(0);
        }
        if i >= self.times.len() {
            return Some(self.times.len() - 1);
        }
        Some(if t - self.times[i - 1] <= self.times[i] - t {
            i - 1
        } else {
            i
        })
    }

    /// Dernière valeur d'une voie.
    pub fn last(&self, channel: usize) -> Option<f64> {
        self.values.get(channel)?.last().copied().filter(|v| v.is_finite())
    }

    /// Tableau CSV pour un tableur français : « ; » entre colonnes, virgule
    /// décimale, BOM UTF-8 pour que les accents passent, toutes les voies.
    pub fn to_csv(&self) -> String {
        let mut out = String::from("\u{feff}t (s)");
        for ch in &self.channels {
            out.push(';');
            out.push_str(&ch.column());
        }
        out.push_str("\r\n");
        for (i, t) in self.times.iter().enumerate() {
            out.push_str(&fr(*t, 3));
            for (ch, series) in self.channels.iter().zip(&self.values) {
                out.push(';');
                let v = series[i];
                if v.is_finite() {
                    out.push_str(&fr(v, ch.unit().decimals()));
                }
            }
            out.push_str("\r\n");
        }
        out
    }
}

fn fr(value: f64, decimals: usize) -> String {
    // Pas de « -0,000 » dans le tableur.
    let s = format!("{value:.decimals$}");
    let s = if s.trim_start_matches('-').chars().all(|c| c == '0' || c == '.') {
        s.trim_start_matches('-').to_owned()
    } else {
        s
    };
    s.replace('.', ",")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use hydropneu_core::examples::montage1;
    use hydropneu_core::{GridPos, Params, ValvePosition};

    /// Montage 1 avec un manomètre au refoulement de la pompe.
    pub(crate) fn with_gauge() -> Circuit {
        let mut c = montage1();
        let pump = c
            .components
            .iter()
            .find(|x| x.kind() == ComponentKind::FixedPump)
            .unwrap()
            .id;
        // Manomètre sur la sortie de la pompe : piquage par un T.
        let out = c
            .connections
            .iter()
            .position(|k| [&k.a, &k.b].contains(&&PortRef::new(pump, "out")))
            .unwrap();
        let gauge = c.add(Params::PressureGauge, GridPos::new(-30, -30));
        let tee = c
            .insert_tee(out, GridPos::new(-30, -25), Vec::new(), Vec::new())
            .unwrap();
        c.connect(PortRef::new(tee, "3"), PortRef::new(gauge, "port"), Vec::new())
            .unwrap();
        c
    }

    #[test]
    fn channels_follow_the_instruments() {
        let rec = Recording::new(&with_gauge());
        let labels: Vec<String> = rec.channels.iter().map(Channel::label).collect();
        assert!(labels.iter().any(|l| l.starts_with("MA")), "{labels:?}");
        assert!(labels.iter().any(|l| l.ends_with("position")), "{labels:?}");
        assert!(labels.iter().any(|l| l.ends_with("vitesse")), "{labels:?}");
        // Une couleur par voie, même dans un graphe commun.
        let slots: Vec<usize> = rec.channels.iter().map(|c| c.slot).collect();
        assert_eq!(slots, (0..rec.channels.len()).collect::<Vec<_>>());
    }

    #[test]
    fn samples_and_exports() {
        let mut c = with_gauge();
        assert!(c.issues().is_empty(), "{:?}", c.issues());
        if let Some(Params::Valve43 { position, .. }) = c
            .components
            .iter_mut()
            .find(|x| x.kind() == ComponentKind::Valve43)
            .map(|x| &mut x.params)
        {
            *position = ValvePosition::Left;
        }
        let mut engine = Simulation::new(&c);
        let mut rec = Recording::new(&c);
        rec.sample(&c, &engine);
        while engine.time() < 1.0 - 1e-9 {
            let dt = rec.next_sample() - engine.time();
            engine.advance(&c, dt).unwrap();
            rec.sample(&c, &engine);
        }
        assert_eq!(rec.times.len(), (1.0 / PERIOD_S).round() as usize + 1);
        let gauge = rec.channels.iter().position(|ch| ch.probe == Probe::Gauge).unwrap();
        // Le manomètre lit la pression de refoulement de la pompe.
        let p = rec.last(gauge).unwrap();
        let pump = c
            .components
            .iter()
            .find(|x| x.kind() == ComponentKind::FixedPump)
            .unwrap()
            .id;
        let out = engine.pressure_bar(&c, &PortRef::new(pump, "out")).unwrap();
        assert!(p > 0.1 && (p - out).abs() < 1e-9, "manomètre {p} bar, pompe {out} bar");
        let pos = rec
            .channels
            .iter()
            .position(|ch| ch.probe == Probe::RodPosition)
            .unwrap();
        assert!(rec.last(pos).unwrap() > 10.0);
        let last = rec.times.len() - 1;
        assert_eq!(rec.index_at(0.5004), Some(last / 2));
        assert_eq!(rec.index_at(-3.0), Some(0));
        assert_eq!(rec.index_at(9.0), Some(last));

        let csv = rec.to_csv();
        let mut lines = csv.lines();
        let head = lines.next().unwrap();
        assert!(head.starts_with("\u{feff}t (s);"), "{head}");
        assert!(
            head.contains("pression (bar)") && head.contains("position tige (mm)"),
            "{head}"
        );
        assert_eq!(lines.clone().count(), rec.times.len());
        let last = lines.last().unwrap();
        assert!(last.starts_with("1,000;"), "{last}");
        // Instants exacts : multiples de la période, sans dérive.
        assert_eq!(rec.times[990], 0.99);
        assert_eq!(last.split(';').count(), rec.channels.len() + 1);
    }

    #[test]
    fn long_runs_are_decimated() {
        let c = montage1();
        let engine = Simulation::new(&c);
        let mut rec = Recording::new(&c);
        for _ in 0..=MAX_SAMPLES {
            rec.sample(&c, &engine);
        }
        assert_eq!(rec.times.len(), MAX_SAMPLES / 2 + 1);
        assert!(rec.values.iter().all(|v| v.len() == rec.times.len()));
        assert!((rec.period - 2.0 * PERIOD_S).abs() < 1e-12);
        assert_eq!(fr(-0.0001, 2), "0,00");
        assert_eq!(fr(-1.5, 1), "-1,5");
    }
}
