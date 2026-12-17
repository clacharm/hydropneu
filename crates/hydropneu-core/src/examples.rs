//! Circuits d'exemple : les montages du TP1, et les premiers montages
//! pneumatiques (docs/CADRAGE.md §3.4).

use crate::catalog::{ComponentKind as K, Workspace};
use crate::circuit::{Circuit, ComponentId, GridPos, PortRef, Rotation};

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
    let valve = c.add(K::Valve43.default_params(), g(20, 0));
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

/// Pneumatique 1 : vérin double effet commandé par un distributeur 5/2 à
/// bouton-poussoir et rappel par ressort, vitesse réglée à l'échappement par
/// deux réducteurs de débit unidirectionnels.
pub fn pneumatique1() -> Circuit {
    let mut c = Circuit::new("Pneumatique 1");
    c.workspace = Workspace::Pneumatic;
    let cylinder = c.add(K::PneuDoubleActingCylinder.default_params(), g(0, -22));
    // Entrée côté vérin : l'air qui s'échappe du vérin est étranglé, celui qui
    // y entre passe par le clapet.
    let restrictor_cap = c.add(K::PneuFlowRestrictor.default_params(), g(12, -9));
    let restrictor_rod = c.add(K::PneuFlowRestrictor.default_params(), g(32, -20));
    let valve = c.add(K::PneuValve52.default_params(), g(20, 0));
    let frl = c.add(K::AirServiceUnit.default_params(), g(23, 11));
    let source = c.add(K::AirSource.default_params(), g(23, 20));
    if let Some(f) = c.component_mut(frl) {
        f.rotation = Rotation::R180;
    }
    let links = [
        (p(cylinder, "cap"), p(restrictor_cap, "in"), vec![g(12, -15)]),
        (p(restrictor_cap, "out"), p(valve, "4"), vec![]),
        (p(cylinder, "rod"), p(restrictor_rod, "in"), vec![g(32, -29)]),
        (p(restrictor_rod, "out"), p(valve, "2"), vec![]),
        (p(source, "out"), p(frl, "in"), vec![]),
        (p(frl, "out"), p(valve, "1"), vec![]),
    ];
    for (a, b, waypoints) in links {
        c.connect(a, b, waypoints).expect("pneumatique 1 : liaison valide");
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

    #[test]
    fn pneumatique1_is_complete() {
        use crate::circuit::Issue;
        let c = pneumatique1();
        assert_eq!(c.components.len(), 6);
        // Échappements 3 et 5 laissés libres : ouverts à l'atmosphère.
        assert_eq!(c.issues(), [Issue::PneumaticNotYet]);
        // Pas d'air dans l'huile, même par un raccord en T.
        let mut both = c.clone();
        let tank = both.add(K::Tank.default_params(), g(60, 0));
        let valve = both.components.iter().find(|x| x.kind() == K::PneuValve52).unwrap().id;
        assert!(both.connect(p(valve, "3"), p(tank, "port"), vec![]).is_err());
        let index = both.connections.len() - 1;
        let tee = both.insert_tee(index, g(23, 5), vec![], vec![]).unwrap();
        assert!(both.connect(p(tee, "3"), p(tank, "port"), vec![]).is_err());
        let silencer = both.add(K::Silencer.default_params(), g(60, 10));
        assert!(both.connect(p(tee, "3"), p(silencer, "port"), vec![]).is_ok());
    }
}
