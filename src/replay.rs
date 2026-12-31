//! Replays of the games, the original's «demos» (an addition of this
//! version; the original's own files are played by its own program, see
//! [`crate::vintage`]). The simulation is deterministic, so a replay keeps what opens the game and the orders its
//! players gave, each with the step it was carried out at; playing it back
//! runs the game again with those orders.
//!
//! The games on random maps and those over the network record themselves;
//! missions and campaigns do not ([`Meta::kept`]). At its end, and when it
//! is left, a game is written to `Demos/tzar.wdm`, always the last one
//! recorded; copies kept under other names stay beside it.
use crate::{
    Result,
    gameplay::{self, Catalog},
    map::MapGrid,
    menu::Selection,
    net::Order,
    simulation::{Fog, Memory, NativeRng, Simulation},
    world::{GameSetup, MissionWorld, ObjectLibrary},
};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const MAGIC: &[u8; 8] = b"RTZDEMO1";
/// The folder of the replays, beside the saves, and their extension.
pub const FOLDER: &str = "Demos";
pub const EXTENSION: &str = "wdm";
/// The replay of the last game.
pub const LAST: &str = "tzar";
/// Every this many steps (20 s of the game) the replay keeps a fingerprint.
const CHECK_EVERY: u64 = 400;
/// A game left before its end is worth a replay after a minute.
const SHORT: u64 = 1200;
const MAX_META: usize = 1 << 20;
const MAX_FILE: u64 = 64 << 20;
const MAX_RAW: u64 = 512 << 20;

/// What opens the game again, and what the list of replays shows.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Meta {
    /// The version of the game, and that of its simulation
    /// ([`crate::net::PROTOCOL`]).
    pub version: String,
    pub protocol: u32,
    pub title: String,
    pub selection: Selection,
    /// Stable scenario id: the numbers of `selection` move when maps are
    /// added.
    #[serde(default)]
    pub scenario: Option<String>,
    #[serde(default)]
    pub setup: Option<GameSetup>,
    /// A network game, and the kingdom of who recorded it.
    #[serde(default)]
    pub network: bool,
    #[serde(default)]
    pub viewer: Option<u8>,
    pub speed: u8,
    /// The steps recorded.
    pub ticks: u64,
    /// The real time they took ([`Simulation::played`]).
    #[serde(default)]
    pub played_ms: Option<u64>,
}
impl Meta {
    /// Whether such a game keeps a replay: one on a random map, or over the
    /// network.
    pub fn kept(selection: &Selection, network: bool) -> bool {
        network || matches!(selection, Selection::Random { .. })
    }
    /// The length of the game, `[h:]mm:ss`.
    pub fn length(&self) -> String {
        // The replays of older versions: as if all at normal speed.
        let normal = || self.ticks * gameplay::step_real_ns(10) / 1_000_000;
        clock(Duration::from_millis(self.played_ms.unwrap_or_else(normal)))
    }
}
/// A time of a game, `[h:]mm:ss`.
pub fn clock(time: Duration) -> String {
    let s = time.as_secs();
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

/// Something that came to the simulation from outside.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Event {
    /// An order, of the kingdom that gave it in a network game.
    Order(Option<u8>, Order),
    /// The relations as the diplomacy window left them.
    Relations(Vec<u32>),
    /// The game was saved and loaded here.
    Loaded,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recording {
    pub meta: Meta,
    /// By step: carried out after it and before the next.
    pub events: Vec<(u64, Event)>,
    /// Fingerprints of the game after some steps.
    pub checks: Vec<(u64, u64)>,
}

/// Carry out an order, as the only player's or as kingdom `kingdom`'s.
#[allow(clippy::too_many_arguments)]
pub fn carry_out(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    c: &Catalog,
    kingdom: Option<u8>,
    order: &Order,
) -> std::result::Result<String, String> {
    // Nobody changes anything of a game that ended: not even who won it.
    if sim.gameplay.refined()
        && gameplay::over(sim, m)
        && !matches!(order, Order::Reply(_) | Order::Pause(_))
    {
        return Err("La partita è finita".into());
    }
    let acting = std::mem::replace(&mut m.acting, kingdom);
    let mut result = Ok(String::new());
    match order {
        Order::Request(req) => result = gameplay::issue(sim, m, g, lib, c, req),
        Order::Command(line) => {
            result = gameplay::ai::chat(sim, m, line).map(|()| String::new());
        }
        Order::Diplomacy(row) => {
            m.acting = acting;
            if let Some(k) = kingdom {
                gameplay::change_diplomacy(sim, m, k, *row);
            }
        }
        Order::Reply(choice) => {
            m.acting = acting;
            if sim.gameplay.script.modal {
                if sim.gameplay.script.conversation.is_some() {
                    gameplay::answer(sim, m, g, lib, c, *choice);
                } else {
                    gameplay::close_window(sim, m);
                }
            }
        }
        // The clock of who plays, not the simulation's: no replay has it.
        Order::Pause(_) => m.acting = acting,
        Order::Resign => {
            m.acting = acting;
            let k = kingdom.unwrap_or_else(|| m.player());
            gameplay::resign(sim, m, k);
        }
    }
    m.acting = acting;
    result
}

/// The recording of the game being played. Dropped with its game, it writes
/// what it has.
pub struct Recorder {
    recording: Recording,
    root: PathBuf,
    /// In a game of one player the interface draws its sounds and pictures
    /// from a stream of its own ([`Recorder::swap`]): how many it draws
    /// depends on the computer, and the simulation's must not.
    aux: NativeRng,
    /// The simulation ended the game.
    ended: bool,
    written: Option<u64>,
    /// A second file of its own, which no later game writes over.
    pub kept_at: Option<PathBuf>,
}
impl Recorder {
    pub fn new(root: &Path, recording: Recording) -> Self {
        Self {
            recording,
            root: root.to_owned(),
            aux: NativeRng(0x5eed),
            ended: false,
            written: None,
            kept_at: None,
        }
    }
    /// Between the interface's stream of sounds and pictures and the
    /// simulation's own: called once as the game opens, which leaves the
    /// interface's in place, then before the simulation runs and after.
    pub fn swap(&mut self, sim: &mut Simulation) {
        std::mem::swap(&mut sim.gameplay.aux_rng, &mut self.aux);
    }
    /// The recording so far and the simulation's stream, for a save.
    pub fn saved(&self) -> (Recording, NativeRng) {
        (self.recording.clone(), self.aux)
    }
    pub fn event(&mut self, sim: &Simulation, event: Event) {
        self.recording.events.push((sim.ticks, event));
    }
    pub fn order(&mut self, sim: &Simulation, kingdom: Option<u8>, order: &Order) {
        let mut order = order.clone();
        // Only the interface's marker reads it.
        if let Order::Request(req) = &mut order {
            req.point = None;
        }
        self.event(sim, Event::Order(kingdom, order));
    }
    /// The simulation, its own stream in place, ran after step `before`.
    pub fn ran(&mut self, sim: &Simulation, m: &MissionWorld, before: u64) {
        self.recording.meta.ticks = sim.ticks;
        self.recording.meta.played_ms = Some(sim.played().as_millis() as u64);
        self.ended |= sim.gameplay.script.over.is_some() || sim.gameplay.script.decided;
        let last = self.recording.checks.last().map_or(0, |c| c.0);
        if sim.ticks != before && sim.ticks >= last + CHECK_EVERY {
            self.recording
                .checks
                .push((sim.ticks, gameplay::fingerprint(sim, m)));
        }
    }
    /// Write the replay of the last game, unless it holds this one already.
    pub fn write(&mut self) -> Result<()> {
        let ticks = self.recording.meta.ticks;
        if self.written == Some(ticks) {
            return Ok(());
        }
        let bytes = encode(&self.recording)?;
        spare_original(&self.root)?;
        crate::write_atomic(&path(&self.root, LAST)?, &bytes)?;
        if let Some(own) = &self.kept_at {
            crate::write_atomic(own, &bytes)?;
        }
        self.written = Some(ticks);
        Ok(())
    }
    /// Bring the file of its own up to date while the game is played, in
    /// case the program never gets to close it.
    pub fn write_own(&self) -> Result<()> {
        match &self.kept_at {
            Some(own) if self.recording.meta.ticks >= SHORT => {
                crate::write_atomic(own, &encode(&self.recording)?)
            }
            _ => Ok(()),
        }
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        if (self.ended || self.recording.meta.ticks >= SHORT)
            && let Err(e) = self.write()
        {
            eprintln!("Replay: {e}");
        }
    }
}

/// How a call of [`Playback::advance`] left the replay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// It came to its end now.
    pub finished: bool,
    /// The game went another way than the recorded one, noticed now.
    pub strayed: bool,
}

/// What a kingdom has explored and remembers.
#[derive(Clone, Debug)]
pub struct Sight {
    pub fog: Fog,
    pub memory: BTreeMap<usize, Memory>,
}
/// What every kingdom of the replay sees, kept up from its first step on, so
/// that it can be watched as any of them at any moment.
#[derive(Clone, Debug, Default)]
pub struct Sights {
    /// All but the player of a game of one: the simulation has theirs, what
    /// the player saw, cheats included.
    others: BTreeMap<u8, Sight>,
}
impl Sights {
    /// The sights of a game about to start.
    fn new(sim: &mut Simulation, m: &mut MissionWorld) -> Self {
        let own = (!m.network).then(|| m.player());
        let mut fog = Fog::new(sim.fog.side);
        if m.game_rules.explored {
            fog.explore_all();
        }
        let others = m
            .active_kingdoms()
            .map(|(k, _)| k)
            .filter(|&k| Some(k) != own)
            .map(|k| {
                let memory = BTreeMap::new();
                (
                    k,
                    Sight {
                        fog: fog.clone(),
                        memory,
                    },
                )
            })
            .collect();
        let mut out = Self { others };
        out.look(sim, m);
        out
    }
    /// Bring the sights up to the game as it stands.
    fn look(&mut self, sim: &mut Simulation, m: &mut MissionWorld) {
        let viewer = m.viewer;
        for (&k, sight) in &mut self.others {
            std::mem::swap(&mut sim.fog, &mut sight.fog);
            std::mem::swap(&mut sim.memory, &mut sight.memory);
            m.viewer = Some(k);
            sim.look(m, None);
            sim.fog.changed.clear();
            std::mem::swap(&mut sim.fog, &mut sight.fog);
            std::mem::swap(&mut sim.memory, &mut sight.memory);
        }
        m.viewer = viewer;
    }
    /// What kingdom `k` sees; the simulation has its own sight in place.
    pub fn of(&self, sim: &Simulation, k: u8) -> Sight {
        self.others.get(&k).cloned().unwrap_or_else(|| Sight {
            fog: sim.fog.clone(),
            memory: sim.memory.clone(),
        })
    }
}

/// The whole game at a step of a replay, to come back to: running the
/// recorded orders again from here gives the same game.
struct Moment {
    sim: Simulation,
    mission: MissionWorld,
    grid: MapGrid,
    sights: Sights,
    event: usize,
    check: usize,
    strayed: bool,
}
/// The game of a replay at some step, apart from the one on the screen.
pub struct Position {
    pub sim: Simulation,
    pub mission: MissionWorld,
    pub grid: MapGrid,
}
/// The first moments are kept this many steps apart (a minute of the game);
/// with more than [`MOMENTS`] every other one goes and the step doubles.
const MOMENT_EVERY: u64 = 1200;
const MOMENTS: usize = 24;

/// A replay being watched.
#[derive(Clone)]
pub struct Playback {
    pub recording: Arc<Recording>,
    pub sights: Sights,
    event: usize,
    check: usize,
    pub finished: bool,
    strayed: bool,
    /// By step, the start of the game first.
    moments: Vec<Arc<Moment>>,
    every: u64,
}
impl Playback {
    /// `sim` and `m` are the game of the recording, just opened.
    pub fn new(recording: Recording, sim: &mut Simulation, m: &mut MissionWorld) -> Self {
        Self {
            recording: Arc::new(recording),
            sights: Sights::new(sim, m),
            event: 0,
            check: 0,
            finished: false,
            strayed: false,
            moments: Vec::new(),
            every: MOMENT_EVERY,
        }
    }
    /// Keep the game as it stands, before the orders of its step, if the
    /// last one kept is far enough behind.
    fn remember(&mut self, sim: &Simulation, m: &MissionWorld, g: &MapGrid) {
        let due = (self.moments.last()).is_none_or(|last| sim.ticks >= last.sim.ticks + self.every);
        if !due {
            return;
        }
        if self.moments.len() >= MOMENTS {
            let mut k = 0;
            self.moments.retain(|_| {
                k += 1;
                k % 2 == 1
            });
            self.every *= 2;
        }
        self.moments.push(Arc::new(Moment {
            sim: sim.clone(),
            mission: m.clone(),
            grid: g.clone(),
            sights: self.sights.clone(),
            event: self.event,
            check: self.check,
            strayed: self.strayed,
        }));
    }
    /// Go to the last moment kept at or before step `tick`. None before the
    /// replay has run at all.
    pub fn back_to(&mut self, tick: u64) -> Option<Position> {
        let moment = (self.moments.iter().rev())
            .find(|m| m.sim.ticks <= tick)?
            .clone();
        self.sights = moment.sights.clone();
        self.event = moment.event;
        self.check = moment.check;
        self.strayed = moment.strayed;
        self.finished = false;
        Some(Position {
            sim: moment.sim.clone(),
            mission: moment.mission.clone(),
            grid: moment.grid.clone(),
        })
    }
    /// Go on from the game given, which the replay runs, rather than from a
    /// moment kept.
    pub fn position(sim: &Simulation, m: &MissionWorld, g: &MapGrid) -> Position {
        Position {
            sim: sim.clone(),
            mission: m.clone(),
            grid: g.clone(),
        }
    }
    /// The last moment kept at or before step `tick`.
    pub fn kept_before(&self, tick: u64) -> Option<u64> {
        let ticks = self.moments.iter().rev().map(|m| m.sim.ticks);
        ticks.into_iter().find(|&t| t <= tick)
    }
    /// The step of the replay `share` of the way through.
    pub fn tick_at(&self, share: f64) -> u64 {
        (self.recording.meta.ticks as f64 * share.clamp(0., 1.)).round() as u64
    }
    /// How many steps `time` of the clock the players read takes, on
    /// average.
    pub fn ticks_of(&self, time: Duration) -> u64 {
        let meta = &self.recording.meta;
        let whole = (meta.played_ms).unwrap_or(meta.ticks * gameplay::step_real_ns(10) / 1_000_000);
        (time.as_millis() as u64 * meta.ticks) / whole.max(1)
    }
    /// Run the recorded orders up to step `tick`, for no longer than `limit`
    /// of real time: whether it got there.
    #[allow(clippy::too_many_arguments)]
    pub fn run_to(
        &mut self,
        tick: u64,
        position: &mut Position,
        lib: &ObjectLibrary,
        c: &Catalog,
        weather: bool,
        limit: Duration,
    ) -> bool {
        let started = std::time::Instant::now();
        let step = Duration::from_nanos(gameplay::TURN_NS);
        while position.sim.ticks < tick && !self.finished {
            if started.elapsed() > limit {
                return false;
            }
            self.advance(
                &mut position.sim,
                &mut position.mission,
                &mut position.grid,
                lib,
                c,
                step,
                weather,
                Duration::MAX,
            );
            // Nobody hears, sees nor reads what goes by.
            let sim = &mut position.sim;
            sim.sounds.clear();
            sim.flashes.clear();
            sim.bolts.clear();
            sim.gameplay.notices.clear();
            sim.gameplay.others_notices.clear();
            sim.gameplay.bulletins.clear();
            sim.gameplay.script.outbox.0.clear();
        }
        true
    }
    /// The events of the current step.
    fn events(
        &mut self,
        sim: &mut Simulation,
        m: &mut MissionWorld,
        g: &MapGrid,
        lib: &ObjectLibrary,
        c: &Catalog,
    ) {
        while let Some((_, event)) = self
            .recording
            .events
            .get(self.event)
            .filter(|e| e.0 <= sim.ticks)
        {
            match event {
                Event::Order(kingdom, order) => {
                    let _ = carry_out(sim, m, g, lib, c, *kingdom, order);
                    // Refusals were for who gave the order.
                    if kingdom.is_some() {
                        sim.gameplay.notices.clear();
                    }
                }
                Event::Relations(d) if d.len() == 64 => gameplay::set_relations(sim, m, d),
                Event::Relations(_) => {}
                Event::Loaded => m.cheats = Default::default(),
            }
            self.event += 1;
        }
    }
    /// Run the replay for `dt` of its clock, the simulation's own stream in
    /// place, for no longer than `limit` of real time.
    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        sim: &mut Simulation,
        m: &mut MissionWorld,
        g: &mut MapGrid,
        lib: &ObjectLibrary,
        c: &Catalog,
        mut dt: Duration,
        weather: bool,
        limit: Duration,
    ) -> Progress {
        let mut progress = Progress::default();
        let started = std::time::Instant::now();
        let speed = self.recording.meta.speed.min(20);
        // Pieces of half a step: none goes past one, whose events come first.
        let piece = Duration::from_nanos(
            gameplay::TURN_NS * gameplay::TURN_NS / gameplay::turn_share(speed) / 2,
        );
        while !self.finished {
            self.remember(sim, m, g);
            self.events(sim, m, g, lib, c);
            if sim.ticks >= self.recording.meta.ticks {
                self.finished = true;
                progress.finished = true;
                break;
            }
            if dt.is_zero() || started.elapsed() > limit {
                break;
            }
            let before = sim.ticks;
            let step = piece.min(dt);
            gameplay::advance_with_diplomacy(sim, m, g, lib, c, step, speed, weather, None);
            dt -= step;
            if sim.ticks == before {
                continue;
            }
            // As often as in the game: over the network at every step, in a
            // game of one with the simulation's own.
            if m.network || sim.ticks % gameplay::SIGHT_EVERY == 0 {
                self.sights.look(sim, m);
            }
            while let Some(&(tick, hash)) = self.recording.checks.get(self.check)
                && tick <= sim.ticks
            {
                if tick == sim.ticks && !self.strayed && gameplay::fingerprint(sim, m) != hash {
                    self.strayed = true;
                    progress.strayed = true;
                }
                self.check += 1;
            }
        }
        progress
    }
}

/// The file of a replay. Its name is the player's, so it keeps to what
/// every system accepts.
pub fn path(root: &Path, name: &str) -> Result<PathBuf> {
    if name.is_empty() || file_name(name) != name {
        return Err("Nome della replica non valido".into());
    }
    Ok(root.join(FOLDER).join(format!("{name}.{EXTENSION}")))
}
/// `name` without what a file name cannot have; empty when nothing is left.
pub fn file_name(name: &str) -> String {
    let kept: String = name
        .chars()
        .filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c))
        .take(64)
        .collect();
    let kept = kept.trim().trim_matches('.').trim();
    // The devices of Windows are no files.
    let stem = kept.split('.').next().unwrap_or("").trim();
    let device = stem.is_ascii()
        && (["con", "prn", "aux", "nul"].contains(&stem.to_ascii_lowercase().as_str())
            || (stem.len() == 4
                && matches!(&stem.to_ascii_lowercase()[..3], "com" | "lpt")
                && stem.as_bytes()[3].is_ascii_digit()));
    if device {
        format!("_{kept}")
    } else {
        kept.to_owned()
    }
}

/// The name proposed for the last game's replay: its map and the day it was
/// played, numbered if there is one already.
pub fn proposed_name(root: &Path) -> String {
    let last = path(root, LAST).ok();
    let title = (last.as_ref())
        .and_then(|p| std::fs::File::open(p).ok())
        .and_then(|mut f| read_meta(&mut f).ok())
        .map_or_else(String::new, |m| m.title);
    let when = last
        .and_then(|p| std::fs::metadata(p).ok()?.modified().ok())
        .unwrap_or_else(std::time::SystemTime::now);
    let when = crate::history::Moment::local(when).file_words();
    // Room for the day after a long title.
    let title: String = file_name(&title).chars().take(30).collect();
    free_name(root, &file_name(format!("{} {when}", title.trim()).trim()))
}
/// A demo of the original game under the name of [`LAST`] is not written
/// over: it gets a name of its own.
fn spare_original(root: &Path) -> Result<()> {
    let last = path(root, LAST)?;
    let mut head = [0; 4];
    let original = std::fs::File::open(&last)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok_and(|()| crate::vintage::demo::is(&head));
    if original {
        std::fs::rename(last, path(root, &free_name(root, "Tzar original"))?)?;
    }
    Ok(())
}
/// `name`, or the first of its numbers no replay has.
fn free_name(root: &Path, name: &str) -> String {
    let taken = |n: &str| path(root, n).is_ok_and(|p| p.exists());
    if !name.eq_ignore_ascii_case(LAST) && !taken(name) {
        return name.to_owned();
    }
    let short: String = name.chars().take(56).collect();
    (2..)
        .map(|n| format!("{} {n}", short.trim()))
        .find(|n| !taken(n))
        .unwrap_or_default()
}

/// Keep the last game's replay under `name`, or under the one proposed when
/// it is empty; the name it got comes back. No replay is ever written over:
/// one whose name is taken is numbered.
pub fn keep(root: &Path, name: &str) -> Result<String> {
    let mut name = file_name(name);
    if name.is_empty() {
        name = proposed_name(root);
    }
    let name = free_name(root, &name);
    let last = path(root, LAST)?;
    if !last.exists() {
        return Err("Non c'è ancora la replica di una partita".into());
    }
    let bytes = std::fs::read(last)?;
    crate::write_atomic(&path(root, &name)?, &bytes)?;
    Ok(name)
}
pub fn delete(root: &Path, name: &str) -> Result<()> {
    std::fs::remove_file(path(root, name)?)?;
    Ok(())
}
/// The replays of the folder, the newest first: their names and what they
/// hold. Other files are left out; the original's demos have a list of their
/// own ([`crate::vintage::theatre::list`]).
pub fn list(root: &Path) -> Vec<(String, Meta)> {
    let mut out: Vec<_> = std::fs::read_dir(root.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let file = entry.path();
            if !file.extension()?.to_str()?.eq_ignore_ascii_case(EXTENSION) {
                return None;
            }
            let name = file.file_stem()?.to_str()?.to_owned();
            // One whose name the game would not write cannot be opened.
            (path(root, &name).ok()? == file).then_some(())?;
            let meta = read_meta(&mut std::fs::File::open(&file).ok()?).ok()?;
            Some((entry.metadata().and_then(|m| m.modified()).ok(), name, meta))
        })
        .collect();
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    out.into_iter()
        .map(|(_, name, meta)| (name, meta))
        .collect()
}

/// The file: the mark, the length and the JSON of [`Meta`], then the whole
/// recording in compressed JSON and the checksum of all that.
pub fn encode(r: &Recording) -> Result<Vec<u8>> {
    let meta = serde_json::to_vec(&r.meta)?;
    let mut out = MAGIC.to_vec();
    out.extend((meta.len() as u32).to_le_bytes());
    out.extend(&meta);
    let mut encoder = ZlibEncoder::new(out, Compression::default());
    encoder.write_all(&serde_json::to_vec(r)?)?;
    let mut out = encoder.finish()?;
    let sum = blake3::hash(&out);
    out.extend(sum.as_bytes());
    Ok(out)
}
fn read_meta(from: &mut impl Read) -> Result<Meta> {
    let mut head = [0; 12];
    from.read_exact(&mut head)?;
    let length = u32::from_le_bytes(head[8..].try_into()?) as usize;
    if &head[..8] != MAGIC || length > MAX_META {
        return Err("Replica non riconosciuta".into());
    }
    let mut meta = vec![0; length];
    from.read_exact(&mut meta)?;
    Ok(serde_json::from_slice(&meta)?)
}
pub fn decode(bytes: &[u8]) -> Result<Recording> {
    let body = bytes.len().checked_sub(32).ok_or("Replica danneggiata")?;
    let (body, sum) = bytes.split_at(body);
    if blake3::hash(body).as_bytes() != sum {
        return Err("Replica danneggiata".into());
    }
    let mut rest = body;
    read_meta(&mut rest)?;
    let mut raw = Vec::new();
    ZlibDecoder::new(rest)
        .take(MAX_RAW + 1)
        .read_to_end(&mut raw)?;
    if raw.len() as u64 > MAX_RAW {
        return Err("Replica danneggiata".into());
    }
    Ok(serde_json::from_slice(&raw)?)
}
pub fn write(path: &Path, r: &Recording) -> Result<()> {
    crate::write_atomic(path, &encode(r)?)
}
pub fn read(root: &Path, name: &str) -> Result<Recording> {
    read_file(&path(root, name)?)
}
pub fn read_file(path: &Path) -> Result<Recording> {
    if std::fs::metadata(path)?.len() > MAX_FILE {
        return Err("Replica danneggiata".into());
    }
    decode(&std::fs::read(path)?)
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
