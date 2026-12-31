//! The page of the downloads (an addition of this version): what the list on
//! the Internet offers, by sections, and its installation
//! ([`crate::downloads`]). It has a layout only among the high-definition
//! menus (`definitive/downloads.rs`), the only ones that lead to it.
use super::{Action, Controls, Effect, Menu, Screen, Style, r};
use crate::{
    Result,
    assets::Ini,
    downloads::{Downloads, Item, Kind, Phase, Standing, State, update::Update},
    lang::{fill, t},
};
use std::{path::PathBuf, sync::Arc};

/// Rows of the list.
pub const ROWS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DownloadAction {
    Section(Kind),
    /// An item of the section, by its place.
    Pick(usize),
    /// The large button: download, stop, use, play…
    Main,
    Remove,
    /// Read the list again.
    Again,
    /// The round button: look for a new version of the game, or start it.
    Update,
}
use DownloadAction as D;

/// The sections of the page. That of the rules stays out while it has nothing.
const SECTIONS: [Kind; 4] = [Kind::Graphics, Kind::Interface, Kind::Maps, Kind::Music];

/// What the large button does now.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Next {
    Get,
    Stop,
    Wait,
    Use(bool),
    Play,
}

#[derive(Default)]
pub struct DownloadsMenu {
    service: Option<Arc<Downloads>>,
    /// The one the player chose, if any.
    chosen: Option<Kind>,
    picked: Option<String>,
    /// «ELIMINA» was pressed once: the next time it does it.
    sure: bool,
    /// The page where the player was told of the installed update: once.
    told: Option<Screen>,
    /// Whether there is a new version was looked at: once each start.
    sought: bool,
}
/// What the window says once an update is in place, or could not be put
/// `denied` there.
pub(super) fn updated_words(denied: Option<PathBuf>) -> (String, String) {
    if let Some(folder) = denied {
        return (
            t("AGGIORNAMENTO NON INSTALLATO").into(),
            fill(
                "Windows non permette di cambiare i file del gioco in {}. Chiudi le altre copie del gioco e il server. Se non basta, sposta la cartella del gioco in un altro posto, per esempio C:\\Giochi, e riprova.",
                &[&folder.display()],
            ),
        );
    }
    (
        t("AGGIORNAMENTO INSTALLATO").into(),
        t("La nuova versione è pronta. Per usarla bisogna riavviare il gioco: riavviarlo ora?").into(),
    )
}
impl DownloadsMenu {
    /// Where «later» leads back to.
    pub(super) fn told_from(&self) -> Screen {
        self.told.unwrap_or(Screen::Main)
    }
    /// Whether something changed since the last call.
    pub fn fresh(&self) -> bool {
        self.service.as_ref().is_some_and(|s| s.fresh())
    }
    pub fn state(&self) -> State {
        self.service.as_ref().map_or_else(State::default, |s| s.state())
    }
    /// The open section: at first, one that has something.
    pub fn section(&self, state: &State) -> Kind {
        let full = |k: &Kind| state.items.iter().any(|i| i.kind == *k);
        (self.chosen).unwrap_or_else(|| SECTIONS.into_iter().find(full).unwrap_or(SECTIONS[0]))
    }
    pub fn listed<'a>(&self, state: &'a State) -> Vec<&'a Item> {
        let open = self.section(state);
        state.items.iter().filter(|i| i.kind == open).collect()
    }
    pub fn picked<'a>(&self, state: &'a State) -> Option<&'a Item> {
        let listed = self.listed(state);
        (listed.iter().find(|i| Some(&i.id) == self.picked.as_ref()))
            .or_else(|| listed.first())
            .copied()
    }
}

impl Menu {
    fn downloads_service(&mut self) -> Arc<Downloads> {
        let (root, source) = (&self.root, &self.source);
        (self.downloads.service).get_or_insert_with(|| Downloads::new(root, source)).clone()
    }
    pub(super) fn open_downloads(&mut self) {
        self.downloads_service().refresh();
        self.downloads.sure = false;
    }
    /// Something changed in the downloads: the page shows it, and new maps
    /// join the list.
    pub fn follow_downloads(&mut self) {
        if matches!(self.screen, Screen::Main | Screen::Downloads) {
            self.dirty = true;
        }
        self.take_new_maps();
    }
    /// Whether to say now that the game must start again: an update ended,
    /// and the player is on a page that loses nothing. Elsewhere it waits.
    pub fn update_to_tell(&self) -> bool {
        self.downloads.told.is_none()
            && self.selection.is_none()
            && matches!(self.screen, Screen::Main | Screen::Downloads)
            && (self.downloads.service.as_ref()).is_some_and(|s| s.updated() || s.denied().is_some())
    }
    /// Looks once, in the background, whether there is a new version.
    pub fn seek_update(&mut self) {
        if self.screen == Screen::Main
            && self.shows_definitive()
            && !std::mem::replace(&mut self.downloads.sought, true)
        {
            self.downloads_service().seek_update();
        }
    }
    pub fn update_denied(&self) -> Option<PathBuf> {
        self.downloads.service.as_ref()?.denied()
    }
    pub fn tell_update(&mut self) {
        self.downloads.told = Some(self.screen);
        self.open(Screen::Updated);
    }
    pub(super) fn updated_widgets(&self, c: &mut Controls) {
        let (x, y) = self.dialog_at();
        let words = match self.update_denied() {
            Some(_) => ["RIPROVA", "CHIUDI"],
            None => ["RIAVVIA ORA", "PIÙ TARDI"],
        };
        for (at, words, action) in [
            (50, words[0], Action::Download(D::Update)),
            (261, words[1], Action::Back),
        ] {
            let style = Style::Button("D_MSGWND/BTN");
            c.add(r(x + at, y + 258, 189, 27), t(words).into(), action, style);
        }
    }
    /// The list of maps again, when some came or went. The open game and the
    /// screens about a map know theirs by its number: not while there is one.
    pub(super) fn take_new_maps(&mut self) {
        let free = self.selection.is_none()
            && matches!(self.screen, Screen::Main | Screen::Single | Screen::Downloads);
        let Some(service) = self.downloads.service.as_ref().filter(|_| free) else {
            return;
        };
        if !service.maps_changed() {
            return;
        }
        let chosen = self.catalog.missions.get(self.custom).map(|m| m.id.clone());
        match crate::scenario::ScenarioCatalog::load(&self.source) {
            Ok(catalog) => self.catalog = catalog,
            Err(e) => self.notice = e.to_string(),
        }
        self.custom = chosen
            .and_then(|id| self.catalog.missions.iter().position(|m| m.id == id))
            .unwrap_or(0);
        self.dirty = true;
    }

    /// Whether an item is in use: the HD pack chosen, or a mod switched on.
    pub fn uses(&self, item: &Item) -> bool {
        item.pack().is_some_and(|p| p == self.settings.hd_pack)
            || item.small_mod().is_some_and(|m| self.settings.mods.iter().any(|o| o == m))
    }
    fn use_item(&mut self, item: &Item, on: bool) -> Result<()> {
        if let Some(pack) = item.pack() {
            self.settings.hd_pack = if on { pack.into() } else { String::new() };
        } else if let Some(name) = item.small_mod() {
            self.settings.mods.retain(|m| m != name);
            if on {
                self.settings.mods.push(name.into());
            }
        }
        self.draft = self.settings.clone();
        self.settings.save(&self.root.join("settings.json"))
    }
    fn next(&self, state: &State, item: &Item) -> Next {
        if state.waiting.contains(&item.id) {
            return Next::Stop;
        }
        if let Some(job) = state.job.as_ref().filter(|j| j.id == item.id) {
            return if job.phase == Phase::Installing { Next::Wait } else { Next::Stop };
        }
        match state.standing(&item.id) {
            Standing::Absent | Standing::Partial(_) | Standing::Outdated => Next::Get,
            Standing::Ready | Standing::ByHand if item.kind == Kind::Maps => Next::Play,
            Standing::Ready | Standing::ByHand => Next::Use(!self.uses(item)),
        }
    }

    /// The round button of the first page.
    pub(super) fn update_widget(&self, c: &mut Controls) {
        let update = self.downloads.state().update;
        let words = match update {
            Update::Installed => "Riavvia per aggiornare",
            _ => "Cerca aggiornamenti",
        };
        c.add(
            r(590, 530, 180, 25),
            t(words).into(),
            Action::Download(D::Update),
            Style::Round,
        )
        .enabled = !matches!(update, Update::Checking | Update::Fetching);
    }
    pub(super) fn downloads_widgets(&self, locale: &Ini, c: &mut Controls) {
        let state = self.downloads.state();
        const BUTTON: Style = Style::Button("S_SINGLEPLAYER/BTN");
        for (i, k) in SECTIONS.into_iter().enumerate() {
            c.add(
                r(20 + 192 * i as i32, 20, 184, 24),
                k.name().into(),
                Action::Download(D::Section(k)),
                Style::Tab,
            )
            .checked = Some(k == self.downloads.section(&state));
        }
        let picked = self.downloads.picked(&state);
        let first = self.scroll.max(0) as usize;
        for (i, item) in (self.downloads.listed(&state).into_iter().enumerate())
            .skip(first)
            .take(ROWS)
        {
            // The page writes the row itself.
            c.add(
                r(20, 60 + 40 * (i - first) as i32, 300, 36),
                String::new(),
                Action::Download(D::Pick(i)),
                Style::Item,
            )
            .checked = Some(picked.is_some_and(|p| p.id == item.id));
        }
        c.add(
            r(20, 560, 180, 25),
            locale.label("singlescr", "back"),
            Action::Back,
            BUTTON,
        );
        if matches!(state.load, crate::downloads::Load::Failed(_)) {
            c.add(
                r(210, 560, 180, 25),
                t("RIPROVA").into(),
                Action::Download(D::Again),
                BUTTON,
            );
        }
        let Some(item) = picked else { return };
        let next = self.next(&state, item);
        if matches!(state.standing(&item.id), Standing::Ready | Standing::Outdated) {
            let words = if self.downloads.sure { "ELIMINARE?" } else { "ELIMINA" };
            c.add(
                r(400, 560, 180, 25),
                t(words).into(),
                Action::Download(D::Remove),
                BUTTON,
            )
            .enabled = !matches!(next, Next::Stop | Next::Wait);
        }
        let words = match (next, state.standing(&item.id)) {
            (Next::Get, Standing::Outdated) => "AGGIORNA",
            (Next::Get, Standing::Partial(_)) => "CONTINUA IL DOWNLOAD",
            (Next::Get, _) => "SCARICA",
            (Next::Stop, _) => "FERMA",
            (Next::Wait, _) => "INSTALLAZIONE…",
            (Next::Use(true), _) => "ATTIVA",
            (Next::Use(false), _) => "DISATTIVA",
            (Next::Play, _) => "VAI ALLA MAPPA",
        };
        c.add(
            r(590, 560, 180, 25),
            t(words).into(),
            Action::Download(D::Main),
            BUTTON,
        )
        .enabled = next != Next::Wait;
    }

    pub(super) fn download(&mut self, action: DownloadAction) -> Result<Effect> {
        if self.screen == Screen::Updated {
            if self.update_denied().is_none() {
                return Ok(Effect::StartAgain);
            }
            self.open(self.downloads.told_from());
        }
        if action == D::Update {
            let service = self.downloads_service();
            if service.updated() {
                return Ok(Effect::StartAgain);
            }
            self.downloads.told = None;
            service.start_update();
            return Ok(Effect::None);
        }
        let state = self.downloads.state();
        let sure = std::mem::take(&mut self.downloads.sure);
        let Some(service) = self.downloads.service.clone() else {
            return Ok(Effect::None);
        };
        let item = self.downloads.picked(&state).cloned();
        match action {
            D::Section(k) => {
                self.downloads.chosen = Some(k);
                self.downloads.picked = None;
                self.scroll = 0;
            }
            D::Pick(i) => {
                let listed = self.downloads.listed(&state);
                self.downloads.picked = listed.get(i).map(|i| i.id.clone());
            }
            D::Again => service.refresh(),
            D::Update => {}
            D::Remove => {
                let Some(item) = item else { return Ok(Effect::None) };
                if !sure {
                    self.downloads.sure = true;
                    return Ok(Effect::None);
                }
                if self.uses(&item) {
                    self.use_item(&item, false)?;
                }
                service.remove(&item.id)?;
                self.take_new_maps();
            }
            D::Main => {
                let Some(item) = item else { return Ok(Effect::None) };
                // The order of the list may change under it.
                self.downloads.picked = Some(item.id.clone());
                match self.next(&state, &item) {
                    Next::Get => service.start(&item.id),
                    Next::Stop => service.pause(&item.id),
                    Next::Wait => {}
                    Next::Use(on) => self.use_item(&item, on)?,
                    Next::Play => {
                        self.take_new_maps();
                        let file = item.places[0].rsplit('/').next().unwrap_or("");
                        let at = self.catalog.missions.iter().position(|m| {
                            m.file.file_name().is_some_and(|n| n.eq_ignore_ascii_case(file))
                        });
                        if let Some(i) = at {
                            self.editing = false;
                            self.open(Screen::Missions);
                            self.custom = i;
                            self.scroll = i.saturating_sub(7) as i32;
                        }
                    }
                }
            }
        }
        Ok(Effect::None)
    }
}
