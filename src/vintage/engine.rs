//! The original's program and data, for [`super::player`]: the program and
//! the numbers of each version from a file beside the game's data
//! ([`ORIGINAL`]), and the pictures and texts from the data ReTzar already
//! has, which are the same ones ([`Recipe`]).
use super::{
    demo::Demo,
    machine::Files,
    player::{self, Player},
};
use crate::{
    Result,
    archive::{Archive, key},
    invalid,
    pack::{Node, Pack},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

/// What this needs and ReTzar's data has not (`retzar-tools
/// --crea-originale`). Without it, the demos of the original are listed and
/// cannot be played.
pub const ORIGINAL: &str = "ReTzar-original.dat";

/// A version of the original that recorded demos. The files do not say
/// which one made them: whoever plays them finds out ([`super::theatre`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Version {
    /// The 1.11, the last one of its authors.
    Last,
    /// The 1.13b, that players made from it.
    Revised,
}
impl Version {
    pub const ALL: [Self; 2] = [Self::Last, Self::Revised];
    pub fn name(self) -> &'static str {
        match self {
            Self::Last => "1.11",
            Self::Revised => "1.13b",
        }
    }
}

/// The archives of ReTzar's data to lend from, those of the later versions
/// first.
const LENT: [&str; 9] = [
    "v101.wdt",
    "terrains2.wdt",
    "terrains.wdt",
    "local.wdt",
    "images2.wdt",
    "images.wdt",
    "help.wdt",
    "data2.wdt",
    "data.wdt",
];

/// ReTzar's own data, to lend from.
pub struct Lender(Vec<Archive>);
impl Lender {
    pub fn new(source: &Path) -> Self {
        let open = |name: &&str| Archive::open(&source.join("Packs").join(name)).ok();
        Self(LENT.iter().filter_map(open).collect())
    }
    pub fn read(&self, name: &str) -> Option<Vec<u8>> {
        self.0.iter().find_map(|a| a.get(name).ok())
    }
}

/// How an archive of the original is put together again, byte by byte: the
/// program reads past the end of some of its files, into the next one, so
/// it has to find each where it was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recipe {
    /// Of the whole archive, unpacked.
    hash: String,
    size: usize,
    /// One after the other: how many bytes, and the file that ReTzar's data
    /// has with them. Without one, they are the next of `rest`.
    parts: Vec<(usize, Option<String>)>,
    /// The record with the bytes nobody lends.
    pub rest: u32,
}
impl Recipe {
    /// The recipe of the unpacked archive `whole`, and what it needs.
    pub fn of(whole: &[u8], lender: &Lender) -> Result<(Self, Vec<u8>)> {
        // One made by the players' tools, of another kind, is carried whole.
        let entries = Archive::from_bytes(whole).map_or_else(|_| Vec::new(), |a| a.entries);
        let mut files: Vec<_> = entries.iter().collect();
        files.sort_by_key(|e| e.offset);
        let (mut parts, mut rest, mut at) = (Vec::new(), Vec::new(), 0);
        for e in files {
            let data = whole.get(e.offset..e.offset + e.size);
            if e.offset < at || data.is_none() || lender.read(&e.name).as_deref() != data {
                continue;
            }
            if e.offset > at {
                parts.push((e.offset - at, None));
                rest.extend(&whole[at..e.offset]);
            }
            parts.push((e.size, Some(e.name.clone())));
            at = e.offset + e.size;
        }
        parts.push((whole.len() - at, None));
        rest.extend(&whole[at..]);
        let hash = blake3::hash(whole).to_hex().to_string();
        let size = whole.len();
        Ok((
            Self {
                hash,
                size,
                parts,
                rest: 0,
            },
            rest,
        ))
    }
    /// The archive again, or an error if the data lent is not the same.
    pub fn make(&self, rest: &[u8], lender: &Lender) -> Result<Vec<u8>> {
        let wrong = || invalid(ORIGINAL);
        let mut whole = vec![0; self.size];
        // Each part with its place, to read them in many threads.
        let (mut todo, mut left, mut own) = (Vec::new(), &mut whole[..], rest);
        for (len, name) in &self.parts {
            let (part, after) = left.split_at_mut_checked(*len).ok_or_else(wrong)?;
            left = after;
            match name {
                Some(name) => todo.push((part, name)),
                None => {
                    let (bytes, after) = own.split_at_checked(*len).ok_or_else(wrong)?;
                    part.copy_from_slice(bytes);
                    own = after;
                }
            }
        }
        let todo = Mutex::new(todo.into_iter());
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| {
                    loop {
                        let Some((part, name)) = todo.lock().unwrap().next() else {
                            break;
                        };
                        // What is missing shows in the fingerprint.
                        if let Some(data) = lender.read(name).filter(|d| d.len() == part.len()) {
                            part.copy_from_slice(&data);
                        }
                    }
                });
            }
        });
        if blake3::hash(&whole).to_hex().as_str() != self.hash {
            return Err(wrong());
        }
        Ok(whole)
    }
}
/// In [`ORIGINAL`], beside the program of each version (`1.11/Tzar.exe`):
/// the recipes of its archives, by their names, in JSON.
pub const RECIPES: &str = "Packs.json";

/// Everything needed to play demos, once it was found.
pub struct Engine {
    pack: Pack,
    lender: Lender,
    /// The archives already made, by their fingerprints.
    made: Mutex<HashMap<String, Arc<Vec<u8>>>>,
}
impl Engine {
    /// Where [`ORIGINAL`] is: beside ReTzar's data at `source`, or beside
    /// the program.
    pub fn find(source: &Path) -> Option<PathBuf> {
        let beside = if source.is_dir() {
            Some(source)
        } else {
            source.parent()
        };
        let exe = std::env::current_exe().ok();
        [beside, exe.as_deref().and_then(Path::parent)]
            .into_iter()
            .flatten()
            .map(|dir| dir.join(ORIGINAL))
            .find(|p| p.is_file())
    }
    pub fn open(source: &Path) -> Result<Self> {
        let path = Self::find(source).ok_or_else(|| {
            invalid(crate::lang::fill(
                "Per vedere le demo dello Tzar originale manca il file {}, accanto a ReTzar.dat",
                &[&ORIGINAL],
            ))
        })?;
        Ok(Self {
            pack: Pack::open(&path)?,
            lender: Lender::new(source),
            made: Mutex::default(),
        })
    }
    fn file(&self, version: Version, name: &str) -> Option<u32> {
        match self.pack.node(&format!("{}/{name}", version.name()))? {
            Node::File(id) => Some(*id),
            _ => None,
        }
    }
    pub fn has(&self, version: Version) -> bool {
        self.file(version, "Tzar.exe").is_some()
    }
    /// `version` of the program, ready to load `demo`, whose file is `data`.
    pub fn player(&self, version: Version, demo: Demo, data: Arc<Vec<u8>>) -> Result<Player> {
        let missing = || invalid(format!("{ORIGINAL}: {}", version.name()));
        let read = |name| {
            let id = self.file(version, name).ok_or_else(missing)?;
            self.pack.record(id)
        };
        let recipes: BTreeMap<String, Recipe> = serde_json::from_slice(&read(RECIPES)?)?;
        let ini = SETTINGS.replace('\n', "\r\n").into_bytes();
        let mut files =
            HashMap::from([(key(player::DEMO), data), (key("TZAR.INI"), Arc::new(ini))]);
        for (name, recipe) in recipes {
            let made = self.made.lock().unwrap().get(&recipe.hash).cloned();
            let archive = match made {
                Some(a) => a,
                None => {
                    let rest = self.pack.record(recipe.rest)?;
                    let a = Arc::new(recipe.make(&rest, &self.lender)?);
                    self.made.lock().unwrap().insert(recipe.hash, a.clone());
                    a
                }
            };
            files.insert(key(&format!("Packs/{name}")), archive);
        }
        // The texts of ReTzar's data, in its language: the program takes a
        // file of a folder before that of an archive.
        for name in TEXTS {
            if let Some(text) = self.lender.read(name) {
                files.insert(key(name), Arc::new(text));
            }
        }
        Ok(Player::new(
            &read("Tzar.exe")?,
            Arc::new(Shelf(files)),
            demo,
        )?)
    }
}
/// The texts the program shows, and the letters they need.
const TEXTS: [&str; 10] = [
    "LOCAL/STRINGS.INI",
    "LOCAL/HELP.INI",
    "LOCAL/CREDITS.TXT",
    "LOCAL/FONTS/ARIAL10_AA.FNT",
    "LOCAL/FONTS/ARIAL12B_AA.FNT",
    "LOCAL/FONTS/ARIAL14B_AA.FNT",
    "LOCAL/FONTS/AV10.FNT",
    "LOCAL/FONTS/CGB_22B.FNT",
    "LOCAL/FONTS/FIXSHAD.FNT",
    "LOCAL/FONTS/SMALL.FNT",
];

/// The settings the program finds, that would stop to ask for them
/// otherwise: no sound device, and the largest view it has.
const SETTINGS: &str = "\
[DEFAULTS]
HWCURSOR=0
USERNAME=ReTzar
SCROLLSPEED=3
WATERFPS=4
WEATHER=0
DAYNIGHT=0
LAYOUT=LAYOUT1024L
LANGUAGE=0
LANGPROMPT=0
GAMENAME=Tzar
COLOR=0

[SOUND]
SOUND=0
MUSIC=0
CURRENTMUSICVOLUME=0
SOUNDVOLUME=0
PLAYUNITSOUNDS=0
PLAYBUILDINGSOUNDS=0
PLAYNATURESOUNDS=0
CDAUDIO=0
USEDIRECTSOUND=0
USE3DMIXER=0
EAX=0
HARDWAREMIXING=0
SPEAKERCONFIG_FOR_3DMIXER=3
SOUNDDEVICE=-1
SOUNDDEVICEDX=-1
SOUNDDEVICEMIDI=-1
SOUNDDEVICENUMBER=0
SOUNDDEVICEDXNUMBER=0
SOUNDDEVICEMIDINUMBER=0
MAXMUSICVOLUME=65535
MINMUSICVOLUME=0
MUSICVOLUMECAPABLE=0
MIXERCHANNELS=0
SWAPSPEAKERS=0
COMPMODE=1
CPUSPEED=3000

[VIDEO]
BUFFER_IN_VIDEO_MEMORY=0
DIRECTXDEVICE=-1
DIRECTDRAW_DEVICESNUMBER=2

[SETUP]
DONESETUP=1
";

/// The disk the program sees. It can write nothing: what it writes stays
/// in the machine's memory.
struct Shelf(HashMap<String, Arc<Vec<u8>>>);
impl Files for Shelf {
    fn read(&self, name: &str) -> Option<Arc<Vec<u8>>> {
        self.0.get(&key(name)).cloned()
    }
    fn list(&self, folder: &str) -> Vec<(String, bool, u32)> {
        let folder = key(folder);
        let mut out = BTreeMap::new();
        for (name, data) in &self.0 {
            let rest = if folder.is_empty() {
                Some(name.as_str())
            } else {
                name.strip_prefix(&folder).and_then(|r| r.strip_prefix('/'))
            };
            match rest.map(|r| (r, r.split_once('/'))) {
                Some((_, Some((inner, _)))) => out.insert(inner.to_owned(), (true, 0)),
                Some((file, None)) => out.insert(file.to_owned(), (false, data.len() as u32)),
                None => None,
            };
        }
        out.into_iter().map(|(n, (d, s))| (n, d, s)).collect()
    }
}
