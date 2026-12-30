//! The windows that ask and the end of a game: leaving, giving up, victory
//! and defeat. Each is a picture whole, with its frame, on which the game
//! writes its own texts; the places are those of the picture, in its pixels.
use super::*;

/// The colours of the texts of these pictures, from above to below.
const TITLE: Ink = Ink::Fade([250, 232, 194], [226, 188, 128]);
pub(super) const STONE: Ink = Ink::Fade([222, 192, 140], [190, 156, 108]);

/// The picture of the open window, and its place on the page.
pub(super) fn window(menu: &Menu) -> (&'static str, Rect) {
    let (name, [w, h]) = match menu.screen {
        _ if menu.asking_keys => ("salir", [1247, 799]),
        Screen::Surrender => ("rendirse", [1246, 800]),
        Screen::Quit | Screen::Updated | Screen::Resign => ("salir", [1247, 799]),
        // Who only looked on is told who won.
        _ if menu.spectated.is_some() || menu.ending.is_some_and(|e| e.0) => {
            ("ganado", [1248, 832])
        }
        _ => ("derrotado", [1252, 799]),
    };
    let wide = 1100;
    let tall = (wide * h + w / 2) / w;
    let at = r((PAGE[0] - wide) / 2, (PAGE[1] - tall) / 2, wide, tall);
    (name, at)
}
/// The size of a letter of the picture, on the page.
fn size(a: Rect, from: i32, points: f32) -> f32 {
    points * a.w as f32 / from as f32
}

impl Page {
    /// The same question without the pictures: a panel in front of the page.
    pub(super) fn ask(&mut self, title: String, body: &str) {
        let a = r(560, 420, 800, 380);
        self.panel = Some(a);
        self.head(r(a.x + 40, a.y + 40, a.w - 80, 50), title, 38., Centre);
        for (i, line) in wrap(Body, 28., body, 660.).into_iter().take(4).enumerate() {
            let at = r(a.x + 70, a.y + 120 + 36 * i as i32, a.w - 140, 36);
            self.label(at, line, 28., TEXT, Centre);
        }
        self.place(r(a.x + 70, a.y + 270, 310, 70), |a| *a != Action::Back);
        self.place(r(a.x + 420, a.y + 270, 310, 70), |a| *a == Action::Back);
    }
    /// A window that is a picture: over the game, or in front of the menu.
    fn picture(menu: &Menu, widgets: Vec<Widget>) -> (Self, Rect) {
        let (name, a) = window(menu);
        let mut p = Page::new("principal", widgets);
        if menu.over_map() {
            p.over = Some(a);
        } else {
            p.panel = Some(a);
        }
        p.window = Some(name);
        for w in &mut p.widgets {
            w.label = w.label.to_uppercase();
            w.style = Style::Button(if menu.screen == Screen::End {
                "boton_final"
            } else {
                "boton_dialogo"
            });
        }
        (p, a)
    }
}

impl MenuSkin {
    /// «RENDIRSE» and «SALIR»: the question, and yes or no.
    pub(super) fn question_page(
        &self,
        menu: &Menu,
        widgets: Vec<Widget>,
        texts: Vec<Text>,
    ) -> Page {
        let (mut p, a) = Page::picture(menu, widgets);
        let from = r(0, 0, 1247, 800);
        let at = |x, y, w, h| carried(r(x, y, w, h), from, a);
        let mut texts = texts.into_iter();
        if let Some(title) = texts.next() {
            p.head(
                at(140, 103, 966, 78),
                title.text,
                size(a, 1247, 46.),
                Centre,
            );
        }
        if let Some(body) = texts.next() {
            let points = size(a, 1247, 35.);
            let place = at(150, 230, 946, 356);
            let lines = wrap(Head, points, &body.text, place.w as f32);
            let step = (points * 1.35).round() as i32;
            let top = place.y + (place.h - step * lines.len() as i32) / 2;
            for (i, line) in lines.into_iter().enumerate() {
                let to = r(place.x, top + step * i as i32, place.w, step);
                p.head(to, line, points, Centre);
            }
        }
        p.place(at(125, 647, 475, 69), |a| *a != Action::Back);
        p.place(at(655, 647, 475, 69), |a| *a == Action::Back);
        p.notice = at(140, 540, 966, 42);
        p
    }

    /// «HAS GANADO» and «HAS SIDO DERROTADO», with the buttons in a column.
    pub(super) fn end_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let (mut p, a) = Page::picture(menu, widgets);
        let won = p.window == Some("ganado");
        let (from, first, step, high) = if won {
            (r(0, 0, 1248, 832), 259, 84, 66)
        } else {
            (r(0, 0, 1252, 799), 262, 79, 65)
        };
        let at = |x, y, w, h| carried(r(x, y, w, h), from, a);
        let points = size(a, from.w, if won { 69. } else { 62. });
        let mut texts = menu.texts(&self.locale).into_iter();
        let title = [texts.next(), texts.next()].map(|t| t.map_or(String::new(), |t| t.text));
        let whole = title.join(" ").trim().to_owned();
        let place = at(540, 110, 620, 120);
        let one = won && menu.spectated.is_none();
        if one && measure(Head, points, &whole) <= place.w as f32 {
            p.label(place, whole, points, TITLE, Centre);
            p.labels.last_mut().unwrap().face = Head;
        } else {
            for (y, line) in [97, 169].into_iter().zip(title) {
                let to = at(560, y, 580, 72);
                p.label(to, line, points, TITLE, Centre);
                p.labels.last_mut().unwrap().face = Head;
            }
        }
        // A game without statistics or replay has fewer buttons: they keep
        // to the middle, or leave the script's text the room below.
        let text = texts.next().map(|t| t.text);
        let n = p.widgets.len() as i32;
        let spare = (6 - n).max(0) * step;
        let mut y = first + if text.is_some() { 0 } else { spare / 2 };
        for w in &mut p.widgets {
            w.rect = at(587, y, 518, high);
            y += step;
        }
        if let Some(text) = text {
            let to = at(587, y, 518, first + 6 * step - y);
            let lines = wrap(Body, 24., &text, to.w as f32).len() as i32;
            let step = (to.h / lines.max(1)).clamp(20, 30);
            p.lines(to, &text, step as f32 * 0.8, step, TEXT);
        }
        p.notice = at(100, if won { 728 } else { 696 }, 410, 38);
        p
    }
}

impl Definitive {
    /// The panel of a page, or the picture that is the whole window.
    pub(super) fn pane(&self, p: &mut Painter, page: &Page, a: Rect) {
        match (page.window, &self.windows) {
            (Some(name), Some(art)) => {
                p.file(&format!("ventana {name}"), a, || art.pane(name));
            }
            _ => p.panel("panel", &self.pictures["panel"], a, EDGE),
        }
    }
}

/// The buttons of these windows, those of their pictures; whether `kind` is
/// one of theirs.
pub(super) fn draw_button(
    hd: &Definitive,
    p: &mut Painter,
    w: &Widget,
    kind: &str,
    light: Light,
) -> bool {
    let Some(art) = &hd.windows else {
        return false;
    };
    let (name, face, points) = match kind {
        "boton_dialogo" => ("boton_dialogo", Head, 0.58),
        "boton_final" => ("boton_final", Sans, 0.56),
        _ => return false,
    };
    let a = w.rect;
    p.sprite(name, art.piece(name), a, light);
    let d = 2 * i32::from(light == Light::Down);
    let side = a.h * 2 / 5;
    let at = r(a.x + side, a.y + d, a.w - 2 * side, a.h);
    let ink = match light {
        Light::Dim => FAINT,
        Light::Lit => Ink::Bright,
        _ if face == Head => Ink::Gold,
        _ => STONE,
    };
    p.text(face, a.h as f32 * points, &w.label, at, ink, Centre);
    true
}
