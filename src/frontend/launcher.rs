//! The game's icon on Linux, where a program's file cannot carry one: on the
//! window, in the list of applications and on the file itself. Each start
//! leaves them right for the copy being played, wherever its folder is.
use super::*;
use std::path::Path;

const ICON: &[u8] = include_bytes!("../../tools/retzar.png");
/// What the window calls itself (`WM_CLASS`), so that the desktop knows which
/// application it belongs to.
pub const NAME: &str = "retzar";

/// The icon on the window, once it exists.
pub fn window_icon(
    _: bevy::ecs::system::NonSendMarker,
    window: Query<Entity, With<PrimaryWindow>>,
    mut done: Local<bool>,
) {
    if *done {
        return;
    }
    let Ok(entity) = window.single() else {
        return;
    };
    bevy::winit::WINIT_WINDOWS.with_borrow(|windows| {
        if let Some(window) = windows.get_window(entity) {
            let icon = Bitmap::decode_picture(ICON)
                .ok()
                .and_then(|b| winit::window::Icon::from_rgba(b.rgba, b.width, b.height).ok());
            window.set_window_icon(icon);
            *done = true;
        }
    });
}

/// Puts the game among the user's applications, in the background. The game
/// plays the same where this cannot be done.
pub fn register() {
    std::thread::spawn(|| {
        let folder = std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
        if let (Some(folder), Ok(program)) = (folder, std::env::current_exe())
            && let Err(e) = write(&folder, &program)
        {
            journal::note(&format!("the icon of the application: {e}"));
        }
    });
}

fn write(folder: &Path, program: &Path) -> std::io::Result<()> {
    let icon = folder.join("icons/hicolor/256x256/apps/retzar.png");
    renew(&icon, ICON)?;
    let Some(entry) = entry(program, &icon) else {
        return Ok(());
    };
    renew(
        &folder.join("applications/retzar.desktop"),
        entry.as_bytes(),
    )?;
    // The file of the program, as GNOME's and similar file managers show it.
    let _ = std::process::Command::new("gio")
        .args(["set", "-t", "string"])
        .arg(program)
        .args(["metadata::custom-icon", &address(&icon)])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    Ok(())
}
/// Writes a file only when it says something else.
fn renew(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if std::fs::read(path).is_ok_and(|now| now == data) {
        return Ok(());
    }
    std::fs::create_dir_all(path.parent().unwrap_or(path))?;
    std::fs::write(path, data)
}
/// The application's desktop entry; none for a path it cannot say.
fn entry(program: &Path, icon: &Path) -> Option<String> {
    let (path, icon, folder) = (
        program.to_str()?,
        icon.to_str()?,
        program.parent()?.to_str()?,
    );
    if [path, icon, folder]
        .iter()
        .any(|p| p.contains(char::is_control))
    {
        return None;
    }
    // Quoted as an argument, then as a string of the file, where a backslash
    // is written twice.
    let mut command = String::new();
    for c in path.chars() {
        match c {
            '"' | '`' | '$' => command.extend(['\\', '\\', c]),
            '\\' => command.push_str("\\\\\\\\"),
            '%' => command.push_str("%%"),
            c => command.push(c),
        }
    }
    let plain = |p: &str| p.replace('\\', "\\\\");
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=ReTzar\nExec=\"{command}\"\nPath={}\nIcon={}\n\
         Terminal=false\nCategories=Game;StrategyGame;\nStartupWMClass={NAME}\n",
        plain(folder),
        plain(icon)
    ))
}
fn address(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = "file://".to_owned();
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/-._~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_entry_names_the_program_whatever_its_folder() {
        let icon = Path::new("/home/ana/.local/share/icons/retzar.png");
        let text = entry(Path::new("/home/ana/Tza DE/ReTzar"), icon).unwrap();
        assert!(
            text.contains("\nExec=\"/home/ana/Tza DE/ReTzar\"\n"),
            "{text}"
        );
        assert!(text.contains("\nPath=/home/ana/Tza DE\n"), "{text}");
        let text = entry(Path::new("/a$b/100%/c\\d"), icon).unwrap();
        assert!(text.contains(r#"Exec="/a\\$b/100%%/c\\\\d""#), "{text}");
        assert_eq!(entry(Path::new("/a\nExec=x/b"), icon), None);
        assert_eq!(address(Path::new("/Tza DE/ñ")), "file:///Tza%20DE/%C3%B1");
    }
    #[test]
    fn the_icon_can_be_read() {
        let b = Bitmap::decode_picture(ICON).unwrap();
        assert_eq!((b.width, b.height), (256, 256));
        assert_eq!(b.rgba[3], 0);
    }
}
