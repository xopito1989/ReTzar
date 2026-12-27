//! Recorded music: the songs of the folder [`FOLDER`] beside the game take
//! the place of the original's MIDI ones. Without the folder the MIDI songs
//! play as always.
use super::Pcm;
use crate::{Result, invalid};
use std::path::{Path, PathBuf};

pub const FOLDER: &str = "Musica";
/// The song of the menus, `Menu.ogg`; the others are the games'.
const MENU: &str = "menu";

/// The files of the recorded songs, by name.
#[derive(Clone, Debug, PartialEq)]
pub struct Recordings {
    /// Never empty.
    files: Vec<PathBuf>,
}
impl Recordings {
    /// The songs beside the program or beside the game's data.
    pub fn find(source: &Path) -> Option<Self> {
        let program = std::env::current_exe().ok();
        [program.as_deref().and_then(Path::parent), Some(source)]
            .into_iter()
            .chain([source.parent()])
            .flatten()
            .find_map(|p| Self::of(&p.join(FOLDER)))
    }
    fn of(folder: &Path) -> Option<Self> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
            .ok()?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && decoder(p).is_some())
            .collect();
        files.sort();
        (!files.is_empty()).then_some(Self { files })
    }
    fn is_menu(file: &Path) -> bool {
        file.file_stem()
            .is_some_and(|n| n.eq_ignore_ascii_case(MENU))
    }
    /// The songs of the games: all but the menus', unless it is the only one.
    pub fn songs(&self) -> Vec<String> {
        let games: Vec<String> = self
            .files
            .iter()
            .filter(|f| !Self::is_menu(f))
            .map(|f| track(f))
            .collect();
        if games.is_empty() {
            self.files.iter().map(|f| track(f)).collect()
        } else {
            games
        }
    }
    /// The song of the menus: its own, or the first.
    pub fn menu(&self) -> String {
        let own = self.files.iter().find(|f| Self::is_menu(f));
        track(own.unwrap_or(&self.files[0]))
    }
    /// The file of a song by the name the others gave it.
    pub fn file(&self, name: &str) -> Option<PathBuf> {
        self.files.iter().find(|f| track(f) == name).cloned()
    }
}
fn track(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    format!("{FOLDER}/{name}")
}

fn decoder(file: &Path) -> Option<fn(&[u8]) -> Result<Pcm>> {
    let kind = file.extension()?.to_str()?.to_ascii_lowercase();
    match kind.as_str() {
        "ogg" => Some(vorbis),
        "wav" => Some(Pcm::decode),
        _ => None,
    }
}
pub fn decode(file: &Path) -> Result<Pcm> {
    let named = |e: &dyn std::fmt::Display| invalid(format!("{}: {e}", file.display()));
    let decoder = decoder(file).ok_or_else(|| named(&"unknown kind of music"))?;
    let bytes = std::fs::read(file).map_err(|e| named(&e))?;
    decoder(&bytes).map_err(|e| named(&e).into())
}
fn vorbis(bytes: &[u8]) -> Result<Pcm> {
    let mut stream = lewton::inside_ogg::OggStreamReader::new(std::io::Cursor::new(bytes))?;
    let channels = stream.ident_hdr.audio_channels as u16;
    if !(1..=2).contains(&channels) {
        return Err(invalid(format!("{channels} channels")));
    }
    let mut pcm = Pcm {
        rate: stream.ident_hdr.audio_sample_rate,
        channels,
        bits: 16,
        bytes: Vec::new(),
    };
    while let Some(samples) = stream.read_dec_packet_itl()? {
        pcm.bytes
            .extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    }
    Ok(pcm)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_has_its_own_song_and_the_games_the_others() {
        let dir = std::env::temp_dir().join(format!("retzar-music-{}", std::process::id()));
        let folder = dir.join(FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(Recordings::of(&folder), None);
        for name in ["Track 02.ogg", "Track 01.OGG", "notes.txt"] {
            std::fs::write(folder.join(name), b"").unwrap();
        }
        let r = Recordings::of(&folder).unwrap();
        assert_eq!(r.songs(), ["Musica/Track 01.OGG", "Musica/Track 02.ogg"]);
        assert_eq!(r.menu(), "Musica/Track 01.OGG");
        std::fs::write(folder.join("Menu.ogg"), b"").unwrap();
        // Beside the game's data, a folder or a file.
        for source in [dir.clone(), dir.join("ReTzar.dat")] {
            let r = Recordings::find(&source).unwrap();
            assert_eq!(r.songs().len(), 2);
            assert_eq!(r.menu(), "Musica/Menu.ogg");
            assert_eq!(r.file(&r.menu()), Some(folder.join("Menu.ogg")));
        }
        assert!(decode(&folder.join("Menu.ogg")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
