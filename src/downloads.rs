//! What players may download without leaving the game: HD packs and maps. A
//! list on the Internet ([`Catalog`]) says what there is; whatever it names is
//! fetched, checked against its SHA-256 and put in its place, and only there:
//! nothing but pictures in `hd-packs/<pack>` and `mods/<mod>`, and maps in
//! `Maps`.
//!
//! The list is looked for at several addresses, in order: that of
//! `descargas.json` beside the game (`{"catalogo": "https://…"}`; a path there
//! names a list on this computer), those a list read before told of
//! ([`MOVED`]) and this version's own ([`LISTS`]). So it can move without a new
//! game. See `docs/descargas.md`.
use crate::{
    Result,
    bitmap::Bitmap,
    invalid,
    lang::{fill, t},
};
use rustls::ClientConfig;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

mod fetch;
pub mod update;
mod zip;
use update::{GAME, Update};
#[cfg(test)]
mod tests;

/// Where the list is, after what [`FILE`] and [`MOVED`] name.
pub const LISTS: &[&str] = &[
    "https://gitlab.com/xopiko/tzar-descargas/-/raw/main/catalogo.json",
    "https://github.com/xopito1989/retzar/releases/download/descargas/catalogo.json",
];
/// The addresses the last list gave for itself (`direcciones`).
pub const MOVED: &str = "descargas-direcciones.json";
/// The most addresses taken from a list.
const MOVED_LIMIT: usize = 8;
pub const FILE: &str = "descargas.json";
/// What has been installed from here.
pub const RECORD: &str = "descargas-instaladas.json";
/// Files on their way, kept to go on from where they stopped.
pub const PARTS: &str = "descargas-temporales";
/// The format of the list this version reads.
const FORMAT: u32 = 1;
/// The last list read, for when there is no connection.
const KEPT: &str = "descargas-catalogo.json";
const STOPPED: &str = "Descarga detenida";
/// The largest list and picture taken.
const LIST_LIMIT: u64 = 1 << 20;
const PICTURE_LIMIT: u64 = 4 << 20;
/// The most a download may unpack to.
const UNPACKED_LIMIT: u64 = 8 << 30;
/// Tries in a row that bring nothing before giving up.
const TRIES: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Graphics,
    Interface,
    Maps,
    /// Sections with nothing yet: this version cannot install them.
    Music,
    Rules,
}
impl Kind {
    pub const ALL: [Kind; 5] = [
        Kind::Graphics,
        Kind::Interface,
        Kind::Maps,
        Kind::Music,
        Kind::Rules,
    ];
    pub fn name(self) -> &'static str {
        t(match self {
            Kind::Graphics => "GRAFICA",
            Kind::Interface => "INTERFACCIA",
            Kind::Maps => "MAPPE",
            Kind::Music => "MUSICA",
            Kind::Rules => "MOD DELLE REGOLE",
        })
    }
    /// Whether `place` is one of those things of this kind go to.
    fn holds(self, place: &str) -> bool {
        match (self, place.split('/').collect::<Vec<_>>().as_slice()) {
            (Kind::Graphics, [folder, _]) => {
                [crate::hd::FOLDER, crate::mods::FOLDER].contains(folder)
            }
            (Kind::Interface, [folder, _]) => *folder == crate::mods::FOLDER,
            (Kind::Maps, [folder, map]) => *folder == "Maps" && extension(map) == "wmp",
            _ => false,
        }
    }
    fn extensions(self) -> &'static [&'static str] {
        match self {
            Kind::Graphics | Kind::Interface => &["png", "hds", "ini", "txt", "md"],
            Kind::Maps => &["wmp"],
            Kind::Music | Kind::Rules => &[],
        }
    }
}
fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .map_or_else(String::new, |e| e.to_string_lossy().to_ascii_lowercase())
}

/// A text for everybody, or one for each language: `{"es": …, "en": …}`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Words {
    One(String),
    Each(BTreeMap<String, String>),
}
impl Default for Words {
    fn default() -> Self {
        Words::One(String::new())
    }
}
impl Words {
    pub fn here(&self) -> &str {
        use crate::lang::Language::*;
        match self {
            Words::One(t) => t,
            Words::Each(all) => {
                let mine = match crate::lang::current() {
                    English => "en",
                    Italian => "it",
                    French => "fr",
                    German => "de",
                    Spanish => "es",
                    Polish => "pl",
                    Portuguese => "pt",
                    Chinese => "zh",
                };
                [mine, "en"]
                    .iter()
                    .find_map(|l| all.get(*l))
                    .or_else(|| all.values().next())
                    .map_or("", String::as_str)
            }
        }
    }
}
/// A file of the list: its address, from that of the list, and what it must be.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Part {
    pub url: String,
    pub size: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub name: Words,
    #[serde(default)]
    pub description: Words,
    #[serde(default)]
    pub author: String,
    pub version: String,
    #[serde(default)]
    pub picture: Option<Part>,
    /// ZIP files, all of them needed.
    pub files: Vec<Part>,
    /// What it puts beside the game: `hd-packs/<pack>`, `Maps/<map>.wmp`.
    pub places: Vec<String>,
}
impl Part {
    fn valid(&self) -> bool {
        self.sha256.len() == 64 && self.sha256.bytes().all(|b| b.is_ascii_hexdigit())
    }
}
impl Item {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }
    /// The HD pack it brings.
    pub fn pack(&self) -> Option<&str> {
        self.places[0].strip_prefix(crate::hd::FOLDER)?.strip_prefix('/')
    }
    /// The mod it brings.
    pub fn small_mod(&self) -> Option<&str> {
        self.places[0].strip_prefix(crate::mods::FOLDER)?.strip_prefix('/')
    }
    fn valid(&self) -> bool {
        let name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        !self.id.is_empty()
            && self.id.chars().all(name)
            && !self.files.is_empty()
            && self.files.iter().chain(&self.picture).all(Part::valid)
            && !self.places.is_empty()
            && (self.kind == Kind::Maps || self.places.len() == 1)
            && self.places.iter().all(|p| plain(p) && self.kind.holds(p))
    }
}
/// A path of folders and names that mean the same on every system and never
/// lead out of where they start.
fn plain(path: &str) -> bool {
    const DEVICES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
    path.split('/').all(|p| {
        let stem = p.split('.').next().unwrap_or("").trim_end().to_ascii_uppercase();
        !p.is_empty()
            && !p.starts_with(' ')
            && !p.ends_with(['.', ' '])
            && !p.contains(['\\', ':', '*', '?', '"', '<', '>', '|'])
            && !p.chars().any(char::is_control)
            && !DEVICES.contains(&stem.as_str())
            && !(stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")))
    })
}
/// The items of a list that this version understands: what a later one adds
/// is left out.
fn read_list(data: &[u8]) -> Result<Vec<Item>> {
    #[derive(Deserialize)]
    struct List {
        format: u32,
        items: Vec<serde_json::Value>,
    }
    let bad = || invalid(t("L'elenco dei contenuti non è leggibile"));
    let list: List = serde_json::from_slice(data).map_err(|_| bad())?;
    if list.format != FORMAT {
        return Err(invalid(t("Per questi contenuti serve una versione più nuova del gioco")));
    }
    let mut seen = BTreeSet::new();
    Ok(list
        .items
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Item>(v).ok())
        .filter(|i| i.valid() && seen.insert(i.id.clone()))
        .collect())
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Installed {
    version: String,
    places: Vec<String>,
}
type Record = BTreeMap<String, Installed>;

/// How an item stands on this computer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    #[default]
    Absent,
    /// This much of it has come already.
    Partial(u64),
    Ready,
    /// Another version is in the list.
    Outdated,
    /// It is there, but was not put from here: it is not ours to remove.
    ByHand,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    Fetching,
    Checking,
    Installing,
}
#[derive(Clone, Debug)]
pub struct Job {
    pub id: String,
    pub phase: Phase,
    pub done: u64,
    pub total: u64,
    /// Bytes each second of late.
    pub speed: u64,
}
#[derive(Clone, Debug, Default)]
pub enum Load {
    #[default]
    Waiting,
    Ready,
    Failed(String),
}
/// What the page shows.
#[derive(Clone, Default)]
pub struct State {
    pub load: Load,
    pub items: Arc<Vec<Item>>,
    pub standing: BTreeMap<String, Standing>,
    pub job: Option<Job>,
    pub waiting: VecDeque<String>,
    pub errors: BTreeMap<String, String>,
    pub pictures: BTreeMap<String, Arc<Bitmap>>,
    /// The game's own new version.
    /// The number of a newer version of the game, seen in the list.
    pub newer: Option<u32>,
    pub update: Update,
    loaded: Option<Instant>,
    busy: bool,
}
impl State {
    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn standing(&self, id: &str) -> Standing {
        self.standing.get(id).copied().unwrap_or_default()
    }
}

/// Where the list is read from.
#[derive(Clone)]
enum Source {
    Web(String, Arc<ClientConfig>),
    Disk(PathBuf),
}
/// An open file: its bytes, and where they start.
type Open = (u64, Box<dyn Read>);
impl Source {
    /// Where the list may be, the likeliest first.
    fn all(root: &Path) -> Result<Vec<Self>> {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Service {
            catalogo: String,
            /// The authority of a server without a domain of its own.
            autoridad: String,
        }
        let service = match std::fs::read(root.join(FILE)) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| invalid(format!("{FILE}: {e}")))?,
            Err(_) => Service::default(),
        };
        let own = service.catalogo.trim();
        if !own.is_empty() && !own.contains("://") {
            return Ok(vec![Self::Disk(root.join(own))]);
        }
        let pem = match service.autoridad.trim() {
            "" => None,
            file => Some(std::fs::read_to_string(root.join(file))?),
        };
        let tls = crate::net::wire::client_config(pem.as_deref())?;
        let mut lists: Vec<String> = Vec::new();
        let moved = moved_to(root);
        // A list being tried on this computer stands for the real one.
        let trial = own.starts_with("http://");
        let ours = LISTS.iter().filter(|_| !trial).map(|l| l.to_string());
        for list in [own.to_owned()].into_iter().chain(moved).chain(ours) {
            if !list.is_empty() && !lists.contains(&list) {
                lists.push(list);
            }
        }
        Ok(lists.into_iter().map(|l| Self::Web(l, tls.clone())).collect())
    }
    /// The file `to` of the list, or the list itself.
    fn open(&self, to: Option<&str>, from: u64) -> std::result::Result<Open, fetch::Failure> {
        match self {
            Self::Web(list, tls) => {
                let url = match to {
                    Some(to) => fetch::join(list, to)
                        .map_err(|e| fetch::Failure::Refused(0, e.to_string()))?,
                    None => list.clone(),
                };
                let answer = fetch::get(&url, from, tls)?;
                Ok((answer.from, Box::new(answer)))
            }
            Self::Disk(list) => {
                let path = match to {
                    Some(to) if plain(to) => list.with_file_name("").join(to),
                    Some(to) => return Err(fetch::Failure::Refused(0, to.into())),
                    None => list.clone(),
                };
                let open = || {
                    let mut f = File::open(&path)?;
                    f.seek(SeekFrom::Start(from))?;
                    std::io::Result::Ok(f)
                };
                match open() {
                    Ok(f) => Ok((from, Box::new(f))),
                    Err(e) => {
                        let told = format!("{}: {e}", path.display());
                        Err(fetch::Failure::Refused(404, told))
                    }
                }
            }
        }
    }
    /// A small file, whole.
    fn whole(&self, to: Option<&str>, limit: u64) -> Result<Vec<u8>> {
        let (_, body) = self.open(to, 0).map_err(|e| match e {
            fetch::Failure::Refused(404, _) if to.is_none() => {
                invalid(t("Il sito dei download non risponde: riprova più tardi"))
            }
            e => invalid(e.text()),
        })?;
        let mut data = Vec::new();
        body.take(limit + 1).read_to_end(&mut data)?;
        if data.len() as u64 > limit {
            return Err(bad_file());
        }
        Ok(data)
    }
}
/// The addresses of [`MOVED`].
fn moved_to(root: &Path) -> Vec<String> {
    let told = std::fs::read(root.join(MOVED)).unwrap_or_default();
    addresses(serde_json::from_slice(&told).unwrap_or_default())
}
/// Those that may be used: whole and safe.
fn addresses(told: Vec<String>) -> Vec<String> {
    let usable = |a: &String| a.len() < 500 && a.contains("://") && fetch::join(a, a).is_ok();
    told.into_iter().filter(usable).take(MOVED_LIMIT).collect()
}
fn bad_file() -> Box<dyn std::error::Error + Send + Sync> {
    invalid(t("Il file scaricato è danneggiato"))
}
fn hash(data: &mut dyn Read, beat: &mut dyn FnMut(u64) -> bool) -> Result<String> {
    let mut sum = ring::digest::Context::new(&ring::digest::SHA256);
    let mut piece = vec![0; 1 << 18];
    loop {
        let n = data.read(&mut piece)?;
        if n == 0 {
            break;
        }
        sum.update(&piece[..n]);
        if !beat(n as u64) {
            return Err(invalid(STOPPED));
        }
    }
    Ok(sum.finish().as_ref().iter().map(|b| format!("{b:02x}")).collect())
}

pub struct Downloads {
    root: PathBuf,
    /// The folder of the player's maps.
    maps: PathBuf,
    state: Mutex<State>,
    fresh: AtomicBool,
    maps_changed: AtomicBool,
    stop: AtomicBool,
}
impl Downloads {
    /// `root` holds the settings, `source` is the game's data.
    pub fn new(root: &Path, source: &Path) -> Arc<Self> {
        let beside = source.parent().filter(|_| source.is_file());
        Arc::new(Self {
            root: root.into(),
            maps: beside.unwrap_or(source).join("Maps"),
            state: Default::default(),
            fresh: Default::default(),
            maps_changed: Default::default(),
            stop: Default::default(),
        })
    }
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn state(&self) -> State {
        self.lock().clone()
    }
    fn change(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.lock());
        self.fresh.store(true, Ordering::Relaxed);
    }
    /// Whether the page has something new to show.
    pub fn fresh(&self) -> bool {
        self.fresh.swap(false, Ordering::Relaxed)
    }
    /// The folder an update could not change.
    pub fn denied(&self) -> Option<PathBuf> {
        match &self.lock().update {
            update::Update::Denied(folder) => Some(folder.clone()),
            _ => None,
        }
    }
    /// Whether an update is in place, waiting for the next start.
    pub fn updated(&self) -> bool {
        self.lock().update == update::Update::Installed
    }
    pub fn maps_changed(&self) -> bool {
        self.maps_changed.swap(false, Ordering::Relaxed)
    }

    fn place(&self, place: &str) -> PathBuf {
        match place.split_once('/') {
            Some(("Maps", map)) => self.maps.join(map),
            _ => self.root.join(place),
        }
    }
    fn part(&self, part: &Part) -> PathBuf {
        let name = format!("{}.part", part.sha256.to_ascii_lowercase());
        self.root.join(PARTS).join(name)
    }
    fn record(&self) -> Record {
        std::fs::read(self.root.join(RECORD))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default()
    }
    fn write_record(&self, record: &Record) -> Result<()> {
        crate::write_atomic(&self.root.join(RECORD), &serde_json::to_vec_pretty(record)?)
    }
    /// Looks again at what is on the disk.
    pub fn look(&self) {
        let record = self.record();
        let items = self.lock().items.clone();
        let standing = items
            .iter()
            .map(|i| {
                let there = i.places.iter().all(|p| self.place(p).exists());
                let came: u64 = i
                    .files
                    .iter()
                    .filter_map(|p| Some(std::fs::metadata(self.part(p)).ok()?.len().min(p.size)))
                    .sum();
                let s = match (there, record.get(&i.id)) {
                    (true, Some(r)) if r.version == i.version => Standing::Ready,
                    (true, Some(_)) => Standing::Outdated,
                    (true, None) => Standing::ByHand,
                    _ if came > 0 => Standing::Partial(came),
                    _ => Standing::Absent,
                };
                (i.id.clone(), s)
            })
            .collect();
        self.change(|s| s.standing = standing);
    }

    /// The list from the first address that has a good one, and that address.
    fn list(&self) -> Result<(Vec<u8>, Source)> {
        let mut first = None;
        for (n, source) in Source::all(&self.root)?.into_iter().enumerate() {
            let read = source.whole(None, LIST_LIMIT);
            match read.and_then(|data| read_list(&data).map(|_| data)) {
                Ok(data) => {
                    self.follow(&data, n == 0);
                    return Ok((data, source));
                }
                Err(e) => first = first.or(Some(e)),
            }
        }
        Err(first.unwrap_or_else(bad_file))
    }
    /// Remembers where the list says it will be. One read elsewhere because
    /// the first address failed may be old, and does not replace what is known.
    fn follow(&self, list: &[u8], first: bool) {
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Told {
            direcciones: Vec<String>,
        }
        let told: Told = serde_json::from_slice(list).unwrap_or_default();
        let new = addresses(told.direcciones);
        let known = moved_to(&self.root);
        if !new.is_empty() && new != known && (first || known.is_empty()) {
            if let Ok(text) = serde_json::to_vec_pretty(&new) {
                let _ = crate::write_atomic(&self.root.join(MOVED), &text);
            }
        }
    }

    /// Reads the list, unless it was read a moment ago.
    pub fn refresh(self: &Arc<Self>) {
        {
            let mut s = self.lock();
            let recent = |at: Instant| at.elapsed() < Duration::from_secs(300);
            let reading = s.loaded.is_some() && matches!(s.load, Load::Waiting);
            if reading || matches!(s.load, Load::Ready) && s.loaded.is_some_and(recent) {
                drop(s);
                return self.look();
            }
            s.loaded = Some(Instant::now());
            s.load = Load::Waiting;
        }
        self.fresh.store(true, Ordering::Relaxed);
        let me = self.clone();
        std::thread::spawn(move || {
            let kept = me.root.join(KEPT);
            let read = || {
                let (data, source) = me.list()?;
                let items = read_list(&data)?;
                let _ = crate::write_atomic(&kept, &data);
                Ok((items, source))
            };
            let read: Result<_> = read();
            let (items, source) = match read {
                Ok(found) => found,
                Err(e) => {
                    // What is installed can still be switched and removed.
                    let old = std::fs::read(&kept).ok().and_then(|b| read_list(&b).ok());
                    me.change(|s| {
                        s.load = Load::Failed(e.to_string());
                        if let (Some(old), true) = (old, s.items.is_empty()) {
                            s.items = Arc::new(old);
                        }
                    });
                    return me.look();
                }
            };
            me.tidy(&items);
            me.change(|s| {
                s.items = Arc::new(items.clone());
                s.load = Load::Ready;
            });
            me.look();
            for item in &items {
                let Some(p) = &item.picture else { continue };
                if me.lock().pictures.contains_key(&p.sha256) {
                    continue;
                }
                let picture = || -> Result<Bitmap> {
                    let data = source.whole(Some(&p.url), PICTURE_LIMIT)?;
                    if !hash(&mut &data[..], &mut |_| true)?.eq_ignore_ascii_case(&p.sha256) {
                        return Err(bad_file());
                    }
                    Bitmap::decode_picture(&data)
                };
                if let Ok(b) = picture() {
                    me.change(|s| {
                        s.pictures.insert(p.sha256.clone(), Arc::new(b));
                    });
                }
            }
        });
    }
    /// Parts of files no longer in the list, and what a closed game left half
    /// installed.
    fn tidy(&self, items: &[Item]) {
        if self.lock().busy {
            return;
        }
        let kept: BTreeSet<PathBuf> =
            items.iter().flat_map(|i| &i.files).map(|p| self.part(p)).collect();
        for e in std::fs::read_dir(self.root.join(PARTS)).into_iter().flatten().flatten() {
            let path = e.path();
            if extension(&path.to_string_lossy()) == "part" && !kept.contains(&path) {
                let _ = std::fs::remove_file(path);
            } else if path.is_dir() && items.iter().any(|i| Some(i.id.as_str()) == e.file_name().to_str()) {
                let _ = std::fs::remove_dir_all(path);
            }
        }
        // Goes only when empty.
        let _ = std::fs::remove_dir(self.root.join(PARTS));
    }

    /// Downloads and installs an item, after those already asked for.
    pub fn start(self: &Arc<Self>, id: &str) {
        let begin = {
            let mut s = self.lock();
            if s.item(id).is_none() && id != GAME
                || s.job.as_ref().is_some_and(|j| j.id == id)
                || s.waiting.iter().any(|w| w == id)
            {
                return;
            }
            s.errors.remove(id);
            s.waiting.push_back(id.into());
            !std::mem::replace(&mut s.busy, true)
        };
        self.fresh.store(true, Ordering::Relaxed);
        if begin {
            let me = self.clone();
            std::thread::spawn(move || me.work());
        }
    }
    /// Looks for a new version of the game and installs it.
    pub fn start_update(self: &Arc<Self>) {
        self.start(GAME);
    }
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
    /// Stops an item: what has come of it stays, to go on later.
    pub fn pause(&self, id: &str) {
        self.change(|s| {
            s.waiting.retain(|w| w != id);
            if s.job.as_ref().is_some_and(|j| j.id == id && j.phase != Phase::Installing) {
                self.stop.store(true, Ordering::Relaxed);
            }
        });
    }
    fn work(&self) {
        loop {
            let item = {
                let mut s = self.lock();
                let Some(id) = s.waiting.pop_front() else {
                    s.busy = false;
                    return;
                };
                if id == GAME {
                    s.job = Some(Job {
                        id,
                        phase: Phase::Fetching,
                        done: 0,
                        total: 0,
                        speed: 0,
                    });
                    drop(s);
                    self.stop.store(false, Ordering::Relaxed);
                    self.update();
                    self.change(|s| s.job = None);
                    continue;
                }
                let Some(item) = s.item(&id).cloned() else { continue };
                self.stop.store(false, Ordering::Relaxed);
                s.job = Some(Job {
                    id,
                    phase: Phase::Fetching,
                    done: 0,
                    total: item.size(),
                    speed: 0,
                });
                item
            };
            let done = self.obtain(&item);
            let stopped = self.stop.swap(false, Ordering::Relaxed);
            if item.kind == Kind::Maps && done.is_ok() {
                self.maps_changed.store(true, Ordering::Relaxed);
            }
            self.change(|s| {
                s.job = None;
                if let (Err(e), false) = (done, stopped) {
                    s.errors.insert(item.id.clone(), e.to_string());
                }
            });
            self.look();
        }
    }
    fn phase(&self, phase: Phase, done: u64, total: u64) {
        self.change(|s| {
            if let Some(j) = &mut s.job {
                (j.phase, j.done, j.total, j.speed) = (phase, done, total, 0);
            }
        });
    }
    /// Counts bytes for the bar; false once the player stops it.
    fn beat(&self) -> impl FnMut(u64) -> bool + '_ {
        let (mut shown, mut held) = (Instant::now(), 0);
        move |n| {
            held += n;
            let past = shown.elapsed();
            if past > Duration::from_millis(250) {
                let now = (held as f64 / past.as_secs_f64()) as u64;
                self.change(|s| {
                    if let Some(j) = &mut s.job {
                        j.done += held;
                        j.speed = if j.speed == 0 { now } else { (j.speed * 7 + now) / 8 };
                    }
                });
                (shown, held) = (Instant::now(), 0);
            }
            !self.stop.load(Ordering::Relaxed)
        }
    }
    fn obtain(&self, item: &Item) -> Result<()> {
        // Its files are beside the list, wherever that is now.
        let (_, source) = self.list()?;
        std::fs::create_dir_all(self.root.join(PARTS))?;
        let mut before = 0;
        for part in &item.files {
            self.fetch(&source, part, before, item.size())?;
            before += part.size;
        }
        self.phase(Phase::Checking, 0, item.size());
        for part in &item.files {
            self.checked(part)?;
        }
        let staging = self.root.join(PARTS).join(&item.id);
        let _ = std::fs::remove_dir_all(&staging);
        let done = self.install(item, &staging);
        let _ = std::fs::remove_dir_all(&staging);
        if done.is_ok() {
            for part in &item.files {
                let _ = std::fs::remove_file(self.part(part));
            }
            let _ = std::fs::remove_dir(self.root.join(PARTS));
        }
        done
    }
    /// One file, from where it was left; a lost connection is tried again.
    fn fetch(&self, source: &Source, part: &Part, before: u64, total: u64) -> Result<()> {
        let path = self.part(part);
        let mut out = File::options().create(true).append(true).open(&path)?;
        let mut tries = 0;
        loop {
            let mut have = out.metadata()?.len();
            if have > part.size {
                out.set_len(0)?;
                have = 0;
            }
            self.phase(Phase::Fetching, before + have, total);
            if have == part.size {
                out.sync_all()?;
                return Ok(());
            }
            let why = match source.open(Some(&part.url), have) {
                Ok((from, body)) => {
                    // The server starts again from an earlier point.
                    if from < have {
                        out.set_len(from)?;
                        self.phase(Phase::Fetching, before + from, total);
                    }
                    let start = from.min(have);
                    let mut body = body.take(part.size - start);
                    let (mut beat, mut piece) = (self.beat(), vec![0; 1 << 16]);
                    loop {
                        match body.read(&mut piece) {
                            Ok(0) => break t("Il server ha chiuso la connessione").to_owned(),
                            Ok(n) => {
                                out.write_all(&piece[..n])?;
                                if !beat(n as u64) {
                                    return Err(invalid(STOPPED));
                                }
                            }
                            Err(e) => break fill("Connessione non riuscita: {}", &[&e]),
                        }
                    }
                }
                Err(e @ fetch::Failure::Refused(code, _)) if code < 500 => {
                    return Err(invalid(e.text()));
                }
                Err(e) => e.text(),
            };
            let now = out.metadata()?.len();
            if now == part.size {
                continue;
            }
            tries = if now > have { 1 } else { tries + 1 };
            if tries >= TRIES {
                return Err(invalid(why));
            }
            for _ in 0..(5 << tries) {
                if self.stop.load(Ordering::Relaxed) {
                    return Err(invalid(STOPPED));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
    /// Looks at a whole file that has come: a wrong one is thrown away.
    fn checked(&self, part: &Part) -> Result<()> {
        let path = self.part(part);
        let found = hash(&mut File::open(&path)?, &mut self.beat())?;
        if found.eq_ignore_ascii_case(&part.sha256) {
            return Ok(());
        }
        let _ = std::fs::remove_file(&path);
        Err(bad_file())
    }
    /// Unpacks an item aside, looks at it, and only then puts it in place.
    fn install(&self, item: &Item, staging: &Path) -> Result<()> {
        let mut record = self.record();
        let ours = record.get(&item.id).map_or(&[][..], |r| &r.places).to_vec();
        for p in &item.places {
            if self.place(p).exists() && !ours.contains(p) {
                return Err(invalid(fill(
                    "«{}» esiste già e non viene da qui: spostalo o cambiagli nome",
                    &[p],
                )));
            }
        }
        let mut found = Vec::new();
        for part in &item.files {
            let zip = zip::Zip::open(&self.part(part))?;
            for e in &zip.entries {
                // The packs' ZIP files hold the game's own folder.
                let name = e.name.strip_prefix("ReTzar/").unwrap_or(&e.name).to_owned();
                let inside = item.places.iter().any(|p| {
                    name == *p
                        || item.kind != Kind::Maps
                            && name.strip_prefix(p.as_str()).is_some_and(|r| r.starts_with('/'))
                });
                if !inside
                    || !plain(&name)
                    || !item.kind.extensions().contains(&extension(&name).as_str())
                {
                    return Err(bad_file());
                }
            }
            found.push(zip);
        }
        let size: u64 = found.iter().flat_map(|z| &z.entries).map(|e| e.size).sum();
        if size > UNPACKED_LIMIT {
            return Err(bad_file());
        }
        self.phase(Phase::Installing, 0, size);
        let mut beat = self.beat();
        for zip in &mut found {
            for e in zip.entries.clone() {
                let name = e.name.strip_prefix("ReTzar/").unwrap_or(&e.name);
                let to = staging.join("new").join(name);
                std::fs::create_dir_all(to.parent().unwrap_or(staging))?;
                zip.extract(&e, &mut File::create(&to)?, &mut |n| {
                    beat(n);
                    true
                })?;
            }
        }
        for p in &item.places {
            let new = staging.join("new").join(p);
            let good = match item.kind {
                _ if p.starts_with(crate::mods::FOLDER) => new.join("mod.ini").is_file(),
                Kind::Graphics => new.join("pack.ini").is_file(),
                Kind::Interface | Kind::Music | Kind::Rules => false,
                Kind::Maps => crate::hpfs::Container::open(&new).is_ok(),
            };
            if !good {
                return Err(bad_file());
            }
        }
        // The version before goes aside, and comes back if anything fails.
        let old = staging.join("old");
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut put = || -> Result<()> {
            for (i, p) in ours.iter().enumerate() {
                let from = self.place(p);
                if from.exists() {
                    std::fs::create_dir_all(&old)?;
                    let to = old.join(i.to_string());
                    shift(&from, &to)?;
                    moved.push((to, from));
                }
            }
            for p in &item.places {
                let (from, to) = (staging.join("new").join(p), self.place(p));
                std::fs::create_dir_all(to.parent().unwrap_or(&self.root))?;
                shift(&from, &to)?;
                moved.push((from, to));
            }
            record.insert(
                item.id.clone(),
                Installed {
                    version: item.version.clone(),
                    places: item.places.clone(),
                },
            );
            self.write_record(&record)
        };
        let done = put();
        if done.is_err() {
            for (from, to) in moved.iter().rev() {
                // Those of the new version go back too: the old ones follow.
                let _ = if from.starts_with(&old) {
                    shift(from, to)
                } else {
                    shift(to, from)
                };
            }
        }
        done
    }
    /// Takes away what was installed from here.
    pub fn remove(&self, id: &str) -> Result<()> {
        let mut record = self.record();
        let Some(was) = record.get(id).cloned() else {
            return Ok(());
        };
        for p in &was.places {
            // The record is a file anybody can write.
            if !plain(p) || !Kind::ALL.iter().any(|k| k.holds(p)) {
                continue;
            }
            let path = self.place(p);
            if path.is_dir() {
                std::fs::remove_dir_all(&path)?;
            } else if path.exists() {
                std::fs::remove_file(&path)?;
            }
            if p.starts_with("Maps/") {
                self.maps_changed.store(true, Ordering::Relaxed);
            }
        }
        record.remove(id);
        self.write_record(&record)?;
        self.look();
        Ok(())
    }
}
/// Moves a file or a folder; on Windows an antivirus may hold it a moment.
fn shift(from: &Path, to: &Path) -> Result<()> {
    let mut result = Ok(());
    for wait in [0, 50, 200, 600, 1500] {
        std::thread::sleep(Duration::from_millis(wait));
        result = std::fs::rename(from, to);
        if result.is_ok() {
            return Ok(());
        }
    }
    // Another disk, where a file can only be copied.
    if from.is_file() {
        std::fs::copy(from, to)?;
        std::fs::remove_file(from)?;
        return Ok(());
    }
    Ok(result?)
}
