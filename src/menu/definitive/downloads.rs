//! The page of the downloads (`menu/downloads.rs`).
use super::{super::downloads::ROWS, *};
use crate::{
    downloads::{
        Item, Load, Phase, Standing, State,
        update::Update,
    },
    lang::fill,
    menu::DownloadAction as D,
};

const LIST: Rect = r(158, 270, 632, 636);
const STEP: i32 = LIST.h / ROWS as i32;
const SHOWN: Rect = r(916, 326, 560, 315);
/// The bar of a download, and the words under it.
const DONE: Rect = r(916, 824, 908, 18);

/// A number of bytes, in words.
pub(super) fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    let text = match mb {
        _ if bytes < 100_000 => return format!("{} KB", bytes.div_ceil(1000)),
        ..10. => format!("{mb:.1} MB"),
        ..1000. => format!("{mb:.0} MB"),
        _ => format!("{:.2} GB", mb / 1000.),
    };
    match crate::lang::current() {
        Language::English | Language::Chinese => text,
        _ => text.replace('.', ","),
    }
}
/// How an item stands, in a word or two.
fn state_words(menu: &Menu, state: &State, item: &Item) -> (String, Ink) {
    if let Some(j) = state.job.as_ref().filter(|j| j.id == item.id) {
        let part = (j.done * 100).checked_div(j.total).unwrap_or(0).min(100);
        return (format!("{part} %"), LIGHT);
    }
    if state.waiting.contains(&item.id) {
        return (t("In attesa").into(), LIGHT);
    }
    if state.errors.contains_key(&item.id) {
        return (t("Non riuscito").into(), RED);
    }
    match state.standing(&item.id) {
        Standing::Absent => (size(item.size()), SOFT),
        Standing::Partial(_) => (t("In pausa").into(), LIGHT),
        Standing::Outdated => (t("Aggiornamento disponibile").into(), LIGHT),
        _ if menu.uses(item) => (t("Attivo").into(), GREEN),
        Standing::Ready | Standing::ByHand => (t("Installato").into(), GREEN),
    }
}

/// How the search for a new version goes; nothing before the first.
pub(super) fn update_words(state: &State) -> Option<(String, Ink)> {
    Some(match &state.update {
        Update::Unknown => return None,
        Update::Checking => (t("Ricerca in corso…").into(), TEXT),
        Update::Current => (t("Hai l'ultima versione").into(), GREEN),
        Update::Installed => (t("Nuova versione installata").into(), GREEN),
        Update::Denied(_) => (t("Windows non lo permette").into(), RED),
        Update::Failed(why) => (why.clone(), RED),
        Update::Fetching => {
            let job = state.job.as_ref();
            let part = job.map_or(0, |j| (j.done * 100).checked_div(j.total).unwrap_or(0));
            (fill("Download dell'aggiornamento: {} %", &[&part.min(100)]), LIGHT)
        }
    })
}

/// Above the button, while there is a new version that was not asked for.
pub(super) fn newer_words(state: &State) -> Option<String> {
    let still = matches!(
        state.update,
        Update::Unknown | Update::Denied(_) | Update::Failed(_)
    );
    (state.newer.filter(|_| still))
        .map(|n| fill("Nuova versione disponibile: {}. Premi il pulsante per aggiornare.", &[&n]))
}

impl MenuSkin {
    pub(super) fn downloads_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("descargas", widgets);
        p.head(r(664, 54, 752, 74), t("CONTENUTI"), 38., Centre);
        let state = menu.downloads.state();
        let mut tab = 0;
        for w in &mut p.widgets {
            if let Action::Download(D::Section(_)) = w.action {
                w.rect = r(130 + 435 * tab, 172, 425, 50);
                tab += 1;
            }
        }
        p.place(r(130, 962, 340, 76), |a| *a == Action::Back);
        p.place(r(490, 962, 320, 76), |a| *a == Action::Download(D::Again));
        p.place(r(830, 962, 290, 76), |a| *a == Action::Download(D::Remove));
        p.place(r(1140, 962, 380, 76), |a| *a == Action::Download(D::Main));
        p.rows(LIST, STEP, |w| w.style == Style::Item);
        p.areas.push((ScrollTarget::List, LIST));
        let listed = menu.downloads.listed(&state);
        p.bar(
            ScrollTarget::List,
            r(LIST.x + LIST.w + 10, LIST.y, BAR, LIST.h),
            listed.len(),
            ROWS,
            menu.scroll.max(0) as usize,
        );
        let picture = |item: &Item| {
            let p = item.picture.as_ref()?;
            let b = state.pictures.get(&p.sha256)?;
            Some(View::Shown(p.sha256.clone(), b.clone()))
        };
        let first = menu.scroll.max(0) as usize;
        for (i, item) in listed.iter().skip(first).take(ROWS).enumerate() {
            let a = r(LIST.x, LIST.y + STEP * i as i32, LIST.w, STEP);
            let small = r(a.x + 14, a.y + 14, 138, 78);
            match picture(item) {
                Some(v) => p.views.push((small, v)),
                None => p.marks.push((small, Mark::Groove)),
            }
            let x = small.x + small.w + 20;
            let wide = a.x + a.w - x - 8;
            let name = r(x, a.y + 16, wide, 36);
            p.label(name, item.name.here(), 27., LIGHT, Left);
            let (words, ink) = state_words(menu, &state, item);
            let under = r(x, a.y + 54, wide, 30);
            p.label(under, item.kind.name(), 20., SOFT, Left);
            p.label(under, words, 22., ink, Right);
        }
        let Some(item) = menu.downloads.picked(&state) else {
            let (words, ink) = match &state.load {
                Load::Waiting => (t("Lettura dell'elenco…").to_owned(), SOFT),
                Load::Failed(why) => (why.clone(), RED),
                Load::Ready => (t("In questa sezione non c'è ancora niente").into(), SOFT),
            };
            p.lines(r(916, 400, 908, 180), &words, 28., 40, ink);
            return p;
        };
        p.head(r(916, 266, 908, 48), item.name.here(), 36., Left);
        match picture(item) {
            Some(v) => p.views.push((SHOWN, v)),
            None => p.marks.push((SHOWN, Mark::Groove)),
        }
        let mut y = SHOWN.y;
        for (name, value) in [
            ("Sezione", item.kind.name().to_owned()),
            ("Autore", item.author.clone()),
            ("Versione", item.version.clone()),
            ("Dimensione", size(item.size())),
        ] {
            if value.is_empty() {
                continue;
            }
            p.label(r(1506, y, 320, 28), t(name), 22., SOFT, Left);
            p.label(r(1506, y + 28, 320, 34), value, 26., TEXT, Left);
            y += 78;
        }
        p.lines(r(916, 660, 908, 150), item.description.here(), 25., 30, TEXT);

        let words = r(916, 852, 908, 60);
        let say = |p: &mut Page, text: String, ink: Ink| p.lines(words, &text, 23., 28, ink);
        let job = state.job.as_ref().filter(|j| j.id == item.id);
        let bar = |p: &mut Page, done: u64, total: u64| {
            p.marks.push((DONE, Mark::Groove));
            let part = (done as f64 / total.max(1) as f64).min(1.);
            let w = ((DONE.w - 6) as f64 * part) as i32;
            let full = r(DONE.x + 3, DONE.y + 3, w, DONE.h - 6);
            if w > 0 {
                p.marks.push((full, Mark::Fill([206, 158, 80], 0.95)));
            }
        };
        if let Some(j) = job {
            bar(&mut p, j.done, j.total);
            let [done, total] = [j.done.min(j.total), j.total].map(size);
            let text = match j.phase {
                Phase::Fetching if j.speed > 0 => {
                    fill("{} di {}  ·  {} al secondo", &[&done, &total, &size(j.speed)])
                }
                Phase::Fetching => fill("{} di {}", &[&done, &total]),
                Phase::Checking => t("Controllo dei file scaricati…").into(),
                Phase::Installing => t("Installazione in corso…").into(),
            };
            say(&mut p, text, TEXT);
        } else if let Some(e) = state.errors.get(&item.id) {
            say(&mut p, e.clone(), RED);
        } else if state.waiting.contains(&item.id) {
            say(&mut p, t("Comincia quando finiscono gli altri").into(), TEXT);
        } else {
            let standing = state.standing(&item.id);
            if let Standing::Partial(done) = standing {
                bar(&mut p, done, item.size());
            }
            let text = match standing {
                Standing::Partial(_) => t("Il download riprende da dove si era fermato"),
                Standing::Ready | Standing::ByHand if item.kind != crate::downloads::Kind::Maps => {
                    if menu.uses(item) {
                        t("Attivo: si vede dalla prossima partita che cominci")
                    } else {
                        t("Installato ma spento: attivalo per vederlo nella prossima partita")
                    }
                }
                Standing::Ready | Standing::ByHand => {
                    t("Installata: la trovi in Giocatore singolo e tra le mappe della rete")
                }
                _ => "",
            };
            if !text.is_empty() {
                say(&mut p, text.into(), SOFT);
            } else if let Load::Failed(why) = &state.load {
                say(&mut p, why.clone(), RED);
            }
        }
        p
    }
}
