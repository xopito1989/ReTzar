pub mod animation;
pub mod archive;
pub mod assets;
pub mod audio;
#[cfg(all(unix, not(target_os = "macos")))]
mod audio_unix;
pub mod bc7;
pub mod bitmap;
pub mod bolt;
pub mod ddv;
pub mod dialogs;
pub mod dialogue;
pub mod downloads;
pub mod editor;
pub mod first_start;
pub mod flac;
pub mod flight;
pub mod font;
pub mod game;
pub mod gameplay;
pub mod hd;
pub mod history;
pub mod hpfs;
pub mod hud;
pub mod keys;
pub mod lang;
pub mod map;
pub mod media;
pub mod memory;
pub mod menu;
pub mod mods;
pub mod net;
pub mod original;
pub mod pack;
pub mod packing;
pub mod paths;
pub mod picker;
pub mod random_map;
pub mod replay;
pub mod save;
pub mod scenario;
pub mod scene;
pub mod script;
pub mod selection;
pub mod simulation;
pub mod sprite;
pub mod study;
pub mod terrain;
pub mod vfs;
pub mod vintage;
#[cfg(test)]
pub(crate) mod test_game;
pub mod world;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub(crate) fn invalid(message: impl Into<String>) -> Box<dyn std::error::Error + Send + Sync> {
    std::io::Error::new(std::io::ErrorKind::InvalidData, message.into()).into()
}

pub(crate) fn u32_at(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset.saturating_add(4))
        .ok_or_else(|| invalid("truncated u32"))?;
    Ok(u32::from_le_bytes(bytes.try_into()?))
}

/// Positional read that never moves a shared cursor, so one open file can
/// serve every thread without a lock.
pub(crate) fn read_at(file: &std::fs::File, offset: u64, len: usize) -> Result<Vec<u8>> {
    let mut buffer = vec![0; len];
    let mut done = 0;
    while done < len {
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(
            file,
            &mut buffer[done..],
            offset + done as u64,
        )?;
        #[cfg(unix)]
        let n =
            std::os::unix::fs::FileExt::read_at(file, &mut buffer[done..], offset + done as u64)?;
        if n == 0 {
            return Err(invalid("unexpected end of file"));
        }
        done += n;
    }
    Ok(buffer)
}

/// Replace a file only after its new content is complete. `rename` replaces
/// the destination atomically on Windows and Unix, so a crash leaves either
/// the previous or the new version, never a missing or truncated file.
/// An antivirus or a folder kept in the cloud may hold the file for a moment,
/// or refuse the replacement: it is tried again, and at last the file is
/// written in its place.
pub fn write_atomic(path: &std::path::Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut staging = path.as_os_str().to_owned();
    staging.push(".tmp");
    let staging = std::path::PathBuf::from(staging);
    let mut result = std::fs::write(&staging, bytes);
    if result.is_ok() {
        for wait in [0, 20, 60, 150, 300] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            result = std::fs::rename(&staging, path);
            if result.is_ok() {
                return Ok(());
            }
        }
    }
    let _ = std::fs::remove_file(&staging);
    if path.is_dir() {
        result?;
    }
    if let Ok(meta) = std::fs::metadata(path)
        && meta.permissions().readonly()
    {
        #[allow(clippy::permissions_set_readonly_false)]
        {
            let mut free = meta.permissions();
            free.set_readonly(false);
            let _ = std::fs::set_permissions(path, free);
        }
    }
    std::fs::write(path, bytes).map_err(|e| invalid(format!("{}: {e}", path.display())))
}
