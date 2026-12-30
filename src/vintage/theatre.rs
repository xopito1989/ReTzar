//! A demo of the original being watched: [`Player`] in a thread of its own,
//! which takes what the interface asks and leaves the last picture.
use super::{
    demo::Demo,
    engine::{Engine, Version},
    player::Player,
};
use crate::Result;
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

/// What the interface asks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    /// Times the speed it was played at; 0 stops it.
    Pace(f64),
    /// To this moment, in milliseconds.
    Seek(u64),
    /// The pointer is there, in the picture's pixels.
    Point([i32; 2]),
    /// The left button goes down or up.
    Click(bool),
    /// A key of Windows goes down or up.
    Key(u8, bool),
    /// The view is the recorder's, or free.
    Follow(bool),
}

/// What it is doing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    /// The program starts and makes the map.
    #[default]
    Loading,
    Playing,
    /// On the way to a moment asked for.
    Seeking(u64),
    /// The demo is over.
    Ended,
}

/// How the watching goes.
#[derive(Clone, Debug, Default)]
pub struct State {
    pub phase: Phase,
    /// Of the loading, in thousandths, more or less.
    pub loaded: u16,
    /// Milliseconds played.
    pub time: u64,
    pub version: Option<Version>,
    /// The game went another way than the recorded one from here on, in
    /// milliseconds, with every version there is.
    pub strayed: Option<u64>,
    /// It cannot go on.
    pub failed: Option<String>,
}
#[derive(Default)]
struct Shared {
    state: State,
    picture: Option<([u32; 2], Vec<u16>)>,
}

pub struct Theatre {
    pub demo: Demo,
    pub length: u64,
    asks: Option<Sender<Ask>>,
    shared: Arc<Mutex<Shared>>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Drop for Theatre {
    fn drop(&mut self) {
        // The thread ends when nobody can ask any more.
        self.asks = None;
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}

/// Largest demo read. The longest ones of the community have 5 MB.
const LARGEST: u64 = 256 << 20;

/// The file of a demo, and what it says.
pub fn read(path: &Path) -> Result<(Demo, Vec<u8>)> {
    if std::fs::metadata(path)?.len() > LARGEST {
        return Err("Replica danneggiata".into());
    }
    let mut data = std::fs::read(path)?;
    let demo = Demo::read(&data)?;
    // The program does not know what to do with half a step.
    data.truncate(demo.end);
    Ok((demo, data))
}

impl Theatre {
    /// Opens the demo at `path`, which is only read, with the original's
    /// program found beside the data at `source`.
    pub fn open(path: &Path, source: &Path) -> Result<Self> {
        let (demo, data) = read(path)?;
        if demo.steps.is_empty() {
            return Err("Replica danneggiata".into());
        }
        let engine = Engine::open(source)?;
        let (asks, asked) = channel();
        let shared = Arc::new(Mutex::new(Shared::default()));
        let stage = Stage {
            engine,
            data: Arc::new(data),
            demo: demo.clone(),
            asked,
            shared: shared.clone(),
            pace: 1.,
            follow: false,
            tried: Vec::new(),
        };
        let worker = std::thread::Builder::new()
            .name("Demo originale".into())
            .spawn(move || stage.run())?;
        Ok(Self {
            length: demo.duration(),
            demo,
            asks: Some(asks),
            shared,
            worker: Some(worker),
        })
    }
    pub fn ask(&self, ask: Ask) {
        if let Some(a) = &self.asks {
            let _ = a.send(ask);
        }
    }
    pub fn state(&self) -> State {
        let mut state = self.shared.lock().unwrap().state.clone();
        // It does not end by itself: something went very wrong in it.
        if state.failed.is_none() && self.worker.as_ref().is_none_or(|w| w.is_finished()) {
            state.failed = Some("…".into());
        }
        state
    }
    /// The picture, if there is one since it was last taken: its size and
    /// its pixels of 5, 6 and 5 bits.
    pub fn picture(&self) -> Option<([u32; 2], Vec<u16>)> {
        self.shared.lock().unwrap().picture.take()
    }
}

/// The time between two pictures.
const FRAME: Duration = Duration::from_millis(16);
/// The computer's share of a frame, before the picture is shown anyway.
const SLICE: Duration = Duration::from_millis(40);
/// The same on the way to another moment, where fewer pictures will do.
const STRIDE: Duration = Duration::from_millis(150);
/// Instructions the program takes to load, about: only for the bar.
const LOADING: u64 = 2_800_000_000;

struct Stage {
    engine: Engine,
    data: Arc<Vec<u8>>,
    demo: Demo,
    asked: Receiver<Ask>,
    shared: Arc<Mutex<Shared>>,
    pace: f64,
    follow: bool,
    /// The versions that strayed, and when.
    tried: Vec<(Version, u64)>,
}
/// Nobody watches any more.
struct Gone;

impl Stage {
    fn run(mut self) {
        let versions = Version::ALL
            .into_iter()
            .filter(|v| self.engine.has(*v))
            .collect();
        if let Err(why) = self.play(versions) {
            self.shared.lock().unwrap().state.failed = Some(why.to_string());
        }
    }
    fn tell(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.shared.lock().unwrap().state);
    }
    /// The demo with the first of `versions` that goes as it was recorded.
    fn play(&mut self, versions: Vec<Version>) -> Result<()> {
        let mut to = None;
        let mut left = versions.into_iter();
        let Some(mut version) = left.next() else {
            return Err(crate::invalid(super::engine::ORIGINAL));
        };
        loop {
            let Ok(player) = self.load(version)? else {
                return Ok(());
            };
            let Ok((strayed, at)) = self.watch(player, to, version)? else {
                return Ok(());
            };
            // Another version may be the one that recorded it. If none is,
            // the one that went on the longest is shown to the end.
            self.tried.push((version, strayed));
            to = Some(at);
            version = match left.next() {
                Some(next) => next,
                None => {
                    let best = self.tried.iter().max_by_key(|t| t.1).copied();
                    let Some((best, when)) = best else {
                        return Ok(());
                    };
                    self.tell(|s| s.strayed = Some(when));
                    best
                }
            };
        }
    }
    fn load(&mut self, version: Version) -> Result<std::result::Result<Player, Gone>> {
        self.tell(|s| {
            s.phase = Phase::Loading;
            s.loaded = 0;
            s.version = Some(version);
        });
        let mut player = (self.engine).player(version, self.demo.clone(), self.data.clone())?;
        while !player.load(20_000_000)? {
            let done = player.machine.cpu.regs.count * 1000 / LOADING;
            self.tell(|s| s.loaded = done.min(990) as u16);
            self.show(&player);
            // What is asked meanwhile waits, but for the pace.
            loop {
                match self.asked.try_recv() {
                    Ok(Ask::Pace(p)) => self.pace = p,
                    Ok(Ask::Follow(on)) => self.follow = on,
                    Ok(_) => {}
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(_) => return Ok(Err(Gone)),
                }
            }
        }
        player.follow(self.follow);
        Ok(Ok(player))
    }
    fn show(&self, player: &Player) {
        if let Some(picture) = player.machine.picture() {
            self.shared.lock().unwrap().picture = Some(picture);
        }
    }
    /// Shows the demo until nobody watches it, or until it strays and there
    /// is another version to try: then, when it did and where it was going.
    fn watch(
        &mut self,
        mut player: Player,
        to: Option<u64>,
        version: Version,
    ) -> Result<std::result::Result<(u64, u64), Gone>> {
        let last = self.tried.iter().any(|t| t.0 == version);
        let mut seek = to;
        // Microseconds of the demo still to be played.
        let mut owed = 0u64;
        let mut before = Instant::now();
        loop {
            loop {
                let ask = match self.asked.recv_timeout(Duration::ZERO) {
                    Ok(a) => a,
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return Ok(Err(Gone)),
                };
                match ask {
                    Ask::Pace(p) => self.pace = p.clamp(0., 64.),
                    Ask::Seek(t) => {
                        player.back(t);
                        player.follow(self.follow);
                        seek = Some(t);
                    }
                    Ask::Point(at) => player.machine.point(at),
                    Ask::Click(down) => player.machine.click(down),
                    Ask::Key(code, down) => player.machine.key(code, down),
                    Ask::Follow(on) => {
                        self.follow = on;
                        player.follow(on);
                    }
                }
            }
            let began = Instant::now();
            let passed = (began - before).min(Duration::from_millis(100));
            before = began;
            if let Some(t) = seek {
                self.tell(|s| s.phase = Phase::Seeking(t));
                while player.time() < t && !player.ended() && began.elapsed() < STRIDE {
                    let step = player.left().min((t - player.time()) * 1000);
                    player.turn(1000, step, false)?;
                }
                if player.time() >= t || player.ended() {
                    seek = None;
                    owed = 0;
                }
                before = Instant::now();
            } else {
                owed += (passed.as_micros() as f64 * self.pace) as u64;
                let mut clock = passed.as_micros() as u64;
                while owed > 0 && !player.ended() && began.elapsed() < SLICE {
                    let step = player.left().min(owed);
                    owed -= step;
                    player.turn(std::mem::take(&mut clock), step, owed == 0)?;
                    if player.left() == 0 && step == 0 {
                        break;
                    }
                }
                // A pace the computer cannot keep slows down.
                owed = owed.min(200_000);
                if player.ended() {
                    owed = 0;
                }
            }
            // The program's own interface lives on, also when the time does
            // not: this turn draws.
            player.turn(0, 0, true)?;
            self.show(&player);
            let time = player.time();
            self.tell(|s| {
                s.time = time;
                s.phase = match seek {
                    Some(t) => Phase::Seeking(t),
                    None if player.ended() => Phase::Ended,
                    None => Phase::Playing,
                };
            });
            if let Some(when) = player.strayed
                && !last
            {
                let when = self.demo.steps[..(when as usize).min(self.demo.steps.len())]
                    .iter()
                    .map(|ms| *ms as u64)
                    .sum();
                return Ok(Ok((when, seek.unwrap_or(time))));
            }
            if seek.is_none()
                && let Some(rest) = FRAME.checked_sub(began.elapsed())
            {
                std::thread::sleep(rest);
            }
        }
    }
}

/// The demos of the original in `folder`: path and what each says.
pub fn list(folder: &Path) -> Vec<(PathBuf, Arc<Card>)> {
    use std::collections::HashMap;
    type Known = HashMap<PathBuf, (u64, Option<std::time::SystemTime>, Option<Arc<Card>>)>;
    static KNOWN: Mutex<Option<Known>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap();
    let known = known.get_or_insert_with(HashMap::new);
    let mut out = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let wdm = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("wdm"));
        let Some(meta) = (wdm.then(|| path.metadata().ok()).flatten()).filter(|m| m.is_file())
        else {
            continue;
        };
        let (size, when) = (meta.len(), meta.modified().ok());
        let card = match known.get(&path) {
            Some((s, w, card)) if (*s, *w) == (size, when) => card.clone(),
            _ => {
                let card = Card::read(&path).map(Arc::new);
                known.insert(path.clone(), (size, when, card.clone()));
                card
            }
        };
        out.extend(card.map(|c| (when, path, c)));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    out.into_iter().map(|(_, p, c)| (p, c)).collect()
}

/// What the list shows of a demo of the original.
#[derive(Debug, PartialEq, Eq)]
pub struct Card {
    pub players: usize,
    pub length: u64,
    /// Why it cannot be played.
    pub refusal: Option<super::demo::Refusal>,
}
impl Card {
    /// None when the file is not one of the original's.
    fn read(path: &Path) -> Option<Self> {
        use std::io::Read;
        let mut head = [0; 4];
        std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
        if !super::demo::is(&head) {
            return None;
        }
        let data = std::fs::read(path).ok()?;
        Some(match Demo::read(&data) {
            Ok(d) => Self {
                players: d.seats.len(),
                length: d.duration(),
                refusal: None,
            },
            Err(why) => Self {
                players: 0,
                length: 0,
                refusal: Some(why),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vintage::demo::{Refusal, tests::made};

    #[test]
    fn the_list_has_every_demo_of_the_original_and_nothing_else() {
        let dir = std::env::temp_dir().join(format!("retzar-vintage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut other = made(1);
        other[4] = 1;
        let files = [
            ("a (1).wdm", made(20)),
            ("AÑO [clan] vs. otro.WDM", made(5)),
            ("other.wdm", other),
            ("nueva.wdm", b"RTZDEMO1 and more".to_vec()),
            ("notas.txt", made(5)),
        ];
        for (name, data) in &files {
            std::fs::write(dir.join(name), data).unwrap();
        }
        let mut cards: Vec<_> = list(&dir)
            .into_iter()
            .map(|(p, c)| (p.file_name().unwrap().to_str().unwrap().to_owned(), c))
            .collect();
        cards.sort_by(|a, b| a.0.cmp(&b.0));
        let names: Vec<_> = cards.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(names, ["AÑO [clan] vs. otro.WDM", "a (1).wdm", "other.wdm"]);
        assert_eq!((cards[1].1.players, cards[1].1.length), (2, 2000));
        let unknown = Some(Refusal::Unknown { net: 1, game: 0x52 });
        assert_eq!(cards[2].1.refusal, unknown);
        for (name, data) in &files {
            assert_eq!(std::fs::read(dir.join(name)).unwrap(), *data);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn until(t: &Theatre, what: &str, done: impl Fn(&State) -> bool) -> State {
        let began = Instant::now();
        loop {
            let s = t.state();
            assert_eq!(s.failed, None, "{what}");
            if done(&s) {
                return s;
            }
            assert!(began.elapsed().as_secs() < 300, "{what}: {s:?}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// `TZAR_DEMOS` is a folder of demos of the original: each is played at
    /// full speed for its first minutes, back and forward.
    #[test]
    #[ignore = "Requires ReTzar.dat (TZAR_DATA_ROOT), ReTzar-original.dat beside it and TZAR_DEMOS"]
    fn the_originals_demos_go_as_they_were_recorded() {
        let source = crate::vfs::test_root();
        let folder = PathBuf::from(std::env::var("TZAR_DEMOS").unwrap());
        let demos = list(&folder);
        assert!(!demos.is_empty());
        for (path, card) in demos {
            let name = path.display().to_string();
            if card.refusal.is_some() {
                assert!(Theatre::open(&path, source).is_err(), "{name}");
                continue;
            }
            let before = std::fs::read(&path).unwrap();
            let t = Theatre::open(&path, source).unwrap();
            let to = t.length.min(180_000);
            until(&t, &name, |s| s.phase == Phase::Playing);
            t.ask(Ask::Seek(to));
            let far = |s: &State| s.phase != Phase::Loading && s.time >= to && s.time < to + 5000;
            until(&t, &name, far);
            t.ask(Ask::Pace(0.));
            t.ask(Ask::Seek(to / 3));
            until(&t, &name, |s| s.phase == Phase::Playing && s.time < to / 2);
            // Clicks and keys move the view and change nothing of the game.
            for n in 0..40 {
                t.ask(Ask::Point([200 + n * 13, 60 + n * 11]));
                t.ask(Ask::Click(n % 2 == 0));
                t.ask(Ask::Key(0x25 + (n % 4) as u8, n % 3 == 0));
                std::thread::sleep(Duration::from_millis(30));
            }
            t.ask(Ask::Seek(to));
            let s = until(&t, &name, |s| s.phase != Phase::Loading && s.time >= to);
            println!("{name}: Tzar {}, {to} ms", s.version.unwrap().name());
            assert_eq!(s.strayed, None, "{name}");
            assert!(t.picture().is_some());
            // At its own pace, a second of the demo is a second.
            t.ask(Ask::Seek(to / 2));
            let s = until(&t, &name, |s| s.phase == Phase::Playing && s.time < to);
            t.ask(Ask::Pace(1.));
            std::thread::sleep(Duration::from_secs(4));
            let passed = t.state().time - s.time;
            assert!((3500..4500).contains(&passed), "{name}: {passed} ms");
            // A short one, to its end.
            if t.length < 1_200_000 {
                t.ask(Ask::Seek(t.length));
                let s = until(&t, &name, |s| s.phase == Phase::Ended);
                assert_eq!(s.strayed, None, "{name}");
                assert!(
                    s.time + 3000 > t.length,
                    "{name}: {} of {}",
                    s.time,
                    t.length
                );
            }
            drop(t);
            assert_eq!(std::fs::read(&path).unwrap(), before, "{name}");
        }
    }
}
