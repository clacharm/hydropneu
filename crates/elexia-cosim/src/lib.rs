//! Co-simulation de moteurs ELEXIA : ELEN, ENER, HYDROPNEU…
//!
//! Chaque technologie garde son moteur ; un adaptateur l'expose par le trait
//! [`CoSimEngine`] (variables de couplage nommées, avance jusqu'à un instant,
//! arrêt sur événement). L'[`Orchestrator`] avance tous les moteurs par
//! macro-pas, échange les variables au début de chaque macro-pas (un pas de
//! retard, comme l'arbre MCC d'ENER) et coupe le macro-pas au premier
//! événement annoncé. Conception : docs/CADRAGE.md §3.6.
//!
//! Crate neutre, sans dépendance, destinée à rejoindre `crates/common/`
//! d'ELEXIA.

use std::fmt;

/// Domaine physique d'un port de couplage, avec sa paire effort / flux.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Domain {
    /// Arbre : couple ↔ vitesse angulaire.
    Rotation,
    /// Tige, chariot : force ↔ vitesse.
    Translation,
    /// Tension ↔ courant.
    Electrical,
    /// Pression ↔ débit volumique.
    Hydraulic,
    /// Pression ↔ débit massique.
    Pneumatic,
    /// Signal logique ou analogique (pas de puissance échangée).
    Signal,
}

/// Grandeur physique : nom et unité SI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quantity {
    pub name: &'static str,
    pub unit: &'static str,
}

const fn q(name: &'static str, unit: &'static str) -> Quantity {
    Quantity { name, unit }
}

impl Domain {
    pub fn effort(self) -> Quantity {
        match self {
            Domain::Rotation => q("couple", "N·m"),
            Domain::Translation => q("force", "N"),
            Domain::Electrical => q("tension", "V"),
            Domain::Hydraulic | Domain::Pneumatic => q("pression", "Pa"),
            Domain::Signal => q("valeur", "1"),
        }
    }

    pub fn flow(self) -> Quantity {
        match self {
            Domain::Rotation => q("vitesse angulaire", "rad/s"),
            Domain::Translation => q("vitesse", "m/s"),
            Domain::Electrical => q("courant", "A"),
            Domain::Hydraulic => q("débit volumique", "m³/s"),
            Domain::Pneumatic => q("débit massique", "kg/s"),
            Domain::Signal => q("valeur", "1"),
        }
    }
}

/// Sens d'une variable de couplage, vu du moteur.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// Le moteur la reçoit (`set_input`).
    Input,
    /// Le moteur la calcule (`output`).
    Output,
}

/// Variable de couplage exposée par un moteur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub name: String,
    /// Unité SI, comparée telle quelle à l'autre bout d'une liaison.
    pub unit: String,
    pub direction: Direction,
}

impl Variable {
    pub fn input(name: &str, unit: &str) -> Self {
        Self {
            name: name.to_owned(),
            unit: unit.to_owned(),
            direction: Direction::Input,
        }
    }

    pub fn output(name: &str, unit: &str) -> Self {
        Self {
            name: name.to_owned(),
            unit: unit.to_owned(),
            direction: Direction::Output,
        }
    }
}

/// Résultat d'une avance.
#[derive(Clone, Debug, PartialEq)]
pub enum Advance {
    /// L'instant demandé est atteint.
    Reached,
    /// Arrêt plus tôt sur un événement (fin de course, pressostat, clapet…).
    Event { time: f64, label: String },
}

#[derive(Clone, Debug, PartialEq)]
pub enum CoSimError {
    UnknownEngine(EngineId),
    UnknownVariable { engine: String, name: String },
    WrongDirection { engine: String, name: String },
    UnitMismatch { from: String, to: String },
    Engine { engine: String, message: String },
}

impl fmt::Display for CoSimError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoSimError::UnknownEngine(id) => write!(f, "moteur n° {} inconnu", id.0),
            CoSimError::UnknownVariable { engine, name } => write!(f, "{engine} n'a pas de variable « {name} »"),
            CoSimError::WrongDirection { engine, name } => {
                write!(f, "« {name} » de {engine} n'a pas le bon sens pour cette liaison")
            }
            CoSimError::UnitMismatch { from, to } => write!(f, "unités incompatibles : {from} → {to}"),
            CoSimError::Engine { engine, message } => write!(f, "{engine} : {message}"),
        }
    }
}

impl std::error::Error for CoSimError {}

/// Ce qu'un moteur doit offrir pour être co-simulé.
pub trait CoSimEngine {
    /// Nom affiché (« HYDROPNEU », « ENER »…).
    fn name(&self) -> &str;

    fn variables(&self) -> Vec<Variable>;

    fn set_input(&mut self, name: &str, value: f64) -> Result<(), CoSimError>;

    fn output(&self, name: &str) -> Result<f64, CoSimError>;

    /// Temps simulé atteint (s).
    fn time(&self) -> f64;

    /// Avance jusqu'à `t`, ou moins loin si un événement survient.
    fn advance_to(&mut self, t: f64) -> Result<Advance, CoSimError>;

    /// Prochain instant d'événement déjà connu (temporisation, fin de rampe).
    fn next_event_hint(&self) -> Option<f64> {
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct EngineId(pub usize);

#[derive(Clone, Debug, PartialEq)]
struct Link {
    from: (EngineId, String),
    to: (EngineId, String),
}

/// Événement relevé pendant un macro-pas.
#[derive(Clone, Debug, PartialEq)]
pub struct EventRecord {
    pub engine: EngineId,
    pub time: f64,
    pub label: String,
}

/// Tolérance sur les instants (s).
const TIME_EPS: f64 = 1e-12;

/// Ordonnanceur maître des moteurs couplés.
pub struct Orchestrator {
    engines: Vec<Box<dyn CoSimEngine>>,
    links: Vec<Link>,
    macro_step: f64,
}

impl Orchestrator {
    /// `macro_step` : intervalle d'échange des variables (s), typiquement 1 à 10 ms.
    pub fn new(macro_step: f64) -> Self {
        Self {
            engines: Vec::new(),
            links: Vec::new(),
            macro_step,
        }
    }

    pub fn add(&mut self, engine: Box<dyn CoSimEngine>) -> EngineId {
        self.engines.push(engine);
        EngineId(self.engines.len() - 1)
    }

    pub fn engine(&self, id: EngineId) -> Result<&dyn CoSimEngine, CoSimError> {
        self.engines
            .get(id.0)
            .map(|e| e.as_ref())
            .ok_or(CoSimError::UnknownEngine(id))
    }

    fn variable(&self, id: EngineId, name: &str) -> Result<Variable, CoSimError> {
        let engine = self.engine(id)?;
        engine
            .variables()
            .into_iter()
            .find(|v| v.name == name)
            .ok_or_else(|| CoSimError::UnknownVariable {
                engine: engine.name().to_owned(),
                name: name.to_owned(),
            })
    }

    /// Relie une sortie d'un moteur à une entrée d'un autre, de même unité.
    pub fn link(&mut self, from: EngineId, output: &str, to: EngineId, input: &str) -> Result<(), CoSimError> {
        let out = self.variable(from, output)?;
        let inp = self.variable(to, input)?;
        if out.direction != Direction::Output {
            return Err(CoSimError::WrongDirection {
                engine: self.engine(from)?.name().to_owned(),
                name: output.to_owned(),
            });
        }
        if inp.direction != Direction::Input {
            return Err(CoSimError::WrongDirection {
                engine: self.engine(to)?.name().to_owned(),
                name: input.to_owned(),
            });
        }
        if out.unit != inp.unit {
            return Err(CoSimError::UnitMismatch {
                from: out.unit,
                to: inp.unit,
            });
        }
        self.links.push(Link {
            from: (from, output.to_owned()),
            to: (to, input.to_owned()),
        });
        Ok(())
    }

    /// Temps commun : celui du moteur le moins avancé.
    pub fn time(&self) -> f64 {
        self.engines
            .iter()
            .map(|e| e.time())
            .fold(f64::INFINITY, f64::min)
            .min(f64::MAX)
    }

    fn exchange(&mut self) -> Result<(), CoSimError> {
        for i in 0..self.links.len() {
            let (from, ref output) = self.links[i].from;
            let value = self.engine(from)?.output(output)?;
            let (to, ref input) = self.links[i].to;
            let input = input.clone();
            self.engines
                .get_mut(to.0)
                .ok_or(CoSimError::UnknownEngine(to))?
                .set_input(&input, value)?;
        }
        Ok(())
    }

    /// Un macro-pas : échange, puis avance de chaque moteur en retard.
    pub fn step(&mut self) -> Result<Vec<EventRecord>, CoSimError> {
        if self.engines.is_empty() {
            return Ok(Vec::new());
        }
        let t0 = self.time();
        let target = self
            .engines
            .iter()
            .filter_map(|e| e.next_event_hint())
            .filter(|&h| h > t0 + TIME_EPS)
            .fold(t0 + self.macro_step, f64::min);
        self.exchange()?;
        let mut events = Vec::new();
        for (i, engine) in self.engines.iter_mut().enumerate() {
            if engine.time() + TIME_EPS >= target {
                continue;
            }
            if let Advance::Event { time, label } = engine.advance_to(target)? {
                events.push(EventRecord {
                    engine: EngineId(i),
                    time,
                    label,
                });
            }
        }
        Ok(events)
    }

    /// Enchaîne les macro-pas jusqu'à `t_end`.
    pub fn run_until(&mut self, t_end: f64) -> Result<Vec<EventRecord>, CoSimError> {
        let mut events = Vec::new();
        while self.time() + TIME_EPS < t_end {
            events.extend(self.step()?);
        }
        Ok(events)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Moteur électrique : couple linéaire en glissement, inertie J.
    struct Motor {
        t: f64,
        omega: f64,
        load: f64,
    }

    const K: f64 = 2.0;
    const OMEGA_S: f64 = 157.0;
    const J: f64 = 0.05;

    impl CoSimEngine for Motor {
        fn name(&self) -> &str {
            "moteur"
        }
        fn variables(&self) -> Vec<Variable> {
            vec![
                Variable::input("couple_charge", "N·m"),
                Variable::output("vitesse", "rad/s"),
            ]
        }
        fn set_input(&mut self, name: &str, value: f64) -> Result<(), CoSimError> {
            match name {
                "couple_charge" => {
                    self.load = value;
                    Ok(())
                }
                _ => Err(CoSimError::UnknownVariable {
                    engine: "moteur".into(),
                    name: name.into(),
                }),
            }
        }
        fn output(&self, _: &str) -> Result<f64, CoSimError> {
            Ok(self.omega)
        }
        fn time(&self) -> f64 {
            self.t
        }
        fn advance_to(&mut self, t: f64) -> Result<Advance, CoSimError> {
            let dt: f64 = 1e-4;
            while self.t < t {
                let h = dt.min(t - self.t);
                self.omega += h * (K * (OMEGA_S - self.omega) - self.load) / J;
                self.t += h;
            }
            Ok(Advance::Reached)
        }
    }

    /// Pompe vue de l'arbre : couple proportionnel à la vitesse.
    struct Pump {
        t: f64,
        omega: f64,
        stop_at: Option<f64>,
    }

    const C: f64 = 0.05;

    impl CoSimEngine for Pump {
        fn name(&self) -> &str {
            "pompe"
        }
        fn variables(&self) -> Vec<Variable> {
            vec![Variable::input("vitesse", "rad/s"), Variable::output("couple", "N·m")]
        }
        fn set_input(&mut self, _: &str, value: f64) -> Result<(), CoSimError> {
            self.omega = value;
            Ok(())
        }
        fn output(&self, _: &str) -> Result<f64, CoSimError> {
            Ok(C * self.omega)
        }
        fn time(&self) -> f64 {
            self.t
        }
        fn advance_to(&mut self, t: f64) -> Result<Advance, CoSimError> {
            if let Some(te) = self.stop_at {
                if t > te {
                    self.t = te;
                    self.stop_at = None;
                    return Ok(Advance::Event {
                        time: te,
                        label: "fin de course".into(),
                    });
                }
            }
            self.t = t;
            Ok(Advance::Reached)
        }
    }

    fn coupled(stop_at: Option<f64>) -> (Orchestrator, EngineId, EngineId) {
        let mut o = Orchestrator::new(1e-3);
        let m = o.add(Box::new(Motor {
            t: 0.0,
            omega: 0.0,
            load: 0.0,
        }));
        let p = o.add(Box::new(Pump {
            t: 0.0,
            omega: 0.0,
            stop_at,
        }));
        o.link(m, "vitesse", p, "vitesse").unwrap();
        o.link(p, "couple", m, "couple_charge").unwrap();
        (o, m, p)
    }

    #[test]
    fn motor_and_pump_reach_equilibrium() {
        let (mut o, m, _) = coupled(None);
        o.run_until(2.0).unwrap();
        let omega = o.engine(m).unwrap().output("vitesse").unwrap();
        let expected = K * OMEGA_S / (K + C);
        assert!((omega - expected).abs() / expected < 1e-3, "{omega} ≠ {expected}");
    }

    #[test]
    fn event_cuts_the_macro_step() {
        let (mut o, _, p) = coupled(Some(0.0123));
        let events = o.run_until(0.02).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].engine, p);
        assert!((events[0].time - 0.0123).abs() < 1e-12);
        assert!(o.time() >= 0.02 - 1e-12);
    }

    #[test]
    fn next_hint_limits_the_step() {
        struct Timer {
            t: f64,
        }
        impl CoSimEngine for Timer {
            fn name(&self) -> &str {
                "tempo"
            }
            fn variables(&self) -> Vec<Variable> {
                Vec::new()
            }
            fn set_input(&mut self, _: &str, _: f64) -> Result<(), CoSimError> {
                Ok(())
            }
            fn output(&self, _: &str) -> Result<f64, CoSimError> {
                Ok(0.0)
            }
            fn time(&self) -> f64 {
                self.t
            }
            fn advance_to(&mut self, t: f64) -> Result<Advance, CoSimError> {
                self.t = t;
                Ok(Advance::Reached)
            }
            fn next_event_hint(&self) -> Option<f64> {
                Some(0.0004)
            }
        }
        let mut o = Orchestrator::new(1e-3);
        o.add(Box::new(Timer { t: 0.0 }));
        o.step().unwrap();
        assert!((o.time() - 0.0004).abs() < 1e-12);
    }

    #[test]
    fn links_are_checked() {
        let (mut o, m, p) = coupled(None);
        assert!(matches!(
            o.link(m, "couple_charge", p, "vitesse"),
            Err(CoSimError::WrongDirection { .. })
        ));
        assert!(matches!(
            o.link(p, "couple", p, "vitesse"),
            Err(CoSimError::UnitMismatch { .. })
        ));
        assert!(matches!(
            o.link(m, "inconnue", p, "vitesse"),
            Err(CoSimError::UnknownVariable { .. })
        ));
    }

    #[test]
    fn domains_have_si_units() {
        assert_eq!(Domain::Hydraulic.effort().unit, "Pa");
        assert_eq!(Domain::Rotation.flow().unit, "rad/s");
    }
}
