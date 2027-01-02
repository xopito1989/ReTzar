//! The pictures of the windows of a game (`Interfaz DE/ventanas`): the four
//! dialogs of [`super::dialogs`], and the diplomacy, the tribute and the
//! chat, which `hud::definitive` draws.
use super::{Cache, Definitive};
use crate::{Result, bitmap::Bitmap, invalid};
use std::{collections::BTreeMap, path::Path};

const PANES: [&str; 8] = [
    "rendirse",
    "salir",
    "ganado",
    "derrotado",
    "diplomacia",
    "recursos",
    "mensaje",
    "mensaje_grande",
];
/// The buttons, the parts of the rows and the lights. Those with two states
/// hold them side by side, on and off (the help balls: on, off).
const PIECES: [&str; 29] = [
    "boton_dialogo",
    "boton_final",
    "boton_tributos",
    "boton_diplomacia",
    "boton_recursos",
    "fila_nombre",
    "fila_color",
    "raza_0",
    "raza_1",
    "raza_2",
    "ordenador",
    "cantidad_oro",
    "cantidad_piedra",
    "cantidad_comida",
    "cantidad_madera",
    "aliados",
    "neutrales",
    "enemigos",
    "vision",
    "comparte_recursos",
    "comparte_unidades",
    "a_todos",
    "a_aliados",
    "a_enemigos",
    "a_elegidos",
    "luz",
    "ayuda",
    "ayuda_diplomacia",
    "ayuda_mensaje",
];

/// The windows of a mission and the wait for the players
/// (`hud::definitive::pages`), and their buttons: a folder from before them
/// has none, and leaves the original's.
const STORY_PANES: [&str; 5] = ["misiones", "nota", "dialogo", "libro", "espera"];
const STORY_PIECES: [&str; 5] = [
    "boton_misiones",
    "flecha_izquierda",
    "flecha_derecha",
    "boton_nota",
    "boton_espera",
];

pub struct Art {
    /// The windows whole, as their files hold them.
    panes: BTreeMap<&'static str, Vec<u8>>,
    pieces: BTreeMap<&'static str, Bitmap>,
    stories: bool,
}
impl Art {
    pub(super) fn load(folder: &Path) -> Result<Self> {
        let file = |name: String| {
            let path = folder.join(name);
            std::fs::read(&path).map_err(|e| invalid(format!("{}: {e}", path.display())))
        };
        let pane = |name: &'static str| {
            let data = file(format!("{name}.jpg"))?;
            // A damaged one is known now, and not when its window opens.
            Bitmap::decode_picture(&data)?;
            Ok((name, data))
        };
        let piece = |name: &'static str| {
            let data = file(format!("{name}.png"))?;
            Ok((name, Bitmap::decode_picture(&data)?))
        };
        let mut panes: BTreeMap<_, _> = PANES.into_iter().map(pane).collect::<Result<_>>()?;
        let mut pieces: BTreeMap<_, _> = PIECES.into_iter().map(piece).collect::<Result<_>>()?;
        let more = || -> Result<(Vec<_>, Vec<_>)> {
            Ok((
                STORY_PANES.into_iter().map(pane).collect::<Result<_>>()?,
                STORY_PIECES.into_iter().map(piece).collect::<Result<_>>()?,
            ))
        };
        let more = more().ok();
        let stories = more.is_some();
        if let Some((a, b)) = more {
            panes.extend(a);
            pieces.extend(b);
        }
        Ok(Self {
            panes,
            pieces,
            stories,
        })
    }
    /// Whether the windows of a mission are here too.
    pub fn stories(&self) -> bool {
        self.stories
    }
    pub fn pane(&self, name: &str) -> Bitmap {
        Bitmap::decode_picture(&self.panes[name]).unwrap_or_else(|_| Bitmap {
            width: 1,
            height: 1,
            rgba: vec![20, 18, 16, 255],
        })
    }
    pub fn piece(&self, name: &str) -> &Bitmap {
        &self.pieces[name]
    }
}
impl Definitive {
    pub fn windows(&self) -> Option<(&Art, &Cache)> {
        self.windows.as_ref().map(|art| (art, &self.cache))
    }
}
