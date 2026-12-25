//! Charge au bout de la tige d'un vérin : effort fixe ou fonction de la
//! position.

use serde::{Deserialize, Serialize};

use crate::catalog::{ComponentKind, Params};
use crate::circuit::{Circuit, Component, ComponentId, GridPos, Rotation};

/// Effort de la charge. Positif : il s'oppose à la sortie de la tige.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "law", rename_all = "snake_case")]
pub enum LoadLaw {
    /// Masse : son poids agit selon l'orientation du vérin.
    Mass { mass_kg: f64 },
    /// Effort constant ; négatif, il tire la tige.
    Constant { force_n: f64 },
    /// F = F₀ + k · x.
    Spring { force_n: f64, stiffness_n_mm: f64 },
    /// Pièce à serrer : rien avant le contact, puis k · (x − x₀).
    Stop { position_mm: f64, stiffness_n_mm: f64 },
    /// Points [position (mm), effort (N)] reliés par des droites ; effort
    /// constant avant le premier et après le dernier.
    Curve { points: Vec<[f64; 2]> },
}

impl LoadLaw {
    /// Une loi de chaque type, réglée par défaut.
    pub fn defaults() -> [LoadLaw; 5] {
        [
            LoadLaw::Mass { mass_kg: 50.0 },
            LoadLaw::Constant { force_n: 200.0 },
            LoadLaw::Spring {
                force_n: 0.0,
                stiffness_n_mm: 2.0,
            },
            LoadLaw::Stop {
                position_mm: 50.0,
                stiffness_n_mm: 1000.0,
            },
            LoadLaw::Curve {
                points: vec![[0.0, 0.0], [50.0, 100.0], [100.0, 300.0]],
            },
        ]
    }

    pub fn label(&self) -> &'static str {
        match self {
            LoadLaw::Mass { .. } => "Masse",
            LoadLaw::Constant { .. } => "Effort constant",
            LoadLaw::Spring { .. } => "Ressort",
            LoadLaw::Stop { .. } => "Pièce à serrer",
            LoadLaw::Curve { .. } => "Courbe effort-position",
        }
    }

    pub fn mass_kg(&self) -> f64 {
        match self {
            LoadLaw::Mass { mass_kg } => mass_kg.max(0.0),
            _ => 0.0,
        }
    }

    /// Effort résistant (N), tige sortie de `x_mm` ; sans le poids.
    pub fn force_n(&self, x_mm: f64) -> f64 {
        match self {
            LoadLaw::Mass { .. } => 0.0,
            LoadLaw::Constant { force_n } => *force_n,
            LoadLaw::Spring {
                force_n,
                stiffness_n_mm,
            } => force_n + stiffness_n_mm * x_mm,
            LoadLaw::Stop {
                position_mm,
                stiffness_n_mm,
            } => stiffness_n_mm * (x_mm - position_mm).max(0.0),
            LoadLaw::Curve { points } => interpolate(points, x_mm),
        }
    }
}

/// Largeur minimale (mm) d'une marche : un effort qui saute d'un coup
/// laisserait la tige sans équilibre, et le calcul sans solution.
const STEP_MM: f64 = 0.1;

/// `points` rangés par position croissante.
fn interpolate(points: &[[f64; 2]], x: f64) -> f64 {
    let Some(([mut xa, mut fa], rest)) = points.split_first().map(|(p, r)| (*p, r)) else {
        return 0.0;
    };
    if x <= xa {
        return fa;
    }
    for &[xb, fb] in rest {
        let xb = xb.max(xa + STEP_MM);
        if x < xb {
            return fa + (fb - fa) * (x - xa) / (xb - xa);
        }
        (xa, fa) = (xb, fb);
    }
    fa
}

/// Distance entre le vérin et sa charge, dans le repère du vérin (tige vers
/// les y négatifs).
const OFFSET: i32 = 12;
/// Hauteur d'un bloc, pour en empiler deux.
const HEIGHT: i32 = 5;
/// Distance au bout de tige où un bloc s'accroche.
const REACH: i32 = 4;

fn along(rotation: Rotation, y: i32) -> GridPos {
    match rotation {
        Rotation::R0 => GridPos::new(0, y),
        Rotation::R90 => GridPos::new(-y, 0),
        Rotation::R180 => GridPos::new(0, -y),
        Rotation::R270 => GridPos::new(y, 0),
    }
}

impl Circuit {
    /// Place et orientation d'une charge au bout de la tige de `cylinder`,
    /// au-dessus de `below` autres charges.
    fn load_place(&self, cylinder: ComponentId, below: i32) -> Option<(GridPos, Rotation)> {
        let c = self.component(cylinder)?;
        if !c.kind().has_rod() {
            return None;
        }
        // La masse réglée dans le vérin est dessinée sur la tige.
        let own = if c.params.rod_mass_kg() > 0.0 { 3 } else { 0 };
        let d = along(c.rotation, -(OFFSET + own + HEIGHT * below));
        Some((GridPos::new(c.pos.x + d.x, c.pos.y + d.y), c.rotation))
    }

    /// Remet chaque charge au bout de sa tige (vérin déplacé, tourné), et
    /// libère celles dont le vérin n'existe plus.
    pub fn place_loads(&mut self) {
        let mut placed: Vec<ComponentId> = Vec::new();
        for i in 0..self.components.len() {
            let Params::Load { cylinder: Some(id), .. } = self.components[i].params else {
                continue;
            };
            let below = placed.iter().filter(|p| **p == id).count() as i32;
            let place = self.load_place(id, below);
            let c = &mut self.components[i];
            if let Some((pos, rotation)) = place {
                (c.pos, c.rotation, c.mirrored) = (pos, rotation, false);
                placed.push(id);
            } else if let Params::Load { cylinder, .. } = &mut c.params {
                *cylinder = None;
            }
        }
    }

    /// Accroche une charge au bout de tige le plus proche, ou la détache.
    pub fn attach_load(&mut self, load: ComponentId) {
        let Some(at) = self.component(load).map(|c| c.pos) else {
            return;
        };
        let on = |c: &Component, id| matches!(c.params, Params::Load { cylinder: Some(x), .. } if x == id);
        let index = self.components.iter().position(|c| c.id == load).unwrap_or(0);
        let near = self.components.iter().filter_map(|c| {
            // Déjà sur ce vérin : sa place, au-dessus de celles d'avant.
            let others = match on(&self.components[index], c.id) {
                true => &self.components[..index],
                false => &self.components[..],
            };
            let below = others.iter().filter(|o| on(o, c.id)).count() as i32;
            let (p, _) = self.load_place(c.id, below)?;
            let d = (p.x - at.x).abs().max((p.y - at.y).abs());
            (d <= REACH).then_some((d, c.id))
        });
        let found = near.min_by_key(|n| n.0).map(|n| n.1);
        if let Some(Params::Load { cylinder, .. }) = self.component_mut(load).map(|c| &mut c.params) {
            *cylinder = found;
        }
        self.place_loads();
    }

    /// Charge accrochée à une tige, qui fixe sa place et son orientation.
    pub fn is_on_a_rod(&self, id: ComponentId) -> bool {
        self.component(id)
            .is_some_and(|c| matches!(c.params, Params::Load { cylinder: Some(_), .. }))
    }

    /// Range les points des courbes par position (fichier écrit à la main).
    pub fn sort_load_curves(&mut self) {
        for c in &mut self.components {
            if let Params::Load {
                law: LoadLaw::Curve { points },
                ..
            } = &mut c.params
            {
                points.iter_mut().for_each(|p| p[0] = p[0].clamp(0.0, 3000.0));
                points.sort_by(|a, b| a[0].total_cmp(&b[0]));
            }
        }
    }

    /// Premier vérin sans charge.
    pub fn free_rod(&self) -> Option<ComponentId> {
        let taken = |id| {
            let mut all = self.components.iter();
            all.any(|c| matches!(c.params, Params::Load { cylinder: Some(x), .. } if x == id))
        };
        let mut rods = self.components.iter().filter(|c| c.kind().has_rod());
        rods.find(|c| !taken(c.id)).map(|c| c.id)
    }
}

impl ComponentKind {
    /// Vérin à tige, qui peut porter une charge.
    pub fn has_rod(self) -> bool {
        matches!(
            self,
            ComponentKind::SingleActingCylinder
                | ComponentKind::DoubleActingCylinder
                | ComponentKind::DoubleRodCylinder
                | ComponentKind::PneuSingleActingCylinder
                | ComponentKind::PneuDoubleActingCylinder
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::examples::montage1;

    fn load(law: LoadLaw) -> Params {
        Params::Load { cylinder: None, law }
    }

    #[test]
    fn forces_follow_the_position() {
        let [mass, constant, spring, stop, curve] = LoadLaw::defaults();
        assert_eq!((mass.force_n(30.0), mass.mass_kg()), (0.0, 50.0));
        assert_eq!(constant.force_n(30.0), 200.0);
        assert_eq!(spring.force_n(30.0), 60.0);
        assert_eq!((stop.force_n(49.0), stop.force_n(50.5)), (0.0, 500.0));
        let f = [-5.0, 0.0, 25.0, 50.0, 75.0, 100.0, 400.0].map(|x| curve.force_n(x));
        assert_eq!(f, [0.0, 0.0, 50.0, 100.0, 200.0, 300.0, 300.0]);
        assert_eq!(LoadLaw::Curve { points: vec![] }.force_n(3.0), 0.0);
        // Deux points à la même position : une marche étalée sur 0,1 mm.
        let step = LoadLaw::Curve {
            points: vec![[0.0, 1.0], [10.0, 1.0], [10.0, 9.0]],
        };
        assert_eq!((step.force_n(10.0), step.force_n(10.2)), (1.0, 9.0));
        assert!((step.force_n(10.05) - 5.0).abs() < 1e-6);
    }

    /// Deux charges : écarter un peu celle du bas ne la détache pas.
    #[test]
    fn stacked_loads_stay_attached() {
        let mut c = montage1();
        let cylinder = c.free_rod();
        let block = || Params::Load {
            cylinder,
            law: LoadLaw::Mass { mass_kg: 1.0 },
        };
        let ids = [c.add(block(), GridPos::new(0, 0)), c.add(block(), GridPos::new(0, 0))];
        c.place_loads();
        let places = |c: &Circuit| ids.map(|id| c.component(id).unwrap().pos);
        let rest = places(&c);
        assert_eq!(rest, [GridPos::new(0, -34), GridPos::new(0, -39)]);
        for id in ids {
            c.component_mut(id).unwrap().pos.x += 1;
            c.attach_load(id);
            assert_eq!(places(&c), rest);
        }
    }

    /// Le bloc s'accroche près d'une tige, suit le vérin, se détache.
    #[test]
    fn a_load_follows_its_cylinder() {
        let mut c = montage1();
        let cyl = c.free_rod().unwrap();
        let id = c.add(load(LoadLaw::Constant { force_n: 1.0 }), GridPos::new(2, -36));
        let on = |c: &Circuit| match c.component(id).unwrap().params {
            Params::Load { cylinder, .. } => cylinder,
            _ => None,
        };
        c.attach_load(id);
        assert_eq!(on(&c), Some(cyl));
        assert_eq!(c.component(id).unwrap().pos, GridPos::new(0, -34));
        assert_eq!(c.free_rod(), None);
        c.component_mut(cyl).unwrap().rotation = Rotation::R90;
        c.component_mut(cyl).unwrap().pos = GridPos::new(0, 0);
        c.place_loads();
        let l = c.component(id).unwrap();
        assert_eq!((l.pos, l.rotation), (GridPos::new(12, 0), Rotation::R90));
        c.component_mut(id).unwrap().pos = GridPos::new(40, 0);
        c.attach_load(id);
        assert_eq!(on(&c), None);
        c.component_mut(id).unwrap().pos = GridPos::new(12, 0);
        c.attach_load(id);
        c.remove(cyl);
        c.place_loads();
        assert_eq!(on(&c), None);
    }
}
