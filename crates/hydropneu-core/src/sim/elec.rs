//! Partie commande électrique (docs/CADRAGE.md §7, étape 8 d).
//!
//! Logique de contacts en 24 V continu, sans courants ni tensions
//! intermédiaires : les fils et les contacts fermés réunissent des bornes ;
//! une charge (bobine, voyant) est alimentée quand l'une de ses bornes est
//! reliée au + et l'autre au 0 V. Les relais changent leurs contacts, donc
//! le calcul recommence jusqu'à ce qu'ils ne bougent plus (auto-maintien,
//! verrouillages).

use std::collections::{HashMap, HashSet};

use crate::catalog::{Params, PortDomain, TimerMode};
use crate::circuit::{Circuit, ComponentId, PortRef};

/// Relais qui battent (montage oscillant) : on garde le dernier état.
const MAX_PASSES: usize = 32;

/// Potentiel d'une borne.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Potential {
    /// Reliée au + de l'alimentation.
    Plus,
    /// Reliée au 0 V.
    Zero,
    /// Reliée ni à l'un ni à l'autre.
    Floating,
}

/// Bornes électriques réunies par les fils.
#[derive(Clone, Debug, Default)]
pub(super) struct Wiring {
    /// Nœud de chaque borne, par composant.
    node: HashMap<ComponentId, Vec<(&'static str, usize)>>,
    count: usize,
}

fn find(parent: &mut [usize], i: usize) -> usize {
    let mut r = i;
    while parent[r] != r {
        r = parent[r];
    }
    let mut i = i;
    while parent[i] != r {
        let next = parent[i];
        parent[i] = r;
        i = next;
    }
    r
}

fn union(parent: &mut [usize], a: usize, b: usize) {
    let (ra, rb) = (find(parent, a), find(parent, b));
    if ra != rb {
        parent[ra] = rb;
    }
}

impl Wiring {
    pub fn new(circuit: &Circuit) -> Self {
        let mut flat: HashMap<(ComponentId, &'static str), usize> = HashMap::new();
        for c in &circuit.components {
            for p in c.kind().ports() {
                if p.domain == PortDomain::Electrical {
                    let n = flat.len();
                    flat.insert((c.id, p.id), n);
                }
            }
        }
        let mut parent: Vec<usize> = (0..flat.len()).collect();
        let key = |r: &PortRef| {
            let c = circuit.component(r.component)?;
            let spec = c.kind().port(&r.port)?;
            flat.get(&(c.id, spec.id)).copied()
        };
        for conn in &circuit.connections {
            if let (Some(a), Some(b)) = (key(&conn.a), key(&conn.b)) {
                union(&mut parent, a, b);
            }
        }
        let mut roots: HashMap<usize, usize> = HashMap::new();
        let mut entries: Vec<_> = flat.into_iter().collect();
        entries.sort_by_key(|(_, i)| *i);
        let mut node: HashMap<ComponentId, Vec<(&'static str, usize)>> = HashMap::new();
        for ((id, port), i) in entries {
            let r = find(&mut parent, i);
            let n = roots.len();
            node.entry(id).or_default().push((port, *roots.entry(r).or_insert(n)));
        }
        Self {
            node,
            count: roots.len(),
        }
    }

    pub fn node(&self, id: ComponentId, port: &str) -> Option<usize> {
        self.node.get(&id)?.iter().find(|(p, _)| *p == port).map(|(_, n)| *n)
    }

    fn pair(&self, id: ComponentId, a: &str, b: &str) -> Option<(usize, usize)> {
        Some((self.node(id, a)?, self.node(id, b)?))
    }
}

/// État de la partie commande après un calcul.
#[derive(Clone, Debug, Default)]
pub(super) struct State {
    /// Relais dont les contacts sont basculés : bobine alimentée, ou
    /// temporisation écoulée (ou en cours) d'un relais temporisé.
    pub relays: HashSet<ComponentId>,
    /// Charges alimentées : bobines de relais et de distributeurs, voyants.
    pub energized: HashSet<ComponentId>,
    /// Contacts fermés (boutons, contacts de relais, capteurs).
    pub closed: HashSet<ComponentId>,
    /// Capteurs actionnés (fins de course, pressostats).
    pub sensed: HashSet<ComponentId>,
    /// Potentiel de chaque nœud.
    pub potential: Vec<Potential>,
    /// Le + touche le 0 V par des contacts fermés : rien n'est alimenté.
    pub short: bool,
    /// Temporisations commencées : instant de départ (temps simulé, s).
    pub timers: HashMap<ComponentId, f64>,
}

/// Tolérance sur l'échéance d'une temporisation (s) : le pas de calcul
/// s'arrête dessus, aux arrondis près.
const TIMER_EPSILON: f64 = 1.0e-9;

/// Contacts d'un relais temporisé basculés ou non à l'instant `now`. `start` :
/// départ de la temporisation en cours, effacé dès que la bobine change d'état
/// ou que la durée est écoulée.
fn timer_output(mode: TimerMode, delay_s: f64, on: bool, was_out: bool, start: &mut Option<f64>, now: f64) -> bool {
    // La bobine demande l'état que les contacts n'ont pas encore.
    let waiting = match mode {
        TimerMode::OnDelay => on && !was_out,
        TimerMode::OffDelay => !on && was_out,
    };
    if waiting && now - *start.get_or_insert(now) < delay_s - TIMER_EPSILON {
        return was_out;
    }
    *start = None;
    on
}

/// Sortie d'un relais temporisé sans compter de durée : au travail il revient
/// aussitôt, au repos il bascule aussitôt.
fn immediate_output(mode: TimerMode, on: bool, was_out: bool) -> bool {
    match mode {
        TimerMode::OnDelay => was_out && on,
        TimerMode::OffDelay => was_out || on,
    }
}

/// Changements d'un relais temporisé à un même instant à partir desquels il
/// se commande lui-même (par son propre contact).
const SELF_DRIVEN_CHANGES: usize = 3;

fn set(all: &mut HashSet<ComponentId>, id: ComponentId, present: bool) {
    if present {
        all.insert(id);
    } else {
        all.remove(&id);
    }
}

/// Contact fermé ou non, d'après les relais et les capteurs actuels.
fn contact_closed(
    id: ComponentId,
    params: &Params,
    relays: &HashSet<ComponentId>,
    sensed: &HashSet<ComponentId>,
) -> Option<bool> {
    Some(match *params {
        Params::ManualSwitch {
            normally_open,
            actuated,
            ..
        } => actuated == normally_open,
        Params::RelayContact { relay, normally_open } => relay.is_some_and(|r| relays.contains(&r)) == normally_open,
        Params::LimitSwitch { normally_open, .. } | Params::PressureSwitch { normally_open, .. } => {
            sensed.contains(&id) == normally_open
        }
        _ => return None,
    })
}

/// Résout la logique des contacts ; `previous` donne l'état des relais au
/// pas précédent (mémoire d'un auto-maintien, temporisations), `now` le temps
/// simulé (s).
///
/// Tout se passe au même instant : une temporisation suit la bobine à chaque
/// passe pour ses bascules immédiates, mais son départ, sa remise à zéro et
/// son échéance ne se décident que sur un état stable. Une bobine reprise par
/// un autre contact au même instant n'est donc pas coupée.
pub(super) fn solve(
    wiring: &Wiring,
    parts: &[(ComponentId, &Params)],
    sensed: HashSet<ComponentId>,
    previous: &State,
    now: f64,
) -> State {
    let mut relays = previous.relays.clone();
    let mut timers = previous.timers.clone();
    // Contacts temporisés basculés avant les bascules immédiates de cet instant.
    let mut committed = previous.relays.clone();
    // Changements de chaque relais temporisé pendant ce calcul.
    let mut changes: HashMap<ComponentId, usize> = HashMap::new();
    // Bobines vues sous tension, hors tension, dans la seconde moitié des
    // passes : les deux si un relais bat sans fin.
    let (mut seen_on, mut seen_off) = (HashSet::new(), HashSet::new());
    let mut state = State::default();
    for pass in 1..=MAX_PASSES {
        let mut parent: Vec<usize> = (0..wiring.count).collect();
        let mut closed = HashSet::new();
        for &(id, params) in parts {
            let Some(true) = contact_closed(id, params, &relays, &sensed) else {
                continue;
            };
            closed.insert(id);
            if let Some((a, b)) = wiring.pair(id, "1", "2") {
                union(&mut parent, a, b);
            }
        }
        let mut plus = HashSet::new();
        let mut zero = HashSet::new();
        for &(id, params) in parts {
            if matches!(params, Params::PowerSupply) {
                if let Some((p, z)) = wiring.pair(id, "+", "0V") {
                    plus.insert(find(&mut parent, p));
                    zero.insert(find(&mut parent, z));
                }
            }
        }
        let short = plus.intersection(&zero).next().is_some();
        let mut energized = HashSet::new();
        if !short {
            for &(id, params) in parts {
                if !matches!(
                    params,
                    Params::RelayCoil | Params::TimerCoil { .. } | Params::SolenoidCoil { .. } | Params::Lamp
                ) {
                    continue;
                }
                let Some((a, b)) = wiring.pair(id, "A1", "A2") else {
                    continue;
                };
                let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
                if (plus.contains(&ra) && zero.contains(&rb)) || (zero.contains(&ra) && plus.contains(&rb)) {
                    energized.insert(id);
                }
            }
        }
        let mut next = HashSet::new();
        for &(id, params) in parts {
            let on = energized.contains(&id);
            let out = match *params {
                Params::RelayCoil => on,
                Params::TimerCoil { mode, .. } => {
                    if pass > MAX_PASSES / 2 {
                        if on { &mut seen_on } else { &mut seen_off }.insert(id);
                    }
                    let mut out = immediate_output(mode, on, committed.contains(&id));
                    if out != relays.contains(&id) {
                        let n = changes.entry(id).or_default();
                        *n += 1;
                        // Coupé, revenu, coupé encore : il se commande
                        // lui-même, la coupure est réelle.
                        if *n >= SELF_DRIVEN_CHANGES {
                            out = immediate_output(mode, on, relays.contains(&id));
                            set(&mut committed, id, out);
                        }
                    }
                    out
                }
                _ => false,
            };
            set(&mut next, id, out);
        }
        let settled = next == relays;
        if settled {
            // Échéances : les contacts basculent, le calcul reprend.
            for &(id, params) in parts {
                let Params::TimerCoil { mode, delay_s } = *params else {
                    continue;
                };
                let was_out = committed.contains(&id);
                let start = &mut timers.get(&id).copied();
                let out = timer_output(mode, delay_s, energized.contains(&id), was_out, start, now);
                if out != next.contains(&id) {
                    timers.remove(&id);
                    changes.remove(&id);
                    set(&mut committed, id, out);
                    set(&mut next, id, out);
                }
            }
        }
        // Fin du calcul : départs et remises à zéro.
        if (settled && next == relays) || pass == MAX_PASSES {
            for &(id, params) in parts {
                let Params::TimerCoil { mode, delay_s } = *params else {
                    continue;
                };
                let on = match mode {
                    _ if settled => energized.contains(&id),
                    // Un relais bat : ni alimentation ni coupure continue.
                    TimerMode::OnDelay => !seen_off.contains(&id),
                    TimerMode::OffDelay => seen_on.contains(&id),
                };
                let mut start = timers.remove(&id);
                let out = timer_output(mode, delay_s, on, committed.contains(&id), &mut start, now);
                set(&mut next, id, out);
                timers.extend(start.map(|s| (id, s)));
            }
        }
        let potential = (0..wiring.count)
            .map(|n| {
                let r = find(&mut parent, n);
                if plus.contains(&r) {
                    Potential::Plus
                } else if zero.contains(&r) {
                    Potential::Zero
                } else {
                    Potential::Floating
                }
            })
            .collect();
        let stable = next == relays;
        state = State {
            relays: next.clone(),
            energized,
            closed,
            sensed: sensed.clone(),
            potential,
            short,
            timers: timers.clone(),
        };
        if stable {
            break;
        }
        relays = next;
    }
    state
}
