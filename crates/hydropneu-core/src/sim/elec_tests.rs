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

/// Montage à relais réduit à ses bornes : `(a, borne, b, borne)`.
struct Net {
    c: Circuit,
    g0: ComponentId,
}

impl Net {
    fn new() -> Self {
        let mut c = Circuit::new("relais");
        let g0 = c.add(Params::PowerSupply, crate::circuit::GridPos::new(0, 0));
        Net { c, g0 }
    }

    fn add(&mut self, params: Params) -> ComponentId {
        let x = 10 * self.c.components.len() as i32;
        self.c.add(params, crate::circuit::GridPos::new(x, 0))
    }

    /// Bobine dont A2 est au 0 V.
    fn coil(&mut self, params: Params) -> ComponentId {
        let id = self.add(params);
        self.wire(id, "A2", self.g0, "0V");
        id
    }

    fn wire(&mut self, a: ComponentId, pa: &str, b: ComponentId, pb: &str) {
        self.c
            .connect(PortRef::new(a, pa), PortRef::new(b, pb), vec![])
            .unwrap();
    }

    /// Bouton NO entre le + et les bobines `to`.
    fn button(&mut self, to: &[ComponentId]) -> ComponentId {
        let s = self.add(K::ManualSwitch.default_params());
        self.wire(self.g0, "+", s, "1");
        for id in to {
            self.wire(s, "2", *id, "A1");
        }
        s
    }

    /// Contact de `relay` entre le + et la bobine `to`.
    fn feed(&mut self, relay: ComponentId, normally_open: bool, to: ComponentId) -> ComponentId {
        let relay = Some(relay);
        let k = self.add(Params::RelayContact { relay, normally_open });
        self.wire(self.g0, "+", k, "1");
        self.wire(k, "2", to, "A1");
        k
    }

    fn timer(&mut self, mode: TimerMode, delay_s: f64) -> ComponentId {
        self.coil(Params::TimerCoil { mode, delay_s })
    }
}

/// KT1 bascule et, par son propre contact, passe de K1 à K2 : il reste basculé.
#[test]
fn a_timer_can_move_its_own_supply() {
    let mut n = Net::new();
    let (k1, k2) = (n.coil(Params::RelayCoil), n.coil(Params::RelayCoil));
    let timer = n.timer(TimerMode::OnDelay, 1.0);
    n.feed(k2, false, k1);
    let out = n.feed(timer, true, k2);
    n.feed(k1, true, timer);
    n.feed(k2, true, timer);
    let mut c = n.c;
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.9);
    assert!(!sim.contact_closed(out));
    run(&mut sim, &mut c, 0.2);
    for _ in 0..50 {
        run(&mut sim, &mut c, 0.01);
        assert!(sim.contact_closed(out) && sim.energized(k2) && !sim.energized(k1));
        assert_eq!(sim.timer_remaining_s(timer), None);
    }
}

/// KT1 basculé se coupe lui-même au relâché de S1 : il retombe et recompte.
#[test]
fn a_timer_feeding_itself_through_its_break_contact_counts_again() {
    let mut n = Net::new();
    let timer = n.timer(TimerMode::OnDelay, 1.0);
    let s1 = n.button(&[timer]);
    let nc = n.feed(timer, false, timer);
    let mut c = n.c;
    press(&mut c, s1, true);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 1.5);
    assert!(!sim.contact_closed(nc));
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.25);
    assert!(sim.contact_closed(nc) && sim.energized(timer));
    let left = sim.timer_remaining_s(timer).unwrap();
    assert!((left - 0.75).abs() < 1e-6, "reste {left} s");
}

/// K1 se coupe par son propre NF et bat sans fin. Une bobine KT alimentée par
/// un de ses contacts n'est ni alimentée ni coupée assez longtemps : au
/// travail elle ne bascule pas, au repos elle ne retombe pas.
#[test]
fn a_chattering_relay_never_completes_a_delay() {
    for mode in TimerMode::ALL {
        for normally_open in [true, false] {
            let mut n = Net::new();
            let k1 = n.coil(Params::RelayCoil);
            let timer = n.timer(mode, 0.5);
            let s1 = n.add(K::ManualSwitch.default_params());
            let relay = Some(k1);
            let nc = n.add(Params::RelayContact {
                relay,
                normally_open: false,
            });
            n.wire(n.g0, "+", s1, "1");
            n.wire(s1, "2", nc, "1");
            n.wire(nc, "2", k1, "A1");
            let direct = n.button(&[timer]);
            let via = n.feed(k1, normally_open, timer);
            let lamp = n.coil(Params::Lamp);
            let out = n.feed(timer, true, lamp);
            let off = mode == TimerMode::OffDelay;
            let mut c = n.c;
            let mut sim = Simulation::new(&c);
            // Au repos, KT1 est d'abord basculé.
            press(&mut c, direct, off);
            press(&mut c, s1, true);
            run(&mut sim, &mut c, 0.1);
            press(&mut c, direct, false);
            run(&mut sim, &mut c, 2.0);
            assert_eq!(sim.contact_closed(out), off, "{mode:?}, NO {normally_open}, {via:?}");
        }
    }
}

/// Relais `coil` qui se maintient par son NO, `also` en série.
fn hold_through(n: &mut Net, coil: ComponentId, also: ComponentId) {
    let relay = Some(also);
    let k = n.add(Params::RelayContact {
        relay,
        normally_open: true,
    });
    let own = n.add(Params::RelayContact {
        relay: Some(coil),
        normally_open: true,
    });
    n.wire(n.g0, "+", k, "1");
    n.wire(k, "2", own, "1");
    n.wire(own, "2", coil, "A1");
}

/// KT1 (au repos) appelle K6, qui se maintient et coupe KT1 : la durée compte.
#[test]
fn a_timer_cut_by_its_own_latched_relay_counts_its_delay() {
    let mut n = Net::new();
    let k6 = n.coil(Params::RelayCoil);
    let timer = n.timer(TimerMode::OffDelay, 1.0);
    let s1 = n.add(K::ManualSwitch.default_params());
    let nc = n.add(Params::RelayContact {
        relay: Some(k6),
        normally_open: false,
    });
    n.wire(n.g0, "+", s1, "1");
    n.wire(s1, "2", nc, "1");
    n.wire(nc, "2", timer, "A1");
    let out = n.feed(timer, true, k6);
    n.feed(k6, true, k6);
    let mut c = n.c;
    press(&mut c, s1, true);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.25);
    assert!(sim.energized(k6) && !sim.energized(timer) && sim.contact_closed(out));
    let left = sim.timer_remaining_s(timer).unwrap();
    assert!((left - 0.75).abs() < 1e-6, "reste {left} s");
    run(&mut sim, &mut c, 1.0);
    assert!(!sim.contact_closed(out));
}

/// Transfert de KT1 entre K1 et K2 : un auto-maintien à travers son contact
/// tient, il n'a rien vu passer.
#[test]
fn a_latch_through_a_timer_survives_a_transfer() {
    let mut n = Net::new();
    let [k1, k2, k3] = [(); 3].map(|()| n.coil(Params::RelayCoil));
    let timer = n.timer(TimerMode::OnDelay, 1.0);
    let s1 = n.button(&[k1]);
    let s3 = n.button(&[k3]);
    n.feed(k1, false, k2);
    n.feed(k1, true, timer);
    n.feed(k2, true, timer);
    hold_through(&mut n, k3, timer);
    let mut c = n.c;
    press(&mut c, s1, true);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 1.5);
    press(&mut c, s3, true);
    run(&mut sim, &mut c, 0.1);
    press(&mut c, s3, false);
    run(&mut sim, &mut c, 0.1);
    assert!(sim.energized(k3));
    for down in [false, true] {
        press(&mut c, s1, down);
        run(&mut sim, &mut c, 0.1);
        assert!(sim.energized(k3), "K3 est retombé");
    }
}

/// KT1 se coupe lui-même ; KT2, qu'il passe à K1, reste basculé.
#[test]
fn a_self_driven_timer_does_not_reset_another() {
    let mut n = Net::new();
    let k1 = n.coil(Params::RelayCoil);
    let first = n.timer(TimerMode::OnDelay, 1.0);
    let second = n.timer(TimerMode::OnDelay, 1.0);
    let s1 = n.button(&[first]);
    n.feed(first, false, first);
    n.feed(first, false, k1);
    n.feed(first, true, second);
    n.feed(k1, true, second);
    let lamp = n.coil(Params::Lamp);
    let out = n.feed(second, true, lamp);
    let mut c = n.c;
    press(&mut c, s1, true);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 2.5);
    assert!(sim.contact_closed(out));
    press(&mut c, s1, false);
    for _ in 0..500 {
        run(&mut sim, &mut c, 0.001);
        assert!(sim.contact_closed(out));
        assert_eq!(sim.timer_remaining_s(second), None);
    }
}

/// Un relais qui bat ailleurs ne retarde pas l'échéance de KT1 : ses contacts
/// et le voyant suivent dans le même calcul.
#[test]
fn a_chattering_relay_does_not_delay_another_timer() {
    let mut n = Net::new();
    let k1 = n.coil(Params::RelayCoil);
    n.feed(k1, false, k1);
    let timer = n.timer(TimerMode::OnDelay, 1.0);
    let s1 = n.button(&[timer]);
    let lamp = n.coil(Params::Lamp);
    let out = n.feed(timer, true, lamp);
    let mut c = n.c;
    press(&mut c, s1, true);
    let mut sim = Simulation::new(&c);
    // L'échéance tombe à la fin du premier appel, le calcul suivant la traite.
    sim.advance(&c, 1.0).unwrap();
    assert!(!sim.contact_closed(out));
    sim.advance(&c, 0.001).unwrap();
    assert!(sim.contact_closed(out) && sim.energized(lamp));
}

/// Un relais bat ailleurs : KT1, qui se coupe lui-même, repart au même instant
/// sans impulsion visible, et sa période reste exacte.
#[test]
fn a_chattering_relay_does_not_disturb_a_self_driven_timer() {
    let mut n = Net::new();
    let k1 = n.coil(Params::RelayCoil);
    n.feed(k1, false, k1);
    let timer = n.timer(TimerMode::OnDelay, 0.5);
    n.feed(timer, false, timer);
    let lamp = n.coil(Params::Lamp);
    let out = n.feed(timer, true, lamp);
    let c = n.c;
    let mut sim = Simulation::new(&c);
    for _ in 0..180 {
        sim.advance(&c, 0.01).unwrap();
        assert!(!sim.contact_closed(out) && sim.energized(timer), "t = {}", sim.time());
    }
    // 1,8 s : trois périodes, puis 0,3 s.
    let left = sim.timer_remaining_s(timer).unwrap();
    assert!((left - 0.2).abs() < 1e-6, "reste {left} s");
}

/// KT1 passe de K1 au dernier relais d'une longue cascade, au même instant,
/// avec ou sans relais qui bat ailleurs : il n'est pas coupé.
#[test]
fn a_long_relay_chain_is_not_taken_for_a_chatter() {
    for chatter in [false, true] {
        let mut n = Net::new();
        if chatter {
            let k = n.coil(Params::RelayCoil);
            n.feed(k, false, k);
        }
        let k1 = n.coil(Params::RelayCoil);
        let s1 = n.button(&[k1]);
        let (mut last, mut normally_open) = (k1, false);
        for _ in 0..70 {
            let k = n.coil(Params::RelayCoil);
            n.feed(last, normally_open, k);
            (last, normally_open) = (k, true);
        }
        let timer = n.timer(TimerMode::OnDelay, 0.2);
        n.feed(k1, true, timer);
        n.feed(last, true, timer);
        let lamp = n.coil(Params::Lamp);
        let out = n.feed(timer, true, lamp);
        let mut c = n.c;
        press(&mut c, s1, true);
        let mut sim = Simulation::new(&c);
        run(&mut sim, &mut c, 0.3);
        assert!(sim.contact_closed(out));
        press(&mut c, s1, false);
        for _ in 0..20 {
            run(&mut sim, &mut c, 0.001);
            assert!(sim.contact_closed(out), "bat ailleurs : {chatter}");
        }
        assert!(sim.energized(last));
    }
}

impl Net {
    /// Contacts `(relais, NO)` en série entre le + et la bobine `to`.
    fn series(&mut self, contacts: &[(ComponentId, bool)], to: ComponentId) {
        self.series_to(contacts, to, "A1");
    }

    /// De même, jusqu'à une borne quelconque.
    fn series_to(&mut self, contacts: &[(ComponentId, bool)], to: ComponentId, end: &str) {
        let (mut from, mut port) = (self.g0, "+");
        for &(relay, normally_open) in contacts {
            let relay = Some(relay);
            let k = self.add(Params::RelayContact { relay, normally_open });
            self.wire(from, port, k, "1");
            (from, port) = (k, "2");
        }
        self.wire(from, port, to, end);
    }
}

/// KT1 (au travail) coupé appelle K5, qui se maintient et le réalimente : la
/// coupure est réelle, la durée est recomptée en entier.
#[test]
fn a_timer_supplied_again_by_its_own_latched_relay_counts_again() {
    let mut n = Net::new();
    let [k1, k2, k5] = [(); 3].map(|()| n.coil(Params::RelayCoil));
    let timer = n.timer(TimerMode::OnDelay, 1.0);
    let s1 = n.button(&[k1]);
    let s2 = n.button(&[k2]);
    n.series(&[(k1, true)], timer);
    n.series(&[(k5, true)], timer);
    n.series(&[(k2, true), (timer, false)], k5);
    n.series(&[(k5, true)], k5);
    let lamp = n.coil(Params::Lamp);
    let out = n.feed(timer, true, lamp);
    let mut c = n.c;
    press(&mut c, s1, true);
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 1.5);
    press(&mut c, s2, true);
    run(&mut sim, &mut c, 0.1);
    assert!(sim.contact_closed(out) && !sim.energized(k5));
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.25);
    assert!(sim.energized(k5) && sim.energized(timer) && !sim.contact_closed(out));
    let left = sim.timer_remaining_s(timer).unwrap();
    assert!((left - 0.75).abs() < 1e-6, "reste {left} s");
}

/// Course connue, choix du modèle : K1 et KT1 changent ensemble, K1 agit le
/// premier. K2, commandé par K1 et le contact que KT1 va ouvrir, se maintient.
#[test]
fn an_ordinary_relay_wins_the_race_against_a_timer() {
    for mode in TimerMode::ALL {
        // Au repos à l'appui, au travail (déjà basculé) au relâché.
        let down = mode == TimerMode::OffDelay;
        let mut n = Net::new();
        let [k1, k2] = [(); 2].map(|()| n.coil(Params::RelayCoil));
        let timer = n.timer(mode, 0.5);
        let s1 = n.button(&[k1, timer]);
        n.series(&[(k1, down), (timer, !down)], k2);
        n.series(&[(k2, true)], k2);
        let mut c = n.c;
        press(&mut c, s1, !down);
        let mut sim = Simulation::new(&c);
        run(&mut sim, &mut c, 0.4);
        if !down {
            // K2 serait appelé dès l'échéance si K1 n'était pas alimenté.
            run(&mut sim, &mut c, 0.4);
        }
        // Au repos, S1 relâché : KT1 n'a jamais basculé.
        assert!(!sim.energized(k2), "{mode:?}");
        press(&mut c, s1, down);
        run(&mut sim, &mut c, 0.01);
        assert!(sim.energized(k2), "{mode:?}");
    }
}

/// K1 alimenté en direct ferme un contact entre + et 0 V : il bat, et un état
/// sur deux est en court-circuit. Le court-circuit s'annonce et coupe tout, y
/// compris une temporisation en cours.
#[test]
fn a_chatter_through_a_short_circuit_powers_nothing() {
    let mut n = Net::new();
    let (k1, lamp) = (n.coil(Params::RelayCoil), n.coil(Params::Lamp));
    let on = n.timer(TimerMode::OnDelay, 0.5);
    let off = n.timer(TimerMode::OffDelay, 0.5);
    let s1 = n.button(&[k1]);
    let (g0, plus) = (n.g0, "+");
    for id in [lamp, on, off] {
        n.wire(g0, plus, id, "A1");
    }
    n.series_to(&[(k1, true)], g0, "0V");
    let mut c = n.c;
    let mut sim = Simulation::new(&c);
    run(&mut sim, &mut c, 0.3);
    assert!(!sim.short_circuit() && sim.energized(lamp));
    press(&mut c, s1, true);
    for _ in 0..700 {
        run(&mut sim, &mut c, 0.001);
        assert!(sim.short_circuit());
        assert!([k1, lamp, on, off].iter().all(|id| !sim.energized(*id)));
        assert!(!sim.elec.relays.contains(&on));
        // Au repos : la durée court depuis le court-circuit.
        assert_eq!(
            sim.elec.relays.contains(&off),
            sim.time() < 0.8005,
            "t = {}",
            sim.time()
        );
    }
    press(&mut c, s1, false);
    run(&mut sim, &mut c, 0.1);
    assert!(!sim.short_circuit() && sim.energized(lamp));
    let left = sim.timer_remaining_s(on).unwrap();
    assert!((left - 0.4).abs() < 1e-6, "reste {left} s");
}

/// Tirage reproductible (xorshift, graine fixe).
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 33) as usize % n
    }
}

/// Montage au hasard : deux relais commandés par des boutons, puis des relais
/// ordinaires ou temporisés, alimentés par une ou deux branches de contacts.
/// `ordered` : un relais ne dépend que des précédents ou de son propre
/// auto-maintien, aucun ne peut battre. `shorts` : une branche de contacts
/// relie en plus le + au 0 V.
fn random_net(dice: &mut Dice, ordered: bool, shorts: bool) -> (Circuit, [ComponentId; 2]) {
    let mut n = Net::new();
    let inputs = [(); 2].map(|()| n.coil(Params::RelayCoil));
    let buttons = inputs.map(|k| n.button(&[k]));
    let mut coils = inputs.to_vec();
    for _ in 0..3 + dice.below(5) {
        // Durées sans rapport simple entre elles ni avec les appuis.
        let delay_s = 0.103_7 + dice.below(400) as f64 * 0.001_013;
        coils.push(match dice.below(4) {
            0 => n.timer(TimerMode::OnDelay, delay_s),
            1 => n.timer(TimerMode::OffDelay, delay_s),
            _ => n.coil(Params::RelayCoil),
        });
    }
    for i in 2..coils.len() {
        let known = if ordered { i } else { coils.len() };
        for _ in 0..1 + dice.below(2) {
            let branch: Vec<_> = (0..1 + dice.below(2))
                .map(|_| (coils[dice.below(known)], dice.below(2) == 0))
                .collect();
            n.series(&branch, coils[i]);
        }
        let ordinary = n.c.component(coils[i]).unwrap().params == Params::RelayCoil;
        if ordered && ordinary && dice.below(3) == 0 {
            n.series(&[(coils[i], true), (coils[dice.below(i)], true)], coils[i]);
        }
    }
    if shorts {
        let branch: Vec<_> = (0..1 + dice.below(2))
            .map(|_| (coils[dice.below(coils.len())], dice.below(2) == 0))
            .collect();
        let g0 = n.g0;
        n.series_to(&branch, g0, "0V");
    }
    // Rien d'hydraulique : de grands pas suffisent.
    n.c.settings.max_step_ms = 25.0;
    (n.c, buttons)
}

/// L'état rendu correspond à lui-même : contacts d'après les relais, bobines
/// d'après les potentiels, relais d'après leurs bobines si aucun ne bat.
fn check_state(sim: &Simulation, c: &Circuit, strict: bool, what: &str) {
    let on = |id, p: &str| sim.potential(c, &PortRef::new(id, p));
    for x in &c.components {
        match x.params {
            Params::RelayContact { relay, normally_open } => {
                let closed = sim.elec.relays.contains(&relay.unwrap()) == normally_open;
                assert_eq!(sim.contact_closed(x.id), closed, "{what} : contact {:?}", x.id);
                if closed {
                    assert_eq!(on(x.id, "1"), on(x.id, "2"), "{what} : contact {:?}", x.id);
                }
            }
            Params::RelayCoil | Params::TimerCoil { .. } => {
                let supplied = on(x.id, "A1") == Some(Potential::Plus) && !sim.short_circuit();
                assert_eq!(sim.energized(x.id), supplied, "{what} : bobine {:?}", x.id);
                let out = sim.elec.relays.contains(&x.id);
                let waiting = sim.timer_remaining_s(x.id).is_some();
                if strict {
                    assert_eq!(out != supplied, waiting, "{what} : relais {:?}", x.id);
                }
            }
            _ => {}
        }
    }
}

/// Relais ordinaires déroulés depuis l'état rendu, temporisations tenues : un
/// court-circuit rencontré doit avoir été annoncé.
fn check_short(sim: &Simulation, what: &str) {
    let parts: Vec<(ComponentId, &Params)> = sim.elements.iter().map(|e| (e.id, &e.params)).collect();
    let mut relays = sim.elec.relays.clone();
    let mut short = false;
    for _ in 0..40 {
        let net = elec::Network::new(&sim.wiring, &parts, &relays, &sim.elec.sensed);
        short |= net.short;
        for (id, p) in &parts {
            if **p == Params::RelayCoil {
                relays.remove(id);
                relays.extend(net.energized.get(id));
            }
        }
    }
    assert_eq!(sim.short_circuit(), short, "{what} : court-circuit");
}

/// Petits montages tirés au sort : le calcul se termine, l'état rendu est
/// cohérent, le refaire au même instant ne change rien, et rien ne dépend du
/// pas de temps demandé.
#[test]
fn random_relay_circuits_are_consistent_at_any_time_step() {
    let mut dice = Dice(0x2026_1231);
    let (mut expiries, mut chatters, mut shorted) = (0, 0, 0);
    for trial in 0..180 {
        let ordered = trial % 2 == 0;
        let shorts = trial % 3 == 2;
        let (c, buttons) = random_net(&mut dice, ordered, shorts);
        let presses: Vec<[bool; 2]> = (0..5).map(|_| [(); 2].map(|()| dice.below(2) == 0)).collect();
        let mut reference: Option<Vec<_>> = None;
        for steps in [1, 8, 40] {
            let mut c = c.clone();
            let mut sim = Simulation::new(&c);
            let mut seen = Vec::new();
            for (i, press_now) in presses.iter().enumerate() {
                for (id, down) in buttons.iter().zip(press_now) {
                    press(&mut c, *id, *down);
                }
                let what = format!("montage {trial}, {steps} pas, appui {i}");
                for _ in 0..steps {
                    sim.advance(&c, 0.5 / f64::from(steps)).unwrap();
                    // Un relais peut battre par le court-circuit qu'il ferme.
                    check_state(&sim, &c, ordered && !shorts, &what);
                    assert!(shorts || !sim.short_circuit());
                }
                check_short(&sim, &what);
                let sorted = |set: &std::collections::HashSet<ComponentId>| {
                    let mut v: Vec<_> = set.iter().map(|id| id.0).collect();
                    v.sort_unstable();
                    v
                };
                let now = |sim: &Simulation| {
                    let left: Vec<Option<i64>> = c
                        .components
                        .iter()
                        .map(|x| sim.timer_remaining_s(x.id).map(|s| (s * 1.0e6).round() as i64))
                        .collect();
                    (
                        sorted(&sim.elec.relays),
                        sorted(&sim.elec.energized),
                        left,
                        sim.short_circuit(),
                    )
                };
                let state = now(&sim);
                sim.update_elec();
                assert_eq!(now(&sim), state, "{what} : état instable");
                expiries += state.2.iter().flatten().count();
                chatters += c
                    .components
                    .iter()
                    .filter(|x| x.params == Params::RelayCoil)
                    .filter(|x| sim.elec.relays.contains(&x.id) != sim.energized(x.id))
                    .count();
                shorted += usize::from(state.3);
                seen.push(state);
            }
            match &reference {
                None => reference = Some(seen),
                Some(r) => assert_eq!(&seen, r, "montage {trial}, {steps} pas"),
            }
        }
    }
    // Le tirage passe bien par des durées en cours et des relais qui battent.
    eprintln!("durées en cours : {expiries}, relais battants : {chatters}, courts-circuits : {shorted}");
    assert!(
        expiries > 50 && chatters > 10 && shorted > 20,
        "{expiries}, {chatters}, {shorted}"
    );
}
