//! `retzar.log`, next to the settings: what the game was doing, written
//! through to the disk line by line, so that it can be read even after the
//! whole computer froze. On Linux a watch also closes the game before it
//! takes the last of the computer's memory.
use bevy::{prelude::*, render::renderer::RenderAdapterInfo};
use std::{
    fs::File,
    io::Write,
    path::Path,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
    time::{Duration, Instant},
};

struct Journal {
    file: Mutex<File>,
    start: Instant,
}
static JOURNAL: OnceLock<Journal> = OnceLock::new();
/// Frames begun since the start.
static FRAMES: AtomicU64 = AtomicU64::new(0);
/// Without a frame for this long, the journal says so.
const STILL: Duration = Duration::from_secs(5);

/// Starts the journal of this run; the one before is kept as
/// `retzar-previous.log`.
pub fn open(root: &Path) {
    let path = root.join("retzar.log");
    let _ = std::fs::rename(&path, root.join("retzar-previous.log"));
    let Ok(file) = File::create(&path) else {
        return;
    };
    let journal = Journal {
        file: Mutex::new(file),
        start: Instant::now(),
    };
    if JOURNAL.set(journal).is_err() {
        return;
    }
    note(&format!(
        "ReTzar {}, network protocol {}",
        env!("CARGO_PKG_VERSION"),
        retzar::net::PROTOCOL
    ));
    retzar::memory::prepare(last_note);
    let _ = std::thread::Builder::new()
        .name("Tzar watch".into())
        .spawn(watch);
}
/// One line, on the disk when it returns.
pub fn note(text: &str) {
    let Some(j) = JOURNAL.get() else {
        return;
    };
    if let Ok(mut f) = j.file.lock() {
        let _ = writeln!(f, "{:9.3} {text}", j.start.elapsed().as_secs_f64());
        let _ = f.sync_data();
    }
}
/// The last line of a game without memory: whoever is writing is not waited
/// for, since it may be the one who has none.
fn last_note(text: &str) {
    if let Some(j) = JOURNAL.get()
        && let Ok(mut f) = j.file.try_lock()
    {
        let _ = writeln!(f, "{:9.3} {text}", j.start.elapsed().as_secs_f64());
        let _ = f.sync_data();
    }
}
/// Megabytes left while they are few, 0 otherwise: seen by the watch, told
/// by [`warn`].
static FEW: AtomicU64 = AtomicU64::new(0);
/// How often the player is told again.
const AGAIN: Duration = Duration::from_secs(60);
/// Tells the player that the computer is running out of memory, before the
/// game has to close.
pub fn warn(
    mut menu: ResMut<super::MenuState>,
    loading: Option<Res<super::menu_ui::LoadJob>>,
    sound: Option<Res<super::SoundPlayer>>,
    mode: Res<State<super::Mode>>,
    // When it was told, and whether in the menus or in a game.
    mut told: Local<Option<(Instant, super::Mode)>>,
) {
    let few = FEW.load(Relaxed);
    if few == 0 {
        *told = None;
        return;
    }
    // The line of the loading, and any other just written, comes first.
    if loading.is_some() || !menu.notice.is_empty() || told.is_some_and(|(t, m)| t.elapsed() < AGAIN && m == *mode.get()) {
        return;
    }
    *told = Some((Instant::now(), *mode.get()));
    menu.notice = retzar::lang::fill(
        "Attenzione: al computer restano solo {} MB di memoria. Chiudi altri programmi o il gioco potrebbe chiudersi.",
        &[&few],
    );
    menu.dirty = true;
    note("the player is told that memory is short");
    if let Some(s) = sound {
        s.player.alert();
    }
}
/// Every frame: the watch sees that the game goes on.
pub fn beat() {
    FRAMES.fetch_add(1, Relaxed);
}
/// The graphics device, once at the start.
pub fn device(info: Option<Res<RenderAdapterInfo>>) {
    if let Some(i) = info {
        note(&format!(
            "graphics: {} ({}), {}",
            i.name, i.driver, i.driver_info
        ));
    }
}

fn watch() {
    let (mut last, mut since, mut told) = (0, Instant::now(), false);
    let (mut looked, mut few): (Option<Instant>, bool) = (None, false);
    loop {
        if looked.is_none_or(|t| t.elapsed() >= Duration::from_secs(1)) {
            looked = Some(Instant::now());
            retzar::memory::set_words(
                retzar::lang::t(
                    "ReTzar si è chiuso perché il computer ha finito la memoria.\n\nChiudi altri programmi, come il browser, e riapri il gioco. In Windows conviene che il file di paging sia gestito dal sistema.",
                )
                .into(),
            );
            if let Some([free, total]) = retzar::memory::left() {
                let now = retzar::memory::little(free, few);
                if now != few {
                    few = now;
                    note(&format!("memory: {free} MB of {total} left"));
                }
                FEW.store(if few { free.max(1) } else { 0 }, Relaxed);
            }
        }
        std::thread::sleep(Duration::from_millis(100));
        let now = FRAMES.load(Relaxed);
        if now != last {
            if told {
                note("frames go on");
            }
            (last, since, told) = (now, Instant::now(), false);
        } else if !told && since.elapsed() > STILL {
            told = true;
            note(&format!(
                "no frame for {} s, after frame {now}",
                STILL.as_secs()
            ));
        }
        #[cfg(target_os = "linux")]
        if let Some([own, free, total]) = memory()
            && exhausted(own, free, total)
        {
            note(&format!(
                "closed: {own} MB in use by the game, {free} MB of {total} left"
            ));
            std::process::exit(102);
        }
    }
}
/// The game itself holds over a quarter of the memory and less than a
/// sixteenth is left: a game takes about 1 GB.
#[cfg(any(target_os = "linux", test))]
fn exhausted(own: u64, free: u64, total: u64) -> bool {
    own > (total / 4).max(2048) && free < total / 16
}
/// Megabytes held by the game, available and in all.
#[cfg(target_os = "linux")]
fn memory() -> Option<[u64; 3]> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let all = std::fs::read_to_string("/proc/meminfo").ok()?;
    let field = |text: &str, key: &str| -> Option<u64> {
        let line = text.lines().find_map(|l| l.strip_prefix(key))?;
        Some(line.split_whitespace().next()?.parse::<u64>().ok()? / 1024)
    };
    Some([
        field(&status, "VmRSS:")?,
        field(&all, "MemAvailable:")?,
        field(&all, "MemTotal:")?,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_game_that_takes_the_last_memory_is_closed() {
        // A game of 1 GB on a full computer is not the cause.
        assert!(!exhausted(1000, 200, 14_000));
        assert!(!exhausted(6000, 4000, 14_000));
        assert!(exhausted(6000, 500, 14_000));
        assert!(!exhausted(1500, 100, 4000));
        #[cfg(target_os = "linux")]
        {
            let [own, free, total] = memory().unwrap();
            assert!(own > 0 && free > 0 && total > own);
        }
    }
}
