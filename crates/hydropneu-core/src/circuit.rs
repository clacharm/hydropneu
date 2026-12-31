//! Circuit : composants placés sur une grille et liaisons entre orifices.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::catalog::{ComponentKind, Params, PortDomain, WorkFluid};

/// Identifiant d'un composant, stable dans un circuit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ComponentId(pub u32);

/// Position sur la grille du schéma (une unité = un pas de grille).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
}

impl GridPos {
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Orientation d'un composant, par quarts de tour dans le sens horaire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    R0,
    R90,
    R180,
    R270,
}

impl Rotation {
    pub fn next(self) -> Self {
        match self {
            Rotation::R0 => Rotation::R90,
            Rotation::R90 => Rotation::R180,
            Rotation::R180 => Rotation::R270,
            Rotation::R270 => Rotation::R0,
        }
    }

    pub fn quarter_turns(self) -> u8 {
        match self {
            Rotation::R0 => 0,
            Rotation::R90 => 1,
            Rotation::R180 => 2,
            Rotation::R270 => 3,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub id: ComponentId,
    /// Repère affiché sur le schéma (P1, VDE1…).
    pub tag: String,
    pub pos: GridPos,
    #[serde(default)]
    pub rotation: Rotation,
    /// Symbole retourné gauche-droite, avant la rotation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirrored: bool,
    pub params: Params,
}

impl Component {
    pub fn kind(&self) -> ComponentKind {
        self.params.kind()
    }
}

/// Un orifice d'un composant.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortRef {
    pub component: ComponentId,
    pub port: String,
}

impl PortRef {
    pub fn new(component: ComponentId, port: &str) -> Self {
        Self {
            component,
            port: port.to_owned(),
        }
    }
}

/// Conduite (ou liaison mécanique) entre deux orifices, avec ses points de passage.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Connection {
    pub a: PortRef,
    pub b: PortRef,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waypoints: Vec<GridPos>,
}

/// Liaison d'un orifice vers un port d'un autre moteur (ELEN, ENER).
/// Réservé pour les montages mixtes : docs/CADRAGE.md §3.6.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CouplingLink {
    pub port: PortRef,
    /// Module ELEXIA qui calcule l'autre côté (`elen`, `ener`…).
    pub module: String,
    /// Nom du port de couplage côté module.
    pub remote: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Circuit {
    pub name: String,
    pub components: Vec<Component>,
    pub connections: Vec<Connection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub couplings: Vec<CouplingLink>,
    /// Paramètres du calcul ; omis du fichier s'ils sont ceux par défaut.
    #[serde(default, skip_serializing_if = "crate::settings::Settings::is_default")]
    pub settings: crate::settings::Settings,
    /// Espace de travail (catalogue du ruban) ; omis en hydraulique.
    #[serde(default, skip_serializing_if = "crate::catalog::Workspace::is_default")]
    pub workspace: crate::catalog::Workspace,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CircuitError {
    UnknownComponent(ComponentId),
    UnknownPort { tag: String, port: String },
    DomainMismatch,
    PortInUse { tag: String, port: String },
    SamePort,
}

impl fmt::Display for CircuitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CircuitError::UnknownComponent(id) => write!(f, "composant inconnu (n° {})", id.0),
            CircuitError::UnknownPort { tag, port } => write!(f, "{tag} n'a pas d'orifice « {port} »"),
            CircuitError::DomainMismatch => f.write_str("on ne relie pas une conduite à un arbre"),
            CircuitError::PortInUse { tag, port } => {
                write!(f, "l'orifice {port} de {tag} est déjà relié (utiliser un raccord en T)")
            }
            CircuitError::SamePort => f.write_str("un orifice ne se relie pas à lui-même"),
        }
    }
}

impl std::error::Error for CircuitError {}

/// Défaut repéré par la vérification du schéma.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Issue {
    FreePort { tag: String, port: &'static str },
    NoTank,
    NoAirSource,
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Issue::FreePort { tag, port } => write!(f, "{tag} : orifice libre ({port})"),
            Issue::NoTank => f.write_str("le circuit n'a pas de réservoir"),
            Issue::NoAirSource => f.write_str("le circuit n'a pas de source d'air comprimé"),
        }
    }
}

impl Circuit {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Ajoute un composant avec le prochain repère libre de sa nature.
    pub fn add(&mut self, params: Params, pos: GridPos) -> ComponentId {
        let id = ComponentId(self.components.iter().map(|c| c.id.0 + 1).max().unwrap_or(1));
        let tag = self.next_tag(params.kind().tag_prefix());
        self.components.push(Component {
            id,
            tag,
            pos,
            rotation: Rotation::R0,
            mirrored: false,
            params,
        });
        id
    }

    fn next_tag(&self, prefix: &str) -> String {
        let n = self
            .components
            .iter()
            .filter_map(|c| c.tag.strip_prefix(prefix)?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("{prefix}{}", n + 1)
    }

    pub fn component(&self, id: ComponentId) -> Option<&Component> {
        self.components.iter().find(|c| c.id == id)
    }

    pub fn component_mut(&mut self, id: ComponentId) -> Option<&mut Component> {
        self.components.iter_mut().find(|c| c.id == id)
    }

    fn port_domain(&self, r: &PortRef) -> Result<PortDomain, CircuitError> {
        let c = self
            .component(r.component)
            .ok_or(CircuitError::UnknownComponent(r.component))?;
        c.params
            .ports()
            .find(|p| p.id == r.port)
            .map(|p| p.domain)
            .ok_or_else(|| CircuitError::UnknownPort {
                tag: c.tag.clone(),
                port: r.port.clone(),
            })
    }

    /// Domaine d'un orifice ; pour un orifice « tout fluide » (T, appareil de
    /// mesure), celui des conduites déjà raccordées au composant.
    fn effective_domain(&self, r: &PortRef) -> Result<PortDomain, CircuitError> {
        let d = self.port_domain(r)?;
        if d != PortDomain::Fluid {
            return Ok(d);
        }
        for conn in &self.connections {
            for (mine, other) in [(&conn.a, &conn.b), (&conn.b, &conn.a)] {
                if mine.component == r.component {
                    if let Ok(o) = self.port_domain(other) {
                        if o != PortDomain::Fluid {
                            return Ok(o);
                        }
                    }
                }
            }
        }
        Ok(d)
    }

    /// Domaine d'une conduite : celui de l'orifice qui n'est pas « tout
    /// fluide » (`Fluid` si les deux le sont).
    fn pipe_domain(&self, conn: &Connection) -> Option<PortDomain> {
        let (a, b) = (self.port_domain(&conn.a).ok()?, self.port_domain(&conn.b).ok()?);
        Some(if a == PortDomain::Fluid { b } else { a })
    }

    /// Domaine d'une liaison, suivi de proche en proche à travers les
    /// raccords et appareils « tout fluide ». Sans rien qui le fixe : l'air en
    /// espace pneumatique, l'huile sinon.
    pub fn line_domain(&self, conn: &Connection) -> PortDomain {
        // Un pressostat a aussi des bornes électriques : on ne suit que le
        // fluide.
        if let Some(d) = self.pipe_domain(conn).filter(|d| *d != PortDomain::Fluid) {
            return d;
        }
        let mut todo = vec![conn];
        let mut seen: Vec<ComponentId> = Vec::new();
        while let Some(c) = todo.pop() {
            match self.pipe_domain(c) {
                Some(d @ (PortDomain::Hydraulic | PortDomain::Pneumatic)) => return d,
                Some(PortDomain::Fluid) => {}
                _ => continue,
            }
            for id in [c.a.component, c.b.component] {
                if !seen.contains(&id) {
                    seen.push(id);
                    let touches = |k: &&Connection| k.a.component == id || k.b.component == id;
                    todo.extend(self.connections.iter().filter(touches));
                }
            }
        }
        match self.workspace.fluid() {
            WorkFluid::Air => PortDomain::Pneumatic,
            WorkFluid::Oil => PortDomain::Hydraulic,
        }
    }

    pub fn is_connected(&self, r: &PortRef) -> bool {
        self.connections.iter().any(|c| &c.a == r || &c.b == r)
    }

    /// Relie deux orifices libres de même domaine.
    pub fn connect(&mut self, a: PortRef, b: PortRef, waypoints: Vec<GridPos>) -> Result<(), CircuitError> {
        if a == b {
            return Err(CircuitError::SamePort);
        }
        if !self.effective_domain(&a)?.joins(self.effective_domain(&b)?) {
            return Err(CircuitError::DomainMismatch);
        }
        // Une borne électrique reçoit plusieurs fils (le même fil, une fois).
        if self.port_domain(&a)? == PortDomain::Electrical {
            if self
                .connections
                .iter()
                .any(|c| (c.a == a && c.b == b) || (c.a == b && c.b == a))
            {
                return Err(CircuitError::SamePort);
            }
            self.connections.push(Connection { a, b, waypoints });
            return Ok(());
        }
        for r in [&a, &b] {
            if self.is_connected(r) {
                let tag = self.component(r.component).map(|c| c.tag.clone()).unwrap_or_default();
                return Err(CircuitError::PortInUse {
                    tag,
                    port: r.port.clone(),
                });
            }
        }
        self.connections.push(Connection { a, b, waypoints });
        Ok(())
    }

    /// Retire un composant et tout ce qui y est relié.
    pub fn remove(&mut self, id: ComponentId) -> Option<Component> {
        let index = self.components.iter().position(|c| c.id == id)?;
        self.connections.retain(|c| c.a.component != id && c.b.component != id);
        self.couplings.retain(|c| c.port.component != id);
        Some(self.components.remove(index))
    }

    /// Coupe la conduite `index` par un raccord en T posé en `at` ; `before`
    /// et `after` sont les points de passage de part et d'autre du T. Rend le
    /// T, dont la voie 3 reste libre pour la nouvelle conduite.
    pub fn insert_tee(
        &mut self,
        index: usize,
        at: GridPos,
        before: Vec<GridPos>,
        after: Vec<GridPos>,
    ) -> Option<ComponentId> {
        let old = self.connections.get(index)?.clone();
        if !self.port_domain(&old.a).ok()?.is_fluid() {
            return None;
        }
        let tee = self.add(Params::Tee, at);
        self.connections[index] = Connection {
            a: old.a,
            b: PortRef::new(tee, "1"),
            waypoints: before,
        };
        self.connections.push(Connection {
            a: PortRef::new(tee, "2"),
            b: old.b,
            waypoints: after,
        });
        Some(tee)
    }

    /// Coupe la conduite `index` par un composant en ligne (entrée côté `a`,
    /// sortie côté `b`) posé en `at` avec la rotation donnée.
    pub fn insert_inline(
        &mut self,
        index: usize,
        params: Params,
        at: GridPos,
        rotation: Rotation,
        before: Vec<GridPos>,
        after: Vec<GridPos>,
    ) -> Option<ComponentId> {
        let kind = params.kind();
        if kind.port("in").is_none() || kind.port("out").is_none() {
            return None;
        }
        let old = self.connections.get(index)?.clone();
        let fluid = self.pipe_domain(&old)?;
        if !kind.port("in").is_some_and(|p| p.domain.joins(fluid)) {
            return None;
        }
        let id = self.add(params, at);
        if let Some(c) = self.component_mut(id) {
            c.rotation = rotation;
        }
        self.connections[index] = Connection {
            a: old.a,
            b: PortRef::new(id, "in"),
            waypoints: before,
        };
        self.connections.push(Connection {
            a: PortRef::new(id, "out"),
            b: old.b,
            waypoints: after,
        });
        Some(id)
    }

    /// Supprime la conduite `index`. Un raccord en T qui ne relie plus que
    /// deux conduites est retiré et ses deux conduites n'en font plus qu'une ;
    /// un T qui ne relie plus rien disparaît.
    pub fn disconnect(&mut self, index: usize) -> Option<Connection> {
        if index >= self.connections.len() {
            return None;
        }
        let removed = self.connections.remove(index);
        for end in [&removed.a, &removed.b] {
            if self
                .component(end.component)
                .is_some_and(|c| c.kind() == ComponentKind::Tee)
            {
                self.simplify_tee(end.component);
            }
        }
        Some(removed)
    }

    fn simplify_tee(&mut self, tee: ComponentId) {
        let Some(pos) = self.component(tee).map(|c| c.pos) else {
            return;
        };
        let ends: Vec<usize> = (0..self.connections.len())
            .filter(|i| self.connections[*i].a.component == tee || self.connections[*i].b.component == tee)
            .collect();
        match ends.as_slice() {
            [] => {
                self.remove(tee);
            }
            [i, j] => {
                // Chacune orientée vers le T, puis la seconde retournée.
                let toward = |c: &Connection| {
                    if c.b.component == tee {
                        (c.a.clone(), c.waypoints.clone())
                    } else {
                        (c.b.clone(), c.waypoints.iter().rev().copied().collect())
                    }
                };
                let (from, mut waypoints) = toward(&self.connections[*i]);
                let (to, back) = toward(&self.connections[*j]);
                waypoints.push(pos);
                waypoints.extend(back.into_iter().rev());
                let merged = Connection {
                    a: from,
                    b: to,
                    waypoints,
                };
                self.connections[*i] = merged;
                self.connections.remove(*j);
                self.remove(tee);
            }
            _ => {}
        }
    }

    /// Efface les points de passage des conduites d'un composant (après un
    /// déplacement ou une rotation, elles sont retracées au plus court).
    pub fn reroute(&mut self, id: ComponentId) {
        for c in &mut self.connections {
            if c.a.component == id || c.b.component == id {
                c.waypoints.clear();
            }
        }
    }

    /// Vérification du schéma avant simulation.
    pub fn issues(&self) -> Vec<Issue> {
        let mut issues = Vec::new();
        for c in &self.components {
            for p in c.params.ports().filter(|p| !p.vent) {
                if !self.is_connected(&PortRef::new(c.id, p.id)) {
                    issues.push(Issue::FreePort {
                        tag: c.tag.clone(),
                        port: p.label,
                    });
                }
            }
        }
        let hydraulic = self
            .components
            .iter()
            .any(|c| c.kind().ports().iter().any(|p| p.domain == PortDomain::Hydraulic));
        if hydraulic && !self.components.iter().any(|c| c.kind() == ComponentKind::Tank) {
            issues.push(Issue::NoTank);
        }
        let pneumatic = self
            .components
            .iter()
            .any(|c| c.kind().ports().iter().any(|p| p.domain == PortDomain::Pneumatic));
        if pneumatic && !self.components.iter().any(|c| c.kind() == ComponentKind::AirSource) {
            issues.push(Issue::NoAirSource);
        }
        issues
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::Workspace;

    /// Une conduite que rien ne fixe prend le fluide de l'espace de travail,
    /// avec ou sans commande électrique.
    #[test]
    fn an_undecided_pipe_takes_the_fluid_of_the_workspace() {
        for (w, domain) in [
            (Workspace::Hydraulic, PortDomain::Hydraulic),
            (Workspace::ElectroHydraulic, PortDomain::Hydraulic),
            (Workspace::Pneumatic, PortDomain::Pneumatic),
            (Workspace::ElectroPneumatic, PortDomain::Pneumatic),
        ] {
            let mut c = Circuit::new("t");
            c.workspace = w;
            let a = c.add(Params::Tee, GridPos::new(0, 0));
            let b = c.add(Params::Tee, GridPos::new(10, 0));
            let port = |component, port: &str| PortRef {
                component,
                port: port.to_owned(),
            };
            c.connect(port(a, "1"), port(b, "2"), vec![]).unwrap();
            assert_eq!(c.line_domain(&c.connections[0]), domain, "{w:?}");
        }
    }

    /// La prise d'un pressostat piquée sur un T porte de l'huile, ses fils
    /// de l'électricité.
    #[test]
    fn a_pressure_switch_taps_oil() {
        let c = crate::examples::electrohydraulique1();
        let switch = c.components.iter().find(|x| x.kind() == ComponentKind::PressureSwitch);
        let id = switch.unwrap().id;
        let mine = c
            .connections
            .iter()
            .filter(|k| k.a.component == id || k.b.component == id);
        let domains: Vec<PortDomain> = mine.map(|k| c.line_domain(k)).collect();
        assert_eq!(domains.iter().filter(|d| **d == PortDomain::Hydraulic).count(), 1);
        assert_eq!(domains.iter().filter(|d| **d == PortDomain::Electrical).count(), 2);
    }

    fn pump_and_motor() -> (Circuit, ComponentId, ComponentId) {
        let mut c = Circuit::new("essai");
        let m = c.add(ComponentKind::ElectricMotor.default_params(), GridPos::new(0, 0));
        let p = c.add(ComponentKind::FixedPump.default_params(), GridPos::new(10, 0));
        (c, m, p)
    }

    /// Pompe P1 (sortie) reliée au réservoir R1 par une conduite coudée.
    fn pipe() -> (Circuit, ComponentId, ComponentId) {
        let mut c = Circuit::new("essai");
        let p = c.add(ComponentKind::FixedPump.default_params(), GridPos::new(0, 0));
        let t = c.add(ComponentKind::Tank.default_params(), GridPos::new(10, 10));
        c.connect(
            PortRef::new(p, "out"),
            PortRef::new(t, "port"),
            vec![GridPos::new(0, -6), GridPos::new(10, -6)],
        )
        .unwrap();
        (c, p, t)
    }

    #[test]
    fn a_tee_splits_a_pipe_and_merges_back() {
        let (mut c, p, t) = pipe();
        let original = c.connections[0].clone();
        let tee = c
            .insert_tee(
                0,
                GridPos::new(5, -6),
                vec![GridPos::new(0, -6)],
                vec![GridPos::new(10, -6)],
            )
            .unwrap();
        assert_eq!(c.connections.len(), 2);
        assert!(c.is_connected(&PortRef::new(tee, "1")) && c.is_connected(&PortRef::new(tee, "2")));
        assert!(!c.is_connected(&PortRef::new(tee, "3")));
        // Une troisième conduite sur la voie 3, puis on la retire : le T disparaît.
        let tank2 = c.add(ComponentKind::Tank.default_params(), GridPos::new(5, 4));
        c.connect(PortRef::new(tee, "3"), PortRef::new(tank2, "port"), Vec::new())
            .unwrap();
        let last = c.connections.len() - 1;
        c.disconnect(last).unwrap();
        assert!(c.component(tee).is_none());
        assert_eq!(c.connections.len(), 1);
        let merged = &c.connections[0];
        assert_eq!((&merged.a, &merged.b), (&original.a, &original.b));
        assert_eq!(
            merged.waypoints,
            [GridPos::new(0, -6), GridPos::new(5, -6), GridPos::new(10, -6)]
        );
        let _ = (p, t);
    }

    #[test]
    fn merging_respects_the_direction_of_each_pipe() {
        let (mut c, _, _) = pipe();
        let tee = c
            .insert_tee(
                0,
                GridPos::new(5, -6),
                vec![GridPos::new(0, -6)],
                vec![GridPos::new(10, -6)],
            )
            .unwrap();
        // Retourne la seconde moitié : la fusion doit rester dans l'ordre.
        let k = c.connections.iter().position(|k| k.a.component == tee).unwrap();
        let conn = &mut c.connections[k];
        std::mem::swap(&mut conn.a, &mut conn.b);
        conn.waypoints.reverse();
        let lonely = c.add(ComponentKind::Tank.default_params(), GridPos::new(5, 4));
        c.connect(PortRef::new(lonely, "port"), PortRef::new(tee, "3"), Vec::new())
            .unwrap();
        c.disconnect(c.connections.len() - 1).unwrap();
        let w = &c.connections[0].waypoints;
        assert_eq!(w, &[GridPos::new(0, -6), GridPos::new(5, -6), GridPos::new(10, -6)]);
    }

    #[test]
    fn a_shaft_is_not_split() {
        let (mut c, m, p) = pump_and_motor();
        c.connect(PortRef::new(m, "shaft"), PortRef::new(p, "shaft"), Vec::new())
            .unwrap();
        assert!(c.insert_tee(0, GridPos::new(5, 0), Vec::new(), Vec::new()).is_none());
        assert_eq!(c.components.len(), 2);
    }

    #[test]
    fn tags_are_numbered_per_kind() {
        let mut c = Circuit::new("essai");
        c.add(Params::Tank, GridPos::default());
        c.add(Params::Tank, GridPos::default());
        c.add(Params::Tee, GridPos::default());
        let tags: Vec<_> = c.components.iter().map(|c| c.tag.as_str()).collect();
        assert_eq!(tags, ["R1", "R2", "T1"]);
    }

    #[test]
    fn tag_numbering_skips_removed_gaps_upwards() {
        let mut c = Circuit::new("essai");
        let r1 = c.add(Params::Tank, GridPos::default());
        c.add(Params::Tank, GridPos::default());
        c.remove(r1);
        c.add(Params::Tank, GridPos::default());
        assert_eq!(c.components.last().map(|c| c.tag.as_str()), Some("R3"));
    }

    #[test]
    fn connect_checks_domains_and_ports() {
        let (mut c, m, p) = pump_and_motor();
        assert_eq!(
            c.connect(PortRef::new(m, "shaft"), PortRef::new(p, "out"), vec![]),
            Err(CircuitError::DomainMismatch)
        );
        assert!(matches!(
            c.connect(PortRef::new(m, "nope"), PortRef::new(p, "shaft"), vec![]),
            Err(CircuitError::UnknownPort { .. })
        ));
        c.connect(PortRef::new(m, "shaft"), PortRef::new(p, "shaft"), vec![])
            .unwrap();
        assert!(matches!(
            c.connect(PortRef::new(p, "shaft"), PortRef::new(m, "shaft"), vec![]),
            Err(CircuitError::PortInUse { .. })
        ));
    }

    #[test]
    fn remove_drops_connections() {
        let (mut c, m, p) = pump_and_motor();
        c.connect(PortRef::new(m, "shaft"), PortRef::new(p, "shaft"), vec![])
            .unwrap();
        c.remove(m);
        assert!(c.connections.is_empty());
        assert_eq!(c.components.len(), 1);
    }

    #[test]
    fn issues_report_free_ports_and_missing_tank() {
        let (c, _, _) = pump_and_motor();
        let issues = c.issues();
        assert!(issues.contains(&Issue::NoTank));
        assert_eq!(issues.iter().filter(|i| matches!(i, Issue::FreePort { .. })).count(), 4);
    }

    #[test]
    fn rotation_cycles() {
        let mut r = Rotation::R0;
        for _ in 0..4 {
            r = r.next();
        }
        assert_eq!(r, Rotation::R0);
    }
}
