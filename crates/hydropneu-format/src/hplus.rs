//! Import des fichiers `.h+p` de Hydro+Pneu v1.1 (1997-2002).
//!
//! Format texte décodé sur les montages du TP1 (docs/CADRAGE.md §2.4) :
//!
//! ```text
//! Hydro+Pneu_v1.1_Copyright_1997_2002
//! (4 lignes vides)
//! N                      nombre de composants
//! type, 0, (x,y), valeurs…     N enregistrements, longueur fixée par le type
//! L                      nombre de conduites
//! n, n × (x,y), typeA, numA, orificeA, typeB, numB, orificeB
//! 0, 0
//! ```
//!
//! Les positions sont en pixels. Les deux dernières valeurs d'un enregistrement
//! sont l'angle (degrés, sens trigonométrique) et le retournement. Le moteur et
//! la pompe sont liés par juxtaposition, la masse et son vérin par leur numéro :
//! ces liaisons sont reconstruites ici. Les appareils de mesure sont posés sur
//! la conduite hydraulique la plus proche de leur étiquette.

use std::collections::HashMap;
use std::fmt;

use hydropneu_core::{
    Circuit, ComponentId, ComponentKind, Controls, GridPos, Params, PortRef, Rotation, ValveCenter, ValvePosition,
};

/// Extension des fichiers de Hydro+Pneu.
pub const EXTENSION: &str = "h+p";

/// Pixels d'origine par pas de grille.
const PX_PER_UNIT: f64 = 4.0;
/// Écart (en pas) au-delà duquel un point de passage n'est pas recalé sur
/// l'orifice voisin.
const SNAP: i32 = 6;

const HEADER: &str = "Hydro+Pneu";

/// Codes de type des enregistrements.
mod code {
    pub const CYLINDER: u32 = 0;
    pub const PUMP: u32 = 3;
    pub const ELECTRIC_MOTOR: u32 = 11;
    pub const THERMAL_ENGINE: u32 = 12;
    pub const RELIEF: u32 = 13;
    pub const SEQUENCE: u32 = 16;
    pub const TANK: u32 = 21;
    pub const MASS: u32 = 23;
    pub const PRESSURE_GAUGE: u32 = 34;
    pub const FLOW_METER: u32 = 35;
    pub const VALVE: u32 = 40;
    pub const TEE: u32 = 41;
    pub const RESTRICTOR: u32 = 46;
    pub const REGULATOR: u32 = 56;
    pub const DRIVING_MASS: u32 = 57;
    pub const FILTER: u32 = 58;
}

/// Nombre de valeurs qui suivent la position, selon le type.
fn record_len(code: u32, first: f64) -> Option<usize> {
    Some(match code {
        code::CYLINDER => 25,
        code::PUMP => 15,
        code::ELECTRIC_MOTOR | code::THERMAL_ENGINE => 14,
        code::RELIEF => 11,
        code::SEQUENCE | code::TEE => 13,
        code::TANK => 16,
        code::MASS | code::DRIVING_MASS => 20,
        code::PRESSURE_GAUGE | code::FLOW_METER => 8,
        // La première valeur est le nombre de voies.
        code::VALVE => 7 + 2 * (first.max(0.0) as usize),
        code::RESTRICTOR | code::REGULATOR => 18,
        code::FILTER => 10,
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub enum HplusError {
    /// Première ligne inattendue : ce n'est pas un fichier Hydro+Pneu.
    NotHplus,
    /// Fichier tronqué ou valeur illisible (ligne comptée à partir de 1).
    Syntax { line: usize, expected: &'static str },
    /// Type de composant inconnu : la longueur de l'enregistrement l'est aussi.
    UnknownType { line: usize, code: u32 },
}

impl fmt::Display for HplusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HplusError::NotHplus => write!(f, "ce fichier n'est pas un montage Hydro+Pneu"),
            HplusError::Syntax { line, expected } => {
                write!(f, "fichier Hydro+Pneu illisible ligne {line} : {expected} attendu")
            }
            HplusError::UnknownType { line, code } => write!(
                f,
                "composant Hydro+Pneu de type {code} (ligne {line}) inconnu d'HYDROPNEU : import impossible"
            ),
        }
    }
}

impl std::error::Error for HplusError {}

/// Résultat d'un import : le circuit et ce qui n'a pas pu être repris tel quel.
#[derive(Debug)]
pub struct Import {
    pub circuit: Circuit,
    pub notes: Vec<String>,
}

/// Texte d'un fichier `.h+p` (encodage Windows d'origine, lu comme Latin-1).
pub fn decode(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

struct Lines<'a> {
    lines: Vec<&'a str>,
    next: usize,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            lines: text.lines().map(|l| l.trim_end_matches('\r').trim()).collect(),
            next: 0,
        }
    }

    fn line(&self) -> usize {
        self.next + 1
    }

    fn raw(&mut self, expected: &'static str) -> Result<&'a str, HplusError> {
        let line = self.line();
        let s = self.lines.get(self.next).ok_or(HplusError::Syntax { line, expected })?;
        self.next += 1;
        Ok(s)
    }

    fn number(&mut self, expected: &'static str) -> Result<f64, HplusError> {
        let line = self.line();
        let s = self.raw(expected)?;
        s.parse::<f64>().map_err(|_| HplusError::Syntax { line, expected })
    }

    fn count(&mut self, expected: &'static str) -> Result<usize, HplusError> {
        let line = self.line();
        let v = self.number(expected)?;
        if v < 0.0 || v.fract() != 0.0 || v > 100_000.0 {
            return Err(HplusError::Syntax { line, expected });
        }
        Ok(v as usize)
    }

    fn point(&mut self) -> Result<(f64, f64), HplusError> {
        const EXPECTED: &str = "une position (x,y)";
        let line = self.line();
        let err = HplusError::Syntax {
            line,
            expected: EXPECTED,
        };
        let s = self.raw(EXPECTED)?;
        let inner = s
            .strip_prefix('(')
            .and_then(|s| s.strip_suffix(')'))
            .ok_or(err.clone())?;
        let (x, y) = inner.split_once(',').ok_or(err.clone())?;
        match (x.trim().parse(), y.trim().parse()) {
            (Ok(x), Ok(y)) => Ok((x, y)),
            _ => Err(err),
        }
    }
}

struct Record {
    code: u32,
    pos: (f64, f64),
    values: Vec<f64>,
}

impl Record {
    fn value(&self, i: usize) -> f64 {
        self.values.get(i).copied().unwrap_or(0.0)
    }

    /// Numéro du composant, propre à son type.
    fn number(&self) -> i64 {
        let i = if self.code == code::VALVE { 3 } else { 0 };
        self.value(i) as i64
    }

    /// Angle (degrés, sens trigonométrique) et retournement.
    fn orientation(&self) -> (f64, bool) {
        let n = self.values.len();
        if n < 2 {
            return (0.0, false);
        }
        (self.values[n - 2], self.values[n - 1] != 0.0)
    }
}

struct Link {
    points: Vec<(f64, f64)>,
    ends: [(u32, i64, usize); 2],
}

fn parse(text: &str) -> Result<(Vec<Record>, Vec<Link>), HplusError> {
    let mut l = Lines::new(text);
    if !l.raw("l'en-tête").is_ok_and(|h| h.starts_with(HEADER)) {
        return Err(HplusError::NotHplus);
    }
    for _ in 0..4 {
        l.raw("une ligne vide")?;
    }
    let n = l.count("le nombre de composants")?;
    let mut records = Vec::with_capacity(n);
    for _ in 0..n {
        let line = l.line();
        let code = l.count("un type de composant")? as u32;
        l.raw("un indicateur")?;
        let pos = l.point()?;
        let first = l.number("une valeur")?;
        let len = record_len(code, first).ok_or(HplusError::UnknownType { line, code })?;
        let mut values = vec![first];
        for _ in 1..len {
            values.push(l.number("une valeur")?);
        }
        records.push(Record { code, pos, values });
    }
    let n = l.count("le nombre de conduites")?;
    let mut links = Vec::with_capacity(n);
    for _ in 0..n {
        let k = l.count("le nombre de points de passage")?;
        let points = (0..k).map(|_| l.point()).collect::<Result<Vec<_>, _>>()?;
        let mut end = || -> Result<(u32, i64, usize), HplusError> {
            Ok((
                l.count("un type de composant")? as u32,
                l.number("un numéro de composant")? as i64,
                l.count("un numéro d'orifice")?,
            ))
        };
        let ends = [end()?, end()?];
        links.push(Link { points, ends });
    }
    Ok((records, links))
}

/// Paramètres d'HYDROPNEU pour un enregistrement ; `None` pour ce qui n'est
/// pas un composant de circuit (masse, appareil de mesure).
fn params(r: &Record, notes: &mut Vec<String>) -> Option<Params> {
    let v = |i| r.value(i);
    Some(match r.code {
        code::CYLINDER => Params::DoubleActingCylinder {
            piston_diameter_mm: v(2) * 10.0,
            rod_diameter_mm: v(4) * 10.0,
            stroke_mm: v(5) * 10.0,
            load_mass_kg: 0.0,
            driving_load: false,
            cushioned: false,
        },
        code::PUMP => Params::FixedPump {
            displacement_cm3: v(1),
            volumetric_efficiency_pct: v(4),
            mechanical_efficiency_pct: v(5),
        },
        // Le fichier .h+p ne porte pas de rendement.
        code::ELECTRIC_MOTOR => Params::ElectricMotor {
            rated_power_kw: v(7),
            rated_speed_rpm: v(8),
            efficiency_pct: hydropneu_core::catalog::default_motor_efficiency(),
        },
        code::THERMAL_ENGINE => Params::ThermalEngine {
            rated_power_kw: v(7),
            rated_speed_rpm: v(8),
        },
        code::RELIEF => Params::ReliefValve {
            cracking_pressure_bar: v(1),
        },
        code::SEQUENCE => Params::SequenceValve {
            opening_pressure_bar: v(3),
        },
        code::TANK => Params::Tank,
        code::VALVE => match (v(0) as i64, v(1) as i64) {
            (2, 2) => ComponentKind::Valve22.default_params(),
            (3, 2) => ComponentKind::Valve32.default_params(),
            (4, 2) => ComponentKind::Valve42.default_params(),
            (ways, positions) => {
                let center = match v(2) as i64 {
                    7 => ValveCenter::Closed,
                    10 => ValveCenter::Tandem,
                    other => {
                        notes.push(format!(
                            "Distributeur {} : centre de code {other} inconnu, remplacé par un centre fermé.",
                            r.number()
                        ));
                        ValveCenter::Closed
                    }
                };
                if (ways, positions) != (4, 3) {
                    notes.push(format!(
                        "Distributeur {} : {ways}/{positions} non disponible, remplacé par un 4/3.",
                        r.number()
                    ));
                }
                Params::Valve43 {
                    center,
                    position: ValvePosition::Center,
                    controls: Controls::three_position(),
                }
            }
        },
        code::TEE => Params::Tee,
        code::RESTRICTOR => Params::FlowRestrictor { section_mm2: v(1) },
        code::REGULATOR => Params::FlowRegulator { section_mm2: v(1) },
        code::FILTER => Params::Filter {
            nominal_flow_lpm: v(1),
            clogging_pct: v(2),
            rating_um: v(3),
        },
        _ => return None,
    })
}

/// Angle d'origine qui correspond à la rotation nulle d'HYDROPNEU.
fn base_angle(kind: ComponentKind) -> Option<i64> {
    use ComponentKind as K;
    match kind {
        K::DoubleActingCylinder => Some(90),
        K::Valve43 | K::Valve42 | K::Valve32 | K::Valve22 | K::SequenceValve => Some(0),
        K::FlowRestrictor | K::FlowRegulator => Some(270),
        // Pas d'orientation dans le fichier (ou sans objet).
        _ => None,
    }
}

fn rotation_from_degrees(deg: i64) -> Rotation {
    match deg.rem_euclid(360) {
        90 => Rotation::R90,
        180 => Rotation::R180,
        270 => Rotation::R270,
        _ => Rotation::R0,
    }
}

/// Rotation et retournement d'HYDROPNEU pour une orientation d'origine.
///
/// L'original tourne dans le sens trigonométrique puis retourne l'image
/// gauche-droite ; HYDROPNEU retourne dans le repère local puis tourne dans
/// le sens horaire. Retourner après une rotation θ revient à retourner avant
/// une rotation -θ.
fn orientation(kind: ComponentKind, angle: f64, flipped: bool) -> (Rotation, bool) {
    let Some(base) = base_angle(kind) else {
        return (Rotation::R0, false);
    };
    let quarter = ((angle / 90.0).round() as i64) * 90;
    let cw = base - quarter;
    if flipped {
        (rotation_from_degrees(-cw), true)
    } else {
        (rotation_from_degrees(cw), false)
    }
}

/// Nom de l'orifice d'HYDROPNEU pour un numéro d'orifice d'origine.
fn port_name(kind: ComponentKind, index: usize) -> Option<&'static str> {
    use ComponentKind as K;
    let names: &[&str] = match kind {
        K::DoubleActingCylinder => &["cap", "rod"],
        K::FixedPump => &["out", "in"],
        K::ReliefValve | K::FlowRestrictor | K::FlowRegulator => &["in", "out"],
        K::SequenceValve | K::Filter => &["out", "in"],
        K::Tank => &["port"],
        K::Valve43 | K::Valve42 => &["P", "A", "B", "T"],
        K::Valve32 => &["P", "A", "T"],
        K::Valve22 => &["P", "A"],
        K::Tee => &["1", "2", "3"],
        // Pas rencontrés dans les fichiers du TP : correspondance inconnue.
        _ => &[],
    };
    names.get(index).copied()
}

fn distance(a: &Record, b: &Record) -> f64 {
    (a.pos.0 - b.pos.0).hypot(a.pos.1 - b.pos.1)
}

fn grid(px: f64) -> i32 {
    (px / PX_PER_UNIT).round() as i32
}

fn kind_label(code: u32) -> &'static str {
    match code {
        code::PRESSURE_GAUGE => "manomètre",
        code::FLOW_METER => "débitmètre",
        _ => "composant",
    }
}

/// Convertit un montage Hydro+Pneu. `name` devient le nom du circuit.
pub fn import(text: &str, name: &str) -> Result<Import, HplusError> {
    import_with(text, name, true)
}

/// Comme [`import`] ; `instruments` faux laisse de côté manomètres et débitmètres.
fn import_with(text: &str, name: &str, instruments: bool) -> Result<Import, HplusError> {
    let (records, links) = parse(text)?;
    let mut notes = Vec::new();
    let mut circuit = Circuit::new(name);
    let mut ids: HashMap<(u32, i64), ComponentId> = HashMap::new();

    // Composants du circuit.
    for r in &records {
        let Some(params) = params(r, &mut notes) else { continue };
        let kind = params.kind();
        let id = circuit.add(params, GridPos::new(grid(r.pos.0), grid(r.pos.1)));
        let (angle, flipped) = r.orientation();
        let (rotation, mirrored) = orientation(kind, angle, flipped);
        if let Some(c) = circuit.component_mut(id) {
            c.rotation = rotation;
            c.mirrored = mirrored;
            c.tag = format!("{}{}", kind.tag_prefix(), r.number());
        }
        if ids.insert((r.code, r.number()), id).is_some() {
            notes.push(format!(
                "Deux composants portent le repère {}{} : les conduites vont au dernier.",
                kind.tag_prefix(),
                r.number()
            ));
        }
    }

    // Masses : posées sur la tige du vérin le plus proche (pas de lien par
    // numéro : dans les montages « pince », la masse 1 porte le vérin 2).
    let mut loaded = Vec::new();
    for r in records
        .iter()
        .filter(|r| matches!(r.code, code::MASS | code::DRIVING_MASS))
    {
        let cylinder = records
            .iter()
            .filter(|c| c.code == code::CYLINDER)
            .filter_map(|c| ids.get(&(c.code, c.number())).map(|id| (c, *id)))
            .filter(|(_, id)| !loaded.contains(id))
            .min_by(|(a, _), (b, _)| distance(a, r).total_cmp(&distance(b, r)))
            .map(|(_, id)| id);
        let Some(id) = cylinder else {
            notes.push(format!("Masse de {} kg sans vérin : non reprise.", r.value(1)));
            continue;
        };
        loaded.push(id);
        if let Some(c) = circuit.component_mut(id) {
            if let Params::DoubleActingCylinder {
                load_mass_kg,
                driving_load,
                ..
            } = &mut c.params
            {
                *load_mass_kg = r.value(1);
                *driving_load = r.code == code::DRIVING_MASS;
                if *driving_load {
                    notes.push(format!("{} porte une charge motrice de {} kg.", c.tag, r.value(1)));
                }
            }
        }
    }

    // Arbres : chaque moteur entraîne la pompe libre la plus proche.
    for r in records
        .iter()
        .filter(|r| matches!(r.code, code::ELECTRIC_MOTOR | code::THERMAL_ENGINE))
    {
        let Some(&motor) = ids.get(&(r.code, r.number())) else {
            continue;
        };
        let pump = records
            .iter()
            .filter(|p| p.code == code::PUMP)
            .filter_map(|p| ids.get(&(p.code, p.number())).map(|id| (p, *id)))
            .filter(|(_, id)| !circuit.is_connected(&PortRef::new(*id, "shaft")))
            .min_by(|(a, _), (b, _)| distance(a, r).total_cmp(&distance(b, r)));
        match pump {
            Some((_, pump)) => {
                let _ = circuit.connect(PortRef::new(motor, "shaft"), PortRef::new(pump, "shaft"), Vec::new());
            }
            None => notes.push(format!("Moteur {} sans pompe à entraîner.", r.number())),
        }
    }

    // Conduites.
    for link in &links {
        let mut refs = Vec::with_capacity(2);
        for &(code, number, port) in &link.ends {
            let found = ids.get(&(code, number)).and_then(|id| {
                let kind = circuit.component(*id)?.kind();
                Some(PortRef::new(*id, port_name(kind, port)?))
            });
            match found {
                Some(r) => refs.push(r),
                None => notes.push(format!(
                    "Conduite vers l'orifice {port} du composant {number} (type {code}) introuvable : non reprise."
                )),
            }
        }
        let Ok([a, b]) = <[PortRef; 2]>::try_from(refs) else {
            continue;
        };
        let mut waypoints: Vec<GridPos> = link.points.iter().map(|p| GridPos::new(grid(p.0), grid(p.1))).collect();
        snap_ends(&circuit, &a, &b, &mut waypoints);
        if let Err(e) = circuit.connect(a, b, waypoints) {
            notes.push(format!("Conduite non reprise : {e}."));
        }
    }

    if instruments {
        place_instruments(&mut circuit, &records, &mut notes);
    }
    Ok(Import { circuit, notes })
}

/// Distance maximale (pas de grille) entre l'étiquette d'un appareil de
/// mesure et la conduite qu'il mesure.
const INSTRUMENT_REACH: f32 = 15.0;

/// Manomètres et débitmètres : l'original les attache à une conduite par un
/// identifiant interne non reproductible ; on prend la conduite hydraulique
/// la plus proche de l'appareil. Le manomètre y est piqué par un T, le
/// débitmètre inséré en ligne.
fn place_instruments(circuit: &mut Circuit, records: &[Record], notes: &mut Vec<String>) {
    use hydropneu_symbols as sym;
    let (mut gauges, mut meters) = (0, 0);
    for r in records
        .iter()
        .filter(|r| matches!(r.code, code::PRESSURE_GAUGE | code::FLOW_METER))
    {
        let w = [grid(r.pos.0) as f32, grid(r.pos.1) as f32];
        let near = sym::nearest_pipe_point(circuit, w).filter(|n| {
            let conn = &circuit.connections[n.index];
            n.distance <= INSTRUMENT_REACH
                && circuit
                    .component(conn.a.component)
                    .and_then(|c| c.kind().port(&conn.a.port))
                    .is_some_and(|p| p.domain.is_fluid())
        });
        let Some(near) = near else {
            notes.push(format!(
                "{} {} sans conduite proche : non repris.",
                kind_label(r.code),
                r.number()
            ));
            continue;
        };
        let d = near.direction;
        let placed = if r.code == code::PRESSURE_GAUGE {
            // Piquage perpendiculaire, du côté de l'étiquette d'origine.
            let at = [near.at.x as f32, near.at.y as f32];
            let mut n = [-d[1], d[0]];
            if (w[0] - at[0]) * n[0] + (w[1] - at[1]) * n[1] < 0.0 {
                n = [-n[0], -n[1]];
            }
            let rotation = sym::rotation_for([0.0, -1.0], n);
            let port = [at[0] + 3.0 * n[0], at[1] + 3.0 * n[1]];
            let offset = sym::rotate(
                sym::port_offset(ComponentKind::PressureGauge, "port").unwrap_or([0.0, 2.0]),
                rotation,
            );
            let pos = GridPos::new(
                (port[0] - offset[0]).round() as i32,
                (port[1] - offset[1]).round() as i32,
            );
            circuit
                .insert_tee(near.index, near.at, near.before, near.after)
                .and_then(|tee| {
                    let gauge = circuit.add(Params::PressureGauge, pos);
                    if let Some(c) = circuit.component_mut(gauge) {
                        c.rotation = rotation;
                    }
                    circuit
                        .connect(PortRef::new(tee, "3"), PortRef::new(gauge, "port"), Vec::new())
                        .ok()?;
                    gauges += 1;
                    Some(gauge)
                })
        } else {
            // En ligne, au milieu du tronçon s'il est assez long, entrée côté `a`.
            let [s0, s1] = near.segment;
            let len = ((s1[0] - s0[0]).powi(2) + (s1[1] - s0[1]).powi(2)).sqrt();
            let t = if len >= 6.0 {
                let along = (near.at.x as f32 - s0[0]) * d[0] + (near.at.y as f32 - s0[1]) * d[1];
                along.clamp(3.0, len - 3.0)
            } else {
                len / 2.0
            };
            let center = GridPos::new((s0[0] + d[0] * t).round() as i32, (s0[1] + d[1] * t).round() as i32);
            let rotation = sym::rotation_for([0.0, -1.0], [-d[0], -d[1]]);
            let meter = circuit.insert_inline(near.index, Params::FlowMeter, center, rotation, near.before, near.after);
            if meter.is_some() {
                meters += 1;
            }
            meter
        };
        // Même numéro que dans l'original (manomètre n et débitmètre n se font face).
        if let Some(id) = placed {
            let prefix = if r.code == code::PRESSURE_GAUGE { "MA" } else { "DB" };
            let tag = format!("{prefix}{}", r.number());
            if !circuit.components.iter().any(|c| c.tag == tag) {
                if let Some(c) = circuit.component_mut(id) {
                    c.tag = tag;
                }
            }
        }
    }
    if gauges + meters > 0 {
        notes.push(format!(
            "{gauges} manomètre(s) et {meters} débitmètre(s) placés sur la conduite la plus proche : à vérifier."
        ));
    }
}

/// Réaligne le premier et le dernier point de passage sur l'orifice voisin.
///
/// Dans l'original, chaque tronçon est horizontal ou vertical : le coin qui
/// suit un orifice partage une coordonnée avec lui. Nos symboles n'ont pas la
/// taille d'origine, l'orifice a bougé de quelques pas : on recale la
/// coordonnée partagée (la plus proche), et avec elle les points suivants qui
/// lui étaient alignés.
fn snap_ends(circuit: &Circuit, a: &PortRef, b: &PortRef, waypoints: &mut [GridPos]) {
    let port = |r: &PortRef| {
        let c = circuit.component(r.component)?;
        let [x, y] = hydropneu_symbols::port_world(c, &r.port)?;
        Some(GridPos::new(x.round() as i32, y.round() as i32))
    };
    if waypoints.is_empty() {
        return;
    }
    if let Some(p) = port(a) {
        align(waypoints, p);
    }
    if let Some(p) = port(b) {
        waypoints.reverse();
        align(waypoints, p);
        waypoints.reverse();
    }
}

fn align(waypoints: &mut [GridPos], port: GridPos) {
    let first = waypoints[0];
    let (dx, dy) = ((first.x - port.x).abs(), (first.y - port.y).abs());
    if dx.min(dy) > SNAP {
        return;
    }
    if dx <= dy {
        for w in waypoints.iter_mut().take_while(|w| w.x == first.x) {
            w.x = port.x;
        }
    } else {
        for w in waypoints.iter_mut().take_while(|w| w.y == first.y) {
            w.y = port.y;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Montage minimal : moteur, pompe, réservoir, limiteur et vérin chargé.
    const SMALL: &str = "Hydro+Pneu_v1.1_Copyright_1997_2002\r\n\r\n\r\n\r\n\r\n7\r\n\
11\r\n0\r\n(508,464)\r\n1\r\n0.000\r\n0.000\r\n0\r\n0.000\r\n0.000\r\n0.000\r\n3.000\r\n1500.000\r\n0\r\n0.000\r\n0\r\n0.000\r\n0\r\n\
3\r\n0\r\n(564,464)\r\n1\r\n5.000\r\n20.000\r\n0\r\n92.000\r\n97.000\r\n-1.000\r\n0.000\r\n0\r\n0.000\r\n0\r\n0.000\r\n0\r\n0.000\r\n0\r\n\
21\r\n0\r\n(564,564)\r\n1\r\n0.000\r\n0.000\r\n0.000\r\n0\r\n20.000\r\n20.000\r\n20.000\r\n1.500\r\n25.000\r\n1.000\r\n0\r\n0.000\r\n0\r\n0.000\r\n0\r\n\
13\r\n0\r\n(676,460)\r\n1\r\n100.000\r\n0.000\r\n0.000\r\n10.000\r\n0.000\r\n0\r\n0.000\r\n0\r\n0.000\r\n0\r\n\
0\r\n0\r\n(724,184)\r\n3\r\n78.540\r\n10.000\r\n65.973\r\n4.000\r\n50.000\r\n0.000\r\n0.000\r\n0\r\n2\r\n1\r\n1\r\n0\r\n0\r\n0.000000\r\n0.000000\r\n0.000000\r\n90.000\r\n1\r\n90.000\r\n1\r\n90.000\r\n1\r\n90.000\r\n1\r\n\
23\r\n0\r\n(724,100)\r\n3\r\n1000.000\r\n0.000\r\n0\r\n0.000\r\n0.000\r\n50.000\r\n0.000\r\n0.000\r\n0.000\r\n0.000\r\n0.000\r\n0.000\r\n0\r\n0.000\r\n0.000\r\n90.000\r\n0\r\n90.000\r\n0\r\n\
35\r\n0\r\n(564,412)\r\n1\r\n1\r\n2\r\n19\r\n0.000\r\n0.000\r\n90.000\r\n0\r\n\
2\r\n0\r\n21\r\n1\r\n0\r\n3\r\n1\r\n1\r\n\
2\r\n(568,464)\r\n(568,300)\r\n3\r\n1\r\n0\r\n0\r\n3\r\n0\r\n\
0\r\n0\r\n";

    fn small() -> Import {
        import(SMALL, "essai").expect("import")
    }

    #[test]
    fn reads_components_and_parameters() {
        let imp = small();
        let c = &imp.circuit;
        assert_eq!(
            c.components.len(),
            6,
            "la masse n'est pas un composant, le débitmètre si"
        );
        let tags: Vec<_> = c.components.iter().map(|c| c.tag.as_str()).collect();
        assert_eq!(tags, ["ME1", "P1", "R1", "LP1", "VDE3", "DB1"]);
        let cyl = c.components.iter().find(|c| c.tag == "VDE3").unwrap();
        assert_eq!(
            cyl.params,
            Params::DoubleActingCylinder {
                piston_diameter_mm: 100.0,
                rod_diameter_mm: 40.0,
                stroke_mm: 500.0,
                load_mass_kg: 1000.0,
                driving_load: false,
                cushioned: false,
            }
        );
        assert!(cyl.mirrored, "vérin retourné dans le fichier");
        assert_eq!(cyl.rotation, Rotation::R0);
        assert_eq!(cyl.pos, GridPos::new(181, 46));
        let pump = c.components.iter().find(|c| c.tag == "P1").unwrap();
        assert_eq!(
            pump.params,
            Params::FixedPump {
                displacement_cm3: 5.0,
                volumetric_efficiency_pct: 92.0,
                mechanical_efficiency_pct: 97.0,
            }
        );
    }

    #[test]
    fn rebuilds_links_and_shaft() {
        let imp = import_with(SMALL, "essai", false).unwrap();
        let c = &imp.circuit;
        assert_eq!(c.connections.len(), 3);
        let id = |tag: &str| c.components.iter().find(|x| x.tag == tag).unwrap().id;
        assert!(c.is_connected(&PortRef::new(id("ME1"), "shaft")));
        assert!(c.is_connected(&PortRef::new(id("P1"), "shaft")));
        assert!(c.is_connected(&PortRef::new(id("P1"), "in")));
        assert!(c.is_connected(&PortRef::new(id("R1"), "port")));
        let to_cyl = c.connections.iter().find(|k| k.b.component == id("VDE3")).unwrap();
        assert_eq!(to_cyl.a, PortRef::new(id("P1"), "out"));
        assert_eq!(to_cyl.b.port, "cap");
        // (568,464) est à 1 pas de l'axe de la pompe (x = 141) : recalé dessus,
        // ainsi que le point suivant qui lui était aligné.
        assert_eq!(to_cyl.waypoints, [GridPos::new(141, 116), GridPos::new(141, 75)]);
    }

    #[test]
    fn the_flow_meter_is_put_in_line_on_the_nearest_pipe() {
        let imp = small();
        let c = &imp.circuit;
        assert!(imp.notes.iter().any(|n| n.contains("1 débitmètre")), "{:?}", imp.notes);
        let id = |tag: &str| c.components.iter().find(|x| x.tag == tag).unwrap().id;
        let meter = id("DB1");
        let into = c.connections.iter().find(|k| k.b == PortRef::new(meter, "in")).unwrap();
        assert_eq!(into.a, PortRef::new(id("P1"), "out"));
        let out = c
            .connections
            .iter()
            .find(|k| k.a == PortRef::new(meter, "out"))
            .unwrap();
        assert_eq!(out.b, PortRef::new(id("VDE3"), "cap"));
        // Le débitmètre est posé sur le tracé d'origine (axe de la pompe, x = 141).
        let ports: Vec<_> = ["in", "out"]
            .iter()
            .map(|p| hydropneu_symbols::port_world(c.component(meter).unwrap(), p).unwrap())
            .collect();
        assert!(ports.iter().all(|p| (p[0] - 141.0).abs() < 1e-3), "{ports:?}");
    }

    #[test]
    fn rejects_other_files() {
        assert_eq!(import("bonjour", "x").unwrap_err(), HplusError::NotHplus);
        let truncated = &SMALL[..SMALL.len() / 2];
        assert!(matches!(import(truncated, "x"), Err(HplusError::Syntax { .. })));
        let unknown = SMALL.replacen("\n11\r\n0\r\n(508", "\n99\r\n0\r\n(508", 1);
        assert_eq!(
            import(&unknown, "x").unwrap_err(),
            HplusError::UnknownType { line: 7, code: 99 }
        );
    }

    #[test]
    fn orientation_follows_the_original() {
        use ComponentKind as K;
        assert_eq!(orientation(K::DoubleActingCylinder, 90.0, false), (Rotation::R0, false));
        assert_eq!(
            orientation(K::DoubleActingCylinder, 270.0, false),
            (Rotation::R180, false)
        );
        assert_eq!(orientation(K::DoubleActingCylinder, 90.0, true), (Rotation::R0, true));
        // Limiteur de débit horizontal, entrée à gauche.
        assert_eq!(orientation(K::FlowRestrictor, 0.0, false), (Rotation::R270, false));
        // … retourné : entrée à droite.
        assert_eq!(orientation(K::FlowRestrictor, 0.0, true), (Rotation::R90, true));
        assert_eq!(orientation(K::FlowRestrictor, 90.0, false), (Rotation::R180, false));
        assert_eq!(orientation(K::Valve22, 270.0, false), (Rotation::R90, false));
        assert_eq!(orientation(K::Tank, 180.0, true), (Rotation::R0, false));
    }

    #[test]
    fn align_moves_the_shared_coordinate() {
        let mut w = [GridPos::new(143, 34), GridPos::new(143, 10), GridPos::new(90, 10)];
        align(&mut w, GridPos::new(140, 60));
        assert_eq!(w, [GridPos::new(140, 34), GridPos::new(140, 10), GridPos::new(90, 10)]);
        let mut w = [GridPos::new(143, 34)];
        align(&mut w, GridPos::new(91, 37));
        assert_eq!(w, [GridPos::new(143, 37)]);
        let mut w = [GridPos::new(120, 60)];
        align(&mut w, GridPos::new(91, 37));
        assert_eq!(w, [GridPos::new(120, 60)], "trop loin : inchangé");
    }

    #[test]
    fn latin1_is_decoded() {
        assert_eq!(decode(b"V\xe9rin"), "Vérin");
    }

    /// Les montages du TP, s'ils sont présents dans Source/ (non suivi).
    #[test]
    fn course_files_import_cleanly() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Source");
        let mut stack = vec![root];
        let mut seen = 0;
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                let path = e.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|x| x == "h+p") {
                    let text = decode(&std::fs::read(&path).unwrap());
                    let imp = import(&text, "tp").unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    let lost: Vec<_> = imp.notes.iter().filter(|n| n.contains("non reprise")).collect();
                    assert!(lost.is_empty(), "{}: {lost:?}", path.display());
                    assert!(
                        imp.circuit.issues().is_empty(),
                        "{}: {:?}",
                        path.display(),
                        imp.circuit.issues()
                    );
                    let unplaced: Vec<_> = imp
                        .notes
                        .iter()
                        .filter(|n| n.contains("sans conduite proche"))
                        .collect();
                    assert!(unplaced.is_empty(), "{}: {unplaced:?}", path.display());
                    // Distributeurs actionnés (case de gauche) : le moteur doit tenir.
                    let mut circuit = imp.circuit;
                    for c in &mut circuit.components {
                        c.params.set_cell(0);
                    }
                    let mut sim = hydropneu_core::sim::Simulation::new(&circuit);
                    sim.advance(&circuit, 3.0)
                        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                    let p = sim.max_pressure_bar();
                    assert!(p < 700.0, "{}: {p} bar", path.display());
                    seen += 1;
                }
            }
        }
        eprintln!("{seen} montages Hydro+Pneu importés");
    }
}
