//! Circuits d'exemple : les montages du TP1.

use crate::catalog::ComponentKind as K;
use crate::circuit::{Circuit, ComponentId, GridPos, PortRef};

fn p(c: ComponentId, port: &str) -> PortRef {
    PortRef::new(c, port)
}

fn g(x: i32, y: i32) -> GridPos {
    GridPos::new(x, y)
}

/// Montage 1 : alimentation d'un vérin double effet (TP1, p. 3 à 9).
///
/// Disposition reprise du sujet : vérin en haut à gauche, distributeur 4/3 au
/// centre, groupe moteur-pompe en bas, limiteur de pression et filtre à droite.
pub fn montage1() -> Circuit {
    let mut c = Circuit::new("Montage 1");
    let cylinder = c.add(K::DoubleActingCylinder.default_params(), g(0, -22));
    let valve = c.add(K::Valve43ClosedCenter.default_params(), g(20, 0));
    let motor = c.add(K::ElectricMotor.default_params(), g(9, 20));
    let pump = c.add(K::FixedPump.default_params(), g(18, 20));
    let tee = c.add(K::Tee.default_params(), g(18, 10));
    let relief = c.add(K::ReliefValve.default_params(), g(30, 16));
    let filter = c.add(K::Filter.default_params(), g(38, 16));
    let tank_pump = c.add(K::Tank.default_params(), g(18, 26));
    let tank_relief = c.add(K::Tank.default_params(), g(30, 26));
    let tank_filter = c.add(K::Tank.default_params(), g(38, 26));

    let links = [
        (p(motor, "shaft"), p(pump, "shaft"), vec![]),
        (p(pump, "in"), p(tank_pump, "port"), vec![]),
        (p(pump, "out"), p(tee, "1"), vec![]),
        (p(tee, "2"), p(valve, "P"), vec![]),
        (p(tee, "3"), p(relief, "in"), vec![g(30, 10)]),
        (p(relief, "out"), p(tank_relief, "port"), vec![]),
        (p(valve, "A"), p(cylinder, "cap"), vec![g(18, -15)]),
        (p(valve, "B"), p(cylinder, "rod"), vec![g(22, -29)]),
        (p(valve, "T"), p(filter, "in"), vec![g(22, 6), g(38, 6)]),
        (p(filter, "out"), p(tank_filter, "port"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("montage 1 : liaison valide");
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn montage1_is_complete() {
        let c = montage1();
        assert_eq!(c.components.len(), 10);
        assert_eq!(c.connections.len(), 10);
        assert!(c.issues().is_empty(), "{:?}", c.issues());
    }
}
