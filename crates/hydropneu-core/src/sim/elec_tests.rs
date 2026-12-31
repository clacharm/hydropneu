//! Validation de la partie commande électrique (docs/CADRAGE.md §7, 8 d).

use super::*;
use crate::catalog::{CoilSide, ComponentKind as K, TimerMode};
use crate::examples;

fn all(c: &Circuit, kind: K) -> Vec<ComponentId> {
    let mut v: Vec<_> = c
        .components
        .iter()
        .filter(|x| x.kind() == kind)
        .map(|x| (x.pos.y, x.pos.x, x.id))
        .collect();
    v.sort_by_key(|(y, x, _)| (*y, *x));
    v.into_iter().map(|(_, _, id)| id).collect()
}

fn one(c: &Circuit, kind: K) -> ComponentId {
    all(c, kind)[0]
}

/// Bouton `id` appuyé ou relâché.
fn press(c: &mut Circuit, id: ComponentId, down: bool) {
    c.component_mut(id).unwrap().params.set_cell(if down { 0 } else { 1 });
}

/// Avance par pas de 1 ms en recopiant les distributeurs manœuvrés.
fn run(sim: &mut Simulation, c: &mut Circuit, seconds: f64) {
    for _ in 0..(seconds * 1000.0).round() as usize {
        sim.advance(c, 0.001).unwrap();
        for (id, cell) in sim.valve_cells().collect::<Vec<_>>() {
            if let Some(v) = c.component_mut(id) {
                v.params.set_cell(cell);
            }
        }
    }
}

fn rod_mm(sim: &Simulation, c: &Circuit) -> f64 {
    let cyl = c
        .components
        .iter()
        .find(|x| matches!(x.kind(), K::PneuDoubleActingCylinder | K::DoubleActingCylinder))
        .unwrap()
        .id;
    sim.rod(cyl).unwrap().position_mm
}

#[test]
fn a_button_drives_the_solenoid_directly() {
    let mut c = examples::electropneumatique1();
    let s1 = one(&c, K::ManualSwitch);
    let y1 = one(&c, K::SolenoidCoil);
    let g0 = one(&c, K::PowerSupply);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.3);
    assert!(!sim.energized(y1) && rod_mm(&sim, &c) < 1.0);
    // Le + arrive à S1, le 0 V à Y1 ; le fil entre les deux est hors tension.
    assert_eq!(sim.potential(&c, &PortRef::new(g0, "+")), Some(Potential::Plus));
    assert_eq!(sim.potential(&c, &PortRef::new(s1, "2")), Some(Potential::Floating));
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 1.0);
    assert!(sim.energized(y1));
    assert_eq!(sim.potential(&c, &PortRef::new(s1, "2")), Some(Potential::Plus));
    assert!(rod_mm(&sim, &c) > 99.0);
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 1.0);
    assert!(!sim.energized(y1) && rod_mm(&sim, &c) < 1.0);
}

#[test]
fn a_relay_switches_the_solenoid() {
    let mut c = examples::electropneumatique2();
    let s1 = one(&c, K::ManualSwitch);
    let k1 = one(&c, K::RelayCoil);
    let contact = one(&c, K::RelayContact);
    let y1 = one(&c, K::SolenoidCoil);
    let mut sim = Simulation::new(&c);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.05);
    assert!(sim.energized(k1) && sim.contact_closed(contact) && sim.energized(y1));
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.05);
    assert!(!sim.energized(k1) && !sim.contact_closed(contact) && !sim.energized(y1));
}

#[test]
fn self_holding_keeps_the_relay_until_stop() {
    let mut c = examples::electropneumatique3();
    let buttons = all(&c, K::ManualSwitch);
    let (s0, s1) = (buttons[0], buttons[1]);
    let k1 = one(&c, K::RelayCoil);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.2);
    assert!(!sim.energized(k1));
    // Impulsion sur marche : K1 se maintient, la tige sort et y reste.
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 1.5);
    assert!(sim.energized(k1) && rod_mm(&sim, &c) > 99.0);
    // Arrêt : le maintien tombe et ne revient pas au relâché.
    press(&mut c, s0, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s0, false);
    run(&mut sim, &mut c, 1.5);
    assert!(!sim.energized(k1) && rod_mm(&sim, &c) < 1.0);
    // Marche et arrêt ensemble : l'arrêt l'emporte.
    press(&mut c, s0, true);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    assert!(!sim.energized(k1));
}

#[test]
fn a_limit_switch_ends_the_stroke() {
    let mut c = examples::electropneumatique4();
    let s1 = one(&c, K::ManualSwitch);
    let k1 = one(&c, K::RelayCoil);
    let b1 = one(&c, K::LimitSwitch);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.2);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s1, false);
    // Sortie, B1 s'ouvre en fin de course, K1 retombe, la tige rentre.
    let mut max = 0.0_f64;
    let mut opened = false;
    for _ in 0..30 {
        run(&mut sim, &mut c, 0.1);
        max = max.max(rod_mm(&sim, &c));
        opened |= !sim.contact_closed(b1);
    }
    assert!(max > 98.0, "course {max} mm");
    assert!(opened);
    assert!(!sim.energized(k1) && rod_mm(&sim, &c) < 1.0);
    // Tige rentrée, B1 refermé : rien ne repart sans nouvel appui.
    assert!(sim.contact_closed(b1));
}

#[test]
fn a_pressure_switch_lights_the_lamp_at_the_end_of_stroke() {
    let mut c = examples::electrohydraulique1();
    let buttons = all(&c, K::ManualSwitch);
    let (s1, s2) = (buttons[0], buttons[1]);
    let h1 = one(&c, K::Lamp);
    let valve = one(&c, K::Valve43);
    let cyl = one(&c, K::DoubleActingCylinder);
    // Course courte : la butée arrive vite.
    if let Some(Params::DoubleActingCylinder { stroke_mm, .. }) = c.component_mut(cyl).map(|x| &mut x.params) {
        *stroke_mm = 40.0;
    }
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.2);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(1));
    // S1 : Y1, sortie ; la pression reste basse tant que la tige avance.
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 2.0);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(0));
    assert!(sim.rod(cyl).unwrap().velocity_mm_s > 10.0 && !sim.energized(h1));
    // Butée : 100 bar au limiteur, le pressostat allume H1.
    run(&mut sim, &mut c, 1.0);
    assert!(
        sim.energized(h1),
        "{} bar",
        sim.pressure_bar(&c, &PortRef::new(cyl, "cap")).unwrap()
    );
    // Relâché : centre tandem, A et B obturés, la chambre reste en
    // pression (serrage tenu) et H1 reste allumé.
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.3);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(1));
    assert!(sim.energized(h1));
    // S2 : Y2, rentrée ; la chambre côté fond se vide, H1 s'éteint.
    press(&mut c, s2, true);
    run(&mut sim, &mut c, 0.5);
    assert_eq!(c.component(valve).unwrap().params.active_cell(), Some(2));
    assert!(sim.rod(cyl).unwrap().velocity_mm_s < -10.0);
    assert!(!sim.energized(h1));
}

#[test]
fn a_short_circuit_powers_nothing() {
    let mut c = examples::electropneumatique1();
    let g0 = one(&c, K::PowerSupply);
    let s1 = one(&c, K::ManualSwitch);
    let y1 = one(&c, K::SolenoidCoil);
    // S1 relié aussi directement au 0 V : appuyer court-circuite.
    c.connect(PortRef::new(s1, "2"), PortRef::new(g0, "0V"), vec![])
        .unwrap();
    let mut sim = Simulation::new(&c);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.05);
    assert!(sim.short_circuit() && !sim.energized(y1));
}

/// Bobines du côté gauche (sortie) et droit (rentrée) du 4/3.
fn main_coils(c: &Circuit) -> [ComponentId; 2] {
    let valve = one(c, K::Valve43);
    [CoilSide::Left, CoilSide::Right].map(|wanted| {
        let mut all = c.components.iter();
        all.find(|x| matches!(x.params, Params::SolenoidCoil { valve: Some(v), side } if v == valve && side == wanted))
            .unwrap()
            .id
    })
}

/// Boutons de gauche à droite.
fn buttons_by_x(c: &Circuit) -> Vec<ComponentId> {
    let mut v = all(c, K::ManualSwitch);
    v.sort_by_key(|id| c.component(*id).unwrap().pos.x);
    v
}

#[test]
fn limit_switches_keep_the_rod_going_back_and_forth() {
    let mut c = examples::electrohydraulique2();
    let buttons = all(&c, K::ManualSwitch);
    let (stop, start) = (buttons[0], buttons[1]);
    let coils = main_coils(&c);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.3);
    assert!(rod_mm(&sim, &c) < 1.0 && coils.iter().all(|y| !sim.energized(*y)));
    press(&mut c, start, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, start, false);
    // Compte les inversions, sans autre appui (came à 2 mm du bout).
    let (mut out, mut back, mut was_out) = (0, 0, false);
    for _ in 0..600 {
        run(&mut sim, &mut c, 0.05);
        assert!(!coils.iter().all(|y| sim.energized(*y)));
        let x = rod_mm(&sim, &c);
        if !was_out && x > 97.0 {
            (out, was_out) = (out + 1, true);
        } else if was_out && x < 3.0 {
            (back, was_out) = (back + 1, false);
        }
        if back == 2 {
            break;
        }
    }
    assert_eq!((out, back), (2, 2));
    // Arrêt en pleine course : la tige reste où elle est.
    run(&mut sim, &mut c, 1.0);
    press(&mut c, stop, true);
    run(&mut sim, &mut c, 0.3);
    press(&mut c, stop, false);
    let x = rod_mm(&sim, &c);
    run(&mut sim, &mut c, 1.0);
    assert!((5.0..95.0).contains(&x), "arrêt à {x} mm");
    assert!((rod_mm(&sim, &c) - x).abs() < 0.5);
    assert!(coils.iter().all(|y| !sim.energized(*y)));
}

#[test]
fn a_press_goes_back_at_the_set_pressure() {
    let mut c = examples::electrohydraulique3();
    let buttons = all(&c, K::ManualSwitch);
    let (stop, start) = (buttons[0], buttons[1]);
    let [y1, y2] = main_coils(&c);
    let part = one(&c, K::Load);
    let cap = PortRef::new(one(&c, K::DoubleActingCylinder), "cap");
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.3);
    press(&mut c, start, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, start, false);
    // Arrêt pendant l'avance, puis reprise.
    run(&mut sim, &mut c, 1.0);
    press(&mut c, stop, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, stop, false);
    run(&mut sim, &mut c, 0.3);
    assert!(!sim.energized(y1) && !sim.energized(y2));
    press(&mut c, start, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, start, false);
    let (mut x_max, mut p_max, mut force) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut returned = false;
    for _ in 0..12_000 {
        run(&mut sim, &mut c, 0.001);
        assert!(!(sim.energized(y1) && sim.energized(y2)));
        x_max = x_max.max(rod_mm(&sim, &c));
        p_max = p_max.max(sim.pressure_bar(&c, &cap).unwrap());
        force = force.max(sim.load_force_n(&c, part).unwrap());
        returned |= sim.energized(y2);
        if returned && !sim.energized(y2) {
            break;
        }
    }
    eprintln!("presse : {x_max:.1} mm, {p_max:.1} bar, {force:.0} N");
    // La pièce arrête l'outil bien avant la fin de course (100 mm).
    assert!((60.0..66.0).contains(&x_max), "{x_max} mm");
    assert!((80.0..90.0).contains(&p_max), "{p_max} bar");
    // 80 bar sur 78,5 cm² : 62,8 kN.
    assert!((60_000.0..72_000.0).contains(&force), "{force} N");
    run(&mut sim, &mut c, 0.5);
    assert!(returned && rod_mm(&sim, &c) < 2.0);
    assert!(!sim.energized(y1) && !sim.energized(y2));
}

#[test]
fn the_pump_idles_between_moves_and_relays_interlock() {
    let mut c = examples::electrohydraulique4();
    let buttons = buttons_by_x(&c);
    let (s1, s2) = (buttons[0], buttons[1]);
    let [y1, y2] = main_coils(&c);
    let out = PortRef::new(one(&c, K::FixedPump), "out");
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.5);
    let idle = sim.pressure_bar(&c, &out).unwrap();
    // Sortie jusqu'en butée : le limiteur tient 100 bar.
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 1.0);
    assert!(sim.energized(y1) && rod_mm(&sim, &c) > 5.0);
    // S2 en plus : K1 garde la main, Y2 reste hors tension.
    press(&mut c, s2, true);
    run(&mut sim, &mut c, 0.2);
    assert!(sim.energized(y1) && !sim.energized(y2));
    press(&mut c, s2, false);
    run(&mut sim, &mut c, 8.0);
    let full = sim.pressure_bar(&c, &out).unwrap();
    assert!(rod_mm(&sim, &c) > 98.0);
    // Relâché : la pompe revient à vide, la tige ne bouge pas.
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.5);
    let again = sim.pressure_bar(&c, &out).unwrap();
    eprintln!("pompe : {idle:.2} bar au repos, {full:.1} en butée, {again:.2} après");
    assert!(idle < 5.0 && again < 5.0, "{idle} et {again} bar");
    assert!((100.0..103.0).contains(&full), "{full} bar");
    assert!(rod_mm(&sim, &c) > 98.0);
    press(&mut c, s2, true);
    run(&mut sim, &mut c, 1.0);
    assert!(sim.energized(y2) && !sim.energized(y1) && rod_mm(&sim, &c) < 95.0);
}

/// S1 alimente KT1 (2 s) ; un contact NO et un contact NF de KT1.
struct TimerBench {
    c: Circuit,
    s1: ComponentId,
    timer: ComponentId,
    no: ComponentId,
    nc: ComponentId,
}

fn timer_bench(mode: TimerMode) -> TimerBench {
    let mut c = Circuit::new("temporisation");
    let at = |x| crate::circuit::GridPos::new(x, 0);
    let g0 = c.add(Params::PowerSupply, at(0));
    let s1 = c.add(K::ManualSwitch.default_params(), at(10));
    let timer = c.add(Params::TimerCoil { mode, delay_s: 2.0 }, at(20));
    let [no, nc] = [true, false].map(|normally_open| {
        c.add(
            Params::RelayContact {
                relay: Some(timer),
                normally_open,
            },
            at(30),
        )
    });
    for (a, b) in [
        (PortRef::new(g0, "+"), PortRef::new(s1, "1")),
        (PortRef::new(s1, "2"), PortRef::new(timer, "A1")),
        (PortRef::new(timer, "A2"), PortRef::new(g0, "0V")),
    ] {
        c.connect(a, b, vec![]).unwrap();
    }
    TimerBench { c, s1, timer, no, nc }
}

impl TimerBench {
    /// Avance par pas de `dt` ; rend l'instant où les contacts basculent.
    fn until_switch(&mut self, sim: &mut Simulation, dt: f64, max_s: f64) -> Option<f64> {
        let (start, before) = (sim.time(), sim.contact_closed(self.no));
        while sim.time() < start + max_s {
            let t = sim.time();
            sim.advance(&self.c, dt).unwrap();
            // NO et NF basculent toujours ensemble.
            assert_ne!(sim.contact_closed(self.no), sim.contact_closed(self.nc));
            if sim.contact_closed(self.no) != before {
                return Some(t - start);
            }
        }
        None
    }

    fn press(&mut self, down: bool) {
        press(&mut self.c, self.s1, down);
    }
}

#[test]
fn an_on_delay_relay_waits_before_switching() {
    // Même durée quel que soit le pas demandé.
    for dt in [0.001, 0.02, 0.5] {
        let mut b = timer_bench(TimerMode::OnDelay);
        let mut sim = Simulation::new(&b.c);
        assert_eq!(b.until_switch(&mut sim, dt, 3.0), None);
        assert_eq!(sim.timer_remaining_s(b.timer), None);
        b.press(true);
        let t = b.until_switch(&mut sim, dt, 5.0).expect("jamais basculé");
        assert!((t - 2.0).abs() < 1e-6, "{t} s par pas de {dt} s");
        assert!(sim.contact_closed(b.no) && sim.energized(b.timer));
        assert_eq!(sim.timer_remaining_s(b.timer), None);
        // À la coupure, retour aussitôt.
        b.press(false);
        let t = b.until_switch(&mut sim, dt, 5.0).expect("jamais revenu");
        assert!(t < 1e-6, "{t} s");
    }
}

#[test]
fn an_off_delay_relay_waits_before_releasing() {
    for dt in [0.001, 0.02, 0.5] {
        let mut b = timer_bench(TimerMode::OffDelay);
        let mut sim = Simulation::new(&b.c);
        assert_eq!(b.until_switch(&mut sim, dt, 3.0), None);
        b.press(true);
        let t = b.until_switch(&mut sim, dt, 5.0).expect("jamais basculé");
        assert!(t < 1e-6, "{t} s");
        assert_eq!(b.until_switch(&mut sim, dt, 3.0), None);
        b.press(false);
        let t = b.until_switch(&mut sim, dt, 5.0).expect("jamais revenu");
        assert!((t - 2.0).abs() < 1e-6, "{t} s par pas de {dt} s");
        assert!(!sim.contact_closed(b.no) && !sim.energized(b.timer));
    }
}

#[test]
fn an_interrupted_delay_starts_again_from_zero() {
    for mode in TimerMode::ALL {
        // Au repos, c'est la coupure qui lance la durée.
        let counting = mode == TimerMode::OnDelay;
        let mut b = timer_bench(mode);
        let mut sim = Simulation::new(&b.c);
        b.press(!counting);
        run(&mut sim, &mut b.c, 0.5);
        b.press(counting);
        assert_eq!(b.until_switch(&mut sim, 0.01, 1.5), None, "{mode:?}");
        let left = sim.timer_remaining_s(b.timer).unwrap();
        assert!((left - 0.5).abs() < 0.011, "{mode:?} : reste {left} s");
        b.press(!counting);
        assert_eq!(b.until_switch(&mut sim, 0.01, 0.1), None, "{mode:?}");
        assert_eq!(sim.timer_remaining_s(b.timer), None, "{mode:?}");
        b.press(counting);
        let t = b.until_switch(&mut sim, 0.01, 5.0).expect("jamais basculé");
        assert!((t - 2.0).abs() < 1e-6, "{mode:?} : {t} s");
    }
}

/// Un contact NF de KT1 dans sa propre branche : KT1 se coupe à l'échéance et
/// repart. Le calcul ne se bloque pas.
#[test]
fn a_timer_cutting_itself_starts_again() {
    let mut c = Circuit::new("clignotant");
    let at = |x| crate::circuit::GridPos::new(x, 0);
    let g0 = c.add(Params::PowerSupply, at(0));
    let timer = c.add(
        Params::TimerCoil {
            mode: TimerMode::OnDelay,
            delay_s: 0.5,
        },
        at(20),
    );
    let nc = c.add(
        Params::RelayContact {
            relay: Some(timer),
            normally_open: false,
        },
        at(10),
    );
    for (a, b) in [
        (PortRef::new(g0, "+"), PortRef::new(nc, "1")),
        (PortRef::new(nc, "2"), PortRef::new(timer, "A1")),
        (PortRef::new(timer, "A2"), PortRef::new(g0, "0V")),
    ] {
        c.connect(a, b, vec![]).unwrap();
    }
    let mut sim = Simulation::new(&c);
    let (mut restarts, mut last) = (0, 0.5);
    for _ in 0..1750 {
        run(&mut sim, &mut c, 0.001);
        assert!(sim.energized(timer));
        let left = sim.timer_remaining_s(timer).unwrap_or(0.0);
        restarts += usize::from(left > last);
        last = left;
    }
    assert_eq!(restarts, 3);
}

#[test]
fn a_clamp_holds_its_part_then_goes_back() {
    let mut c = examples::electrohydraulique5();
    let buttons = all(&c, K::ManualSwitch);
    let (stop, start) = (buttons[0], buttons[1]);
    let timer = one(&c, K::TimerCoil);
    let [y1, y2] = main_coils(&c);
    let part = one(&c, K::Load);
    let mut sim = Simulation::new(&c);
    let push = |sim: &mut Simulation, c: &mut Circuit, id| {
        press(c, id, true);
        run(sim, c, 0.1);
        press(c, id, false);
    };
    run(&mut sim, &mut c, 0.3);
    // Arrêt pendant le serrage : la temporisation repart de zéro.
    push(&mut sim, &mut c, start);
    while !sim.energized(timer) {
        run(&mut sim, &mut c, 0.001);
        assert!(sim.time() < 20.0, "serrage jamais atteint");
    }
    run(&mut sim, &mut c, 1.0);
    assert!(sim.energized(y1) && (59.0..66.0).contains(&rod_mm(&sim, &c)));
    push(&mut sim, &mut c, stop);
    assert_eq!(sim.timer_remaining_s(timer), None);
    run(&mut sim, &mut c, 4.0);
    // Le mors reste en place, sans reculer de lui-même.
    assert!(!sim.energized(y1) && !sim.energized(y2) && !sim.energized(timer));
    assert!((59.0..66.0).contains(&rod_mm(&sim, &c)));
    press(&mut c, start, true);
    run(&mut sim, &mut c, 0.001);
    let left = sim.timer_remaining_s(timer).unwrap();
    assert!((left - 3.0).abs() < 0.002, "reste {left} s à la reprise");

    // Cycle complet, depuis le départ.
    let mut c = examples::electrohydraulique5();
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.3);
    push(&mut sim, &mut c, start);
    let (mut clamped, mut released, mut force) = (None, None, f64::MAX);
    while released.is_none() || sim.energized(y2) {
        run(&mut sim, &mut c, 0.001);
        assert!(sim.time() < 30.0, "cycle bloqué");
        assert!(!(sim.energized(y1) && sim.energized(y2)));
        if clamped.is_none() && sim.energized(timer) {
            clamped = Some(sim.time());
        }
        if clamped.is_some() && released.is_none() {
            if sim.energized(y2) {
                released = Some(sim.time());
            } else {
                assert!(sim.energized(y1));
                force = force.min(sim.load_force_n(&c, part).unwrap());
            }
        }
    }
    let held = released.unwrap() - clamped.unwrap();
    eprintln!("serrage tenu {held:.3} s, au moins {force:.0} N");
    assert!((held - 3.0).abs() < 0.003, "{held} s");
    // 80 bar sur 78,5 cm² : 62,8 kN.
    assert!(force > 60_000.0, "{force} N");
    run(&mut sim, &mut c, 1.0);
    assert!(rod_mm(&sim, &c) < 2.0 && !sim.energized(y1) && !sim.energized(y2));
    assert!(!sim.energized(timer));
}

/// Bobine KT1 passée de K1 à K2 au même instant : elle reste sous tension, la
/// durée continue et des contacts déjà basculés ne bougent pas.
#[test]
fn a_transfer_between_relays_does_not_reset_the_delay() {
    for mode in TimerMode::ALL {
        let mut c = Circuit::new("transfert");
        let at = |x| crate::circuit::GridPos::new(x, 0);
        let g0 = c.add(Params::PowerSupply, at(0));
        let s1 = c.add(K::ManualSwitch.default_params(), at(10));
        let [k1, k2] = [20, 30].map(|x| c.add(Params::RelayCoil, at(x)));
        let timer = c.add(Params::TimerCoil { mode, delay_s: 2.0 }, at(40));
        let mut contact = |relay, normally_open| {
            let relay = Some(relay);
            c.add(Params::RelayContact { relay, normally_open }, at(50))
        };
        let (k1_no, k1_nc, k2_no) = (contact(k1, true), contact(k1, false), contact(k2, true));
        let out = contact(timer, mode == TimerMode::OffDelay);
        let plus = PortRef::new(g0, "+");
        let zero = PortRef::new(g0, "0V");
        let port = |id, p: &str| PortRef::new(id, p);
        for (a, b) in [
            (plus.clone(), port(s1, "1")),
            (port(s1, "2"), port(k1, "A1")),
            (plus.clone(), port(k1_nc, "1")),
            (port(k1_nc, "2"), port(k2, "A1")),
            (plus.clone(), port(k1_no, "1")),
            (plus, port(k2_no, "1")),
            (port(k1_no, "2"), port(timer, "A1")),
            (port(k2_no, "2"), port(timer, "A1")),
            (port(k1, "A2"), zero.clone()),
            (port(k2, "A2"), zero.clone()),
            (port(timer, "A2"), zero),
        ] {
            c.connect(a, b, vec![]).unwrap();
        }
        press(&mut c, s1, true);
        let mut sim = Simulation::new(&c);
        run(&mut sim, &mut c, 1.5);
        press(&mut c, s1, false);
        run(&mut sim, &mut c, 0.1);
        assert!(sim.energized(k2) && !sim.energized(k1) && sim.energized(timer));
        let left = sim.timer_remaining_s(timer);
        match mode {
            TimerMode::OnDelay => assert!((left.unwrap() - 0.4).abs() < 1e-6, "reste {left:?}"),
            TimerMode::OffDelay => assert_eq!(left, None),
        }
        run(&mut sim, &mut c, 0.5);
        let before = sim.contact_closed(out);
        for down in [true, false] {
            press(&mut c, s1, down);
            for _ in 0..50 {
                run(&mut sim, &mut c, 0.001);
                assert_eq!(sim.contact_closed(out), before, "{mode:?}");
                assert_eq!(sim.timer_remaining_s(timer), None, "{mode:?}");
            }
        }
    }
}

/// Allonger la durée en marche ne fait pas retomber un relais déjà basculé.
#[test]
fn a_longer_delay_does_not_release_a_switched_relay() {
    let mut b = timer_bench(TimerMode::OnDelay);
    let mut sim = Simulation::new(&b.c);
    b.press(true);
    run(&mut sim, &mut b.c, 2.5);
    assert!(sim.contact_closed(b.no));
    if let Params::TimerCoil { delay_s, .. } = &mut b.c.component_mut(b.timer).unwrap().params {
        *delay_s = 10.0;
    }
    assert_eq!(b.until_switch(&mut sim, 0.01, 1.0), None);
    assert_eq!(sim.timer_remaining_s(b.timer), None);
}

/// Au repos, durée en cours : S1 ferme K1, dont un contact alimenterait KT1 si
/// K2, appelé par K1, n'ouvrait pas la branche au même instant. KT1 n'est pas
/// remis sous tension, la durée continue.
#[test]
fn a_fleeting_supply_does_not_restart_an_off_delay() {
    let mut c = Circuit::new("alimentation fugitive");
    let at = |x| crate::circuit::GridPos::new(x, 0);
    let g0 = c.add(Params::PowerSupply, at(0));
    let [s1, s2] = [10, 15].map(|x| c.add(K::ManualSwitch.default_params(), at(x)));
    let [k1, k2] = [20, 30].map(|x| c.add(Params::RelayCoil, at(x)));
    let mode = TimerMode::OffDelay;
    let timer = c.add(Params::TimerCoil { mode, delay_s: 2.0 }, at(40));
    let mut contact = |relay, normally_open| {
        let relay = Some(relay);
        c.add(Params::RelayContact { relay, normally_open }, at(50))
    };
    let (to_k2, to_timer, k2_nc) = (contact(k1, true), contact(k1, true), contact(k2, false));
    let out = contact(timer, true);
    let port = |id, p: &str| PortRef::new(id, p);
    for (a, b) in [
        (port(g0, "+"), port(s1, "1")),
        (port(s1, "2"), port(k1, "A1")),
        (port(g0, "+"), port(s2, "1")),
        (port(s2, "2"), port(timer, "A1")),
        (port(g0, "+"), port(to_k2, "1")),
        (port(to_k2, "2"), port(k2, "A1")),
        (port(g0, "+"), port(to_timer, "1")),
        (port(to_timer, "2"), port(k2_nc, "1")),
        (port(k2_nc, "2"), port(timer, "A1")),
        (port(k1, "A2"), port(g0, "0V")),
        (port(k2, "A2"), port(g0, "0V")),
        (port(timer, "A2"), port(g0, "0V")),
    ] {
        c.connect(a, b, vec![]).unwrap();
    }
    let mut sim = Simulation::new(&c);
    press(&mut c, s2, true);
    run(&mut sim, &mut c, 0.5);
    press(&mut c, s2, false);
    run(&mut sim, &mut c, 1.5);
    press(&mut c, s1, true);
    run(&mut sim, &mut c, 0.1);
    assert!(sim.energized(k1) && sim.energized(k2) && !sim.energized(timer));
    let left = sim.timer_remaining_s(timer).unwrap();
    assert!((left - 0.4).abs() < 1e-6, "reste {left} s");
    assert!(sim.contact_closed(out));
    run(&mut sim, &mut c, 0.5);
    assert!(!sim.contact_closed(out));
    // Durée écoulée : la même manœuvre ne rebascule rien.
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s1, true);
    for _ in 0..50 {
        run(&mut sim, &mut c, 0.001);
        assert!(!sim.contact_closed(out));
        assert_eq!(sim.timer_remaining_s(timer), None);
    }
}

/// Sens changé en marche : les contacts suivent la bobine, et un relais déjà
/// basculé, bobine alimentée, ne retombe pas.
#[test]
fn the_mode_can_change_while_running() {
    let set = |b: &mut TimerBench, wanted| {
        if let Params::TimerCoil { mode, .. } = &mut b.c.component_mut(b.timer).unwrap().params {
            *mode = wanted;
        }
    };
    // Bobine alimentée, contacts basculés : rien ne bouge, dans les deux sens.
    let mut b = timer_bench(TimerMode::OffDelay);
    let mut sim = Simulation::new(&b.c);
    b.press(true);
    run(&mut sim, &mut b.c, 0.5);
    for mode in [TimerMode::OnDelay, TimerMode::OffDelay] {
        set(&mut b, mode);
        assert_eq!(b.until_switch(&mut sim, 0.01, 1.0), None, "{mode:?}");
        assert_eq!(sim.timer_remaining_s(b.timer), None);
    }
    // Retour au repos en cours, puis « au travail » : retour aussitôt.
    b.press(false);
    run(&mut sim, &mut b.c, 0.5);
    assert!(sim.contact_closed(b.no));
    set(&mut b, TimerMode::OnDelay);
    assert!(b.until_switch(&mut sim, 0.01, 1.0).unwrap() < 1e-6);
    assert_eq!(sim.timer_remaining_s(b.timer), None);
    // Attente au travail, puis « au repos » : bascule aussitôt.
    b.press(true);
    run(&mut sim, &mut b.c, 0.5);
    assert!(!sim.contact_closed(b.no));
    set(&mut b, TimerMode::OffDelay);
    assert!(b.until_switch(&mut sim, 0.01, 1.0).unwrap() < 1e-6);
    assert_eq!(sim.timer_remaining_s(b.timer), None);
}
