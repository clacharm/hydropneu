//! Document ouvert : circuit, vue, sélection, historique.

use egui::{Rect, Vec2};
use hydropneu_core::{Circuit, ComponentId, GridPos, PortRef};

/// Départ d'une conduite en cours de tracé.
#[derive(Clone, Debug, PartialEq)]
pub enum WireStart {
    /// Un orifice libre.
    Port(PortRef),
    /// Un point d'une conduite existante (un T y sera posé), avec les points
    /// de passage de part et d'autre.
    Pipe {
        index: usize,
        at: GridPos,
        before: Vec<GridPos>,
        after: Vec<GridPos>,
    },
}

/// Glissement en cours sur le schéma.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Drag {
    #[default]
    None,
    Pan,
    Move {
        id: ComponentId,
        start: GridPos,
        origin: [f32; 2],
        moved: bool,
    },
    /// Tracé d'une conduite : départ, point visé (repère du schéma).
    Wire {
        from: WireStart,
        to: [f32; 2],
    },
}

#[derive(Clone, Copy, Debug)]
pub struct View {
    /// Décalage du centre du schéma par rapport au centre de la zone (px).
    pub offset: Vec2,
    pub zoom: f32,
    /// Ajuster la vue à la prochaine image (la taille de la zone est connue au dessin).
    pub fit_pending: bool,
    pub canvas_rect: Rect,
}

impl Default for View {
    fn default() -> Self {
        Self {
            offset: Vec2::ZERO,
            zoom: 1.0,
            fit_pending: true,
            canvas_rect: Rect::NOTHING,
        }
    }
}

pub struct Document {
    pub circuit: Circuit,
    pub view: View,
    pub selection: Option<ComponentId>,
    /// Conduite sélectionnée (indice dans `circuit.connections`).
    pub pipe: Option<usize>,
    pub hovered: Option<ComponentId>,
    pub dirty: bool,
    /// Fichier .hpn d'où vient le document, ou où il a été enregistré.
    pub path: Option<std::path::PathBuf>,
    pub drag: Drag,
    /// Message pour la barre d'état (résultat d'un tracé de conduite…).
    pub message: Option<String>,
    /// Coulissement affiché de chaque distributeur (animé, repère local).
    pub valve_shifts: std::collections::HashMap<ComponentId, f32>,
    /// Distributeur dont un bouton-poussoir est tenu (clic maintenu) : il
    /// revient au repos au relâchement.
    pub held: Option<ComponentId>,
    /// Simulation en cours (arrêtée : rien).
    pub run: Option<crate::simulation::Run>,
    /// Mesures de la dernière simulation arrêtée, gardées pour les courbes
    /// et l'export jusqu'au prochain départ.
    pub last_recording: Option<crate::recording::Recording>,
    /// Réglages des courbes (graphes, zoom, curseurs, couleurs), gardés
    /// d'un essai à l'autre.
    pub curves: crate::curves::CurvesView,
    undo: Vec<Circuit>,
    redo: Vec<Circuit>,
}

const HISTORY: usize = 200;

impl Document {
    pub fn new(circuit: Circuit) -> Self {
        Self {
            circuit,
            view: View::default(),
            selection: None,
            pipe: None,
            hovered: None,
            dirty: false,
            path: None,
            drag: Drag::None,
            message: None,
            valve_shifts: std::collections::HashMap::new(),
            held: None,
            run: None,
            last_recording: None,
            curves: crate::curves::CurvesView::default(),
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    /// Arrête la simulation en gardant ses mesures.
    pub fn stop_run(&mut self) {
        if let Some(run) = self.run.take() {
            self.last_recording = Some(run.recording);
        }
    }

    /// Mesures à afficher : simulation en cours, sinon la dernière.
    pub fn recording(&self) -> Option<&crate::recording::Recording> {
        self.run.as_ref().map(|r| &r.recording).or(self.last_recording.as_ref())
    }

    /// Mesures à afficher et réglages des courbes, ensemble.
    pub fn curves_parts(&mut self) -> (Option<&crate::recording::Recording>, &mut crate::curves::CurvesView) {
        let rec = match &self.run {
            Some(run) => Some(&run.recording),
            None => self.last_recording.as_ref(),
        };
        (rec, &mut self.curves)
    }

    /// À appeler juste avant une modification du circuit.
    pub fn checkpoint(&mut self) {
        self.checkpoint_from(self.circuit.clone());
    }

    /// Comme [`Self::checkpoint`], avec l'état d'avant pris plus tôt dans l'image.
    pub fn checkpoint_from(&mut self, before: Circuit) {
        self.undo.push(before);
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }

    /// Retire le dernier point d'annulation si rien n'a changé depuis.
    pub fn drop_empty_checkpoint(&mut self) {
        if self.undo.last() == Some(&self.circuit) {
            self.undo.pop();
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(previous) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.circuit, previous));
            self.after_history();
        }
    }

    pub fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.circuit, next));
            self.after_history();
        }
    }

    fn after_history(&mut self) {
        self.pipe = None;
        if let Some(id) = self.selection {
            if self.circuit.component(id).is_none() {
                self.selection = None;
            }
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydropneu_core::{examples::montage1, Params};

    #[test]
    fn undo_redo() {
        let mut d = Document::new(montage1());
        let before = d.circuit.clone();
        d.checkpoint();
        d.circuit.add(Params::Tank, GridPos::new(0, 0));
        let after = d.circuit.clone();
        d.undo();
        assert_eq!(d.circuit, before);
        d.redo();
        assert_eq!(d.circuit, after);
        assert!(!d.can_redo());
    }

    #[test]
    fn undo_clears_dangling_selection() {
        let mut d = Document::new(montage1());
        d.checkpoint();
        let id = d.circuit.add(Params::Tank, GridPos::new(0, 0));
        d.selection = Some(id);
        d.undo();
        assert_eq!(d.selection, None);
    }
}
