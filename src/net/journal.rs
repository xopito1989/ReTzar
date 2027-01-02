//! What a room server writes of the games played on it, as they are played:
//! when the program that is the server closes, the next one goes on with them.
//! A file for each game: first the room, its players and the game as it began;
//! then every turn handed out, before anybody gets it.
use super::{PROTOCOL, RoomGame, Seat};
use serde::{Deserialize, Serialize};
use std::{
    fs::File,
    io::{BufRead, BufReader, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// The folder of the game's own server, and that of `retzar-server`.
pub const GAME_FOLDER: &str = "servidor-en-curso";
pub const SERVER_FOLDER: &str = "retzar-server-en-curso";
/// The players try to come back for less than this: later nobody is there.
const FRESH: Duration = Duration::from_secs(20 * 60);
/// How often what was written goes to the disk itself, for a computer that
/// goes off. A program that closes loses nothing.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Serialize, Deserialize)]
pub(super) struct Player {
    pub id: u32,
    pub name: String,
    pub version: String,
    pub token: String,
    pub able: bool,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Beginning {
    pub protocol: u32,
    pub room: u32,
    pub name: String,
    pub password: String,
    pub host: u32,
    pub version: String,
    pub settings: RoomGame,
    pub seats: Vec<Seat>,
    /// The host first.
    pub players: Vec<Player>,
    pub game: serde_json::Value,
}
/// Something that changed the game on the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Note {
    Turn {
        n: u64,
        orders: Vec<(u32, serde_json::Value)>,
        /// The number of the last order taken, of who gave some.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        taken: Vec<(u32, u64)>,
    },
    /// A player left for good.
    Quit(u32),
    /// Whether the others go on without waiting for a player.
    Behind(u32, bool),
}

pub(super) struct Journal {
    path: PathBuf,
    file: Arc<File>,
}
impl Journal {
    pub fn begin(folder: &Path, beginning: &Beginning) -> crate::Result<Self> {
        std::fs::create_dir_all(folder)?;
        let path = folder.join(format!("{}.jsonl", super::pass::random(9)));
        let file = File::options().write(true).create_new(true).open(&path)?;
        let journal = Self::with(path, file);
        let mut line = serde_json::to_vec(beginning)?;
        line.push(b'\n');
        if let Err(e) = (&*journal.file).write_all(&line) {
            journal.remove();
            return Err(e.into());
        }
        Ok(journal)
    }
    fn with(path: PathBuf, file: File) -> Self {
        let file = Arc::new(file);
        let settling = Arc::downgrade(&file);
        let _ = std::thread::Builder::new()
            .name("Diario".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(SETTLE);
                    let Some(file) = settling.upgrade() else {
                        return;
                    };
                    let _ = file.sync_data();
                }
            });
        Self { path, file }
    }
    pub fn write(&self, notes: &[Note]) -> crate::Result<()> {
        let mut lines = Vec::new();
        for note in notes {
            serde_json::to_writer(&mut lines, note)?;
            lines.push(b'\n');
        }
        (&*self.file).write_all(&lines)?;
        Ok(())
    }
    /// The game is over.
    pub fn remove(self) {
        let _ = std::fs::remove_file(&self.path);
    }
    /// A game as it was left, to go on writing it.
    fn open(path: &Path) -> crate::Result<(Self, Beginning, Vec<Note>)> {
        let mut file = File::options().read(true).write(true).open(path)?;
        let mut reader = BufReader::new(&file);
        let mut line = Vec::new();
        let mut good = reader.read_until(b'\n', &mut line)? as u64;
        let beginning: Beginning = serde_json::from_slice(&line)?;
        let mut notes = Vec::new();
        loop {
            line.clear();
            let n = reader.read_until(b'\n', &mut line)?;
            // The last line may have been written only in part.
            if line.last() != Some(&b'\n') {
                break;
            }
            let Ok(note) = serde_json::from_slice(&line) else {
                break;
            };
            notes.push(note);
            good += n as u64;
        }
        drop(reader);
        file.set_len(good)?;
        file.seek(std::io::SeekFrom::Start(good))?;
        Ok((Self::with(path.to_owned(), file), beginning, notes))
    }
}

/// The files of a folder, and whether each is recent.
fn files(folder: &Path) -> Vec<(PathBuf, bool)> {
    let recent = |path: &Path| {
        let at = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
        // A clock set back is no reason to lose the game.
        Some(at.elapsed().is_ok_and(|t| t < FRESH) || at.elapsed().is_err())
    };
    (std::fs::read_dir(folder).into_iter().flatten().flatten())
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "jsonl"))
        .map(|p| (recent(&p).unwrap_or(false), p))
        .map(|(recent, p)| (p, recent))
        .collect()
}
/// Whether a server that closed left games somebody may still wait for.
pub fn waiting(folder: &Path) -> bool {
    files(folder).iter().any(|f| f.1)
}
/// The games that can go on; the files of the others are deleted.
pub(super) fn take_up(folder: &Path) -> Vec<(Journal, Beginning, Vec<Note>)> {
    let mut games = Vec::new();
    for (path, recent) in files(folder) {
        match Journal::open(&path) {
            Ok(game) if recent && game.1.protocol == PROTOCOL => games.push(game),
            _ => {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
    games
}
