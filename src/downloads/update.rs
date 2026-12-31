//! A newer version of the game itself, from the same list: its `game` says
//! which one there is for each system, with the files that change. Only those
//! this copy lacks are fetched. A program cannot be written over while it
//! runs, but it can be renamed: the new one takes its place at once and the
//! old one, set aside, goes when the game starts again.
use super::{Downloads, Part, Phase, bad_file, hash, plain, shift, zip};
use crate::{Result, invalid, lang::t};
use serde::Deserialize;
use std::{
    collections::BTreeMap,
    fs::File,
    path::{Path, PathBuf},
};

/// The number of this version, for the updates: one more in every version
/// that is published.
pub const BUILD: u32 = 8;
/// Its place in the queue, where no item can be called so.
pub(super) const GAME: &str = "*";
/// What a replaced file is called until the next start.
const OLD: &str = "retzar-anterior";

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub(super) struct Release {
    build: u32,
    files: Vec<Change>,
}
#[derive(Clone, Debug, PartialEq, Deserialize)]
struct Change {
    /// Beside the game; the program itself is [`PROGRAM`].
    path: String,
    /// The file as it ends, and the ZIP that brings it, alone.
    sha256: String,
    zip: Part,
}
const PROGRAM: &str = "ReTzar.exe";

/// How the search for a new version goes.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Update {
    #[default]
    Unknown,
    Checking,
    /// This is the newest.
    Current,
    Fetching,
    /// It is in place: it plays from the next start.
    Installed,
    /// The system does not let this folder be changed.
    Denied(PathBuf),
    Failed(String),
}
/// What [`Downloads::renew`] answers then.
#[derive(Debug)]
pub(super) struct Denied(PathBuf);
impl std::fmt::Display for Denied {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::lang::fill(
            "{} non può essere modificata",
            &[&self.0.display()],
        ))
    }
}
impl std::error::Error for Denied {}
/// No permission, or another program holds the file (Windows: 32).
fn no_leave(e: &(dyn std::error::Error + Send + Sync + 'static)) -> bool {
    e.downcast_ref::<std::io::Error>().is_some_and(|e| {
        e.kind() == std::io::ErrorKind::PermissionDenied
            || cfg!(windows) && e.raw_os_error() == Some(32)
    })
}

/// Starts this program as an administrator to put an update in place.
pub const INSTALL: &str = "--install-update";
/// What that program does; its exit code.
pub fn install(root: &Path) -> i32 {
    let done = std::env::current_exe()
        .map_err(Into::into)
        .and_then(|p| Downloads::new(root, root).renew(&p, build()));
    match done {
        Ok(_) => 0,
        Err(e) => {
            eprintln!("ReTzar: {e}");
            1
        }
    }
}
/// Asks Windows for an administrator, and waits for it to end: whether the
/// update is in place. The player may say no.
#[cfg(windows)]
fn install_as_administrator(program: &Path, root: &Path) -> bool {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt, ptr::null_mut};
    #[repr(C)]
    struct Execute {
        size: u32,
        mask: u32,
        window: *mut c_void,
        verb: *const u16,
        file: *const u16,
        parameters: *const u16,
        folder: *const u16,
        show: i32,
        instance: *mut c_void,
        list: *mut c_void,
        class: *const u16,
        class_key: *mut c_void,
        hot_key: u32,
        icon: *mut c_void,
        process: *mut c_void,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ShellExecuteExW(info: *mut Execute) -> i32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn WaitForSingleObject(handle: *mut c_void, wait: u32) -> u32;
        fn GetExitCodeProcess(process: *mut c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut c_void) -> i32;
    }
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let mut words = std::ffi::OsString::from(format!("{INSTALL} --root \""));
    words.push(root);
    // A backslash before the quote would hide it.
    words.push(if root.to_string_lossy().ends_with('\\') {
        "\\\""
    } else {
        "\""
    });
    let (verb, file, words) = (
        wide("runas".as_ref()),
        wide(program.as_os_str()),
        wide(&words),
    );
    let mut info = Execute {
        size: size_of::<Execute>() as u32,
        // SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NOASYNC, SEE_MASK_FLAG_NO_UI
        mask: 0x40 | 0x100 | 0x400,
        window: null_mut(),
        verb: verb.as_ptr(),
        file: file.as_ptr(),
        parameters: words.as_ptr(),
        folder: null_mut(),
        show: 0,
        instance: null_mut(),
        list: null_mut(),
        class: null_mut(),
        class_key: null_mut(),
        hot_key: 0,
        icon: null_mut(),
        process: null_mut(),
    };
    // SAFETY: the structure is the system's, and its texts outlive the call.
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.process.is_null() {
            return false;
        }
        let mut code = 1;
        WaitForSingleObject(info.process, u32::MAX);
        GetExitCodeProcess(info.process, &mut code);
        CloseHandle(info.process);
        code == 0
    }
}
#[cfg(not(windows))]
fn install_as_administrator(_: &Path, _: &Path) -> bool {
    false
}

/// The number of this version; `RETZAR_BUILD` takes its place in tests.
pub fn build() -> u32 {
    let told = std::env::var("RETZAR_BUILD").ok();
    told.and_then(|v| v.parse().ok()).unwrap_or(BUILD)
}
/// Whether an update may write `path`: what the game's ZIP carries. Never the
/// player's own files, nor `ReTzar.dat`.
fn allowed(path: &str) -> bool {
    const FILES: [&str; 4] = [
        PROGRAM,
        "retzar-server.exe",
        "ReTzar-extra.dat",
        "ReTzar-original.dat",
    ];
    const FOLDERS: [&str; 4] = [
        crate::menu::definitive::FOLDER,
        "Musica",
        "Sonidos",
        "Campaign",
    ];
    plain(path)
        && match path.split_once('/') {
            Some((folder, _)) => FOLDERS.contains(&folder),
            None => FILES.contains(&path) || path.ends_with(".txt"),
        }
}
pub(super) fn releases(list: &serde_json::Value) -> BTreeMap<String, Release> {
    let game = list.get("game").cloned();
    game.and_then(|g| serde_json::from_value(g).ok())
        .unwrap_or_default()
}
/// Where a replaced file goes. One of an earlier update may still be there,
/// in use by another copy of the game or by the server: then another name.
fn aside(path: &Path) -> PathBuf {
    let name = |n: u32| {
        let mut name = path.as_os_str().to_owned();
        if n > 1 {
            name.push(format!(".{n}"));
        }
        name.push(".");
        name.push(OLD);
        PathBuf::from(name)
    };
    (1..100)
        .map(name)
        .find(|p| std::fs::remove_file(p).is_ok() || !p.exists())
        .unwrap_or_else(|| name(100))
}
/// The name a program had before an update set it aside.
pub fn first_name(name: &str) -> &str {
    let Some(name) = name.strip_suffix(OLD).and_then(|n| n.strip_suffix('.')) else {
        return name;
    };
    match name.rsplit_once('.') {
        Some((first, n)) if n.parse::<u32>().is_ok() => first,
        _ => name,
    }
}
/// The files an update set aside, once nothing uses them.
pub fn sweep() {
    fn within(dir: &Path, deep: u32) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = e.path();
            if path.extension().is_some_and(|x| x == OLD) {
                let _ = std::fs::remove_file(path);
            } else if deep > 0 && e.file_type().is_ok_and(|t| t.is_dir()) {
                within(&path, deep - 1);
            }
        }
    }
    if let Some(dir) = std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
    {
        within(dir, 0);
        for folder in [
            crate::menu::definitive::FOLDER,
            "Musica",
            "Sonidos",
            "Campaign",
        ] {
            within(&dir.join(folder), 2);
        }
    }
}

impl Downloads {
    fn told(&self, update: Update) {
        self.change(|s| s.update = update);
    }
    /// Looks for a new version, and puts it in place if there is one.
    pub(super) fn update(&self) {
        self.told(Update::Checking);
        let program = std::env::current_exe().map_err(|e| e.to_string().into());
        let done = program.and_then(|p| match self.renew(&p, build()) {
            Err(e) if e.is::<Denied>() && install_as_administrator(&p, &self.root) => Ok(true),
            done => done,
        });
        let stopped = self.stopped();
        self.told(match done {
            Ok(true) => Update::Installed,
            Ok(false) => Update::Current,
            Err(_) if stopped => Update::Unknown,
            Err(e) => match e.downcast::<Denied>() {
                Ok(e) => Update::Denied(e.0),
                Err(e) => Update::Failed(e.to_string()),
            },
        });
    }
    /// Sees in the list, without a word when it cannot be read, whether there
    /// is a newer version. Nothing is downloaded but the list.
    pub fn seek_update(self: &std::sync::Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || {
            if let Some(newer) = me.newer(build()) {
                me.change(|s| s.newer = Some(newer));
            }
        });
    }
    pub(super) fn newer(&self, have: u32) -> Option<u32> {
        let list = serde_json::from_slice(&self.list().ok()?.0).ok()?;
        let release = releases(&list).remove(std::env::consts::OS)?;
        (release.build > have).then_some(release.build)
    }
    /// Brings the game whose program this is from version `have` to that of
    /// the list; false when it needs nothing.
    pub(super) fn renew(&self, program: &Path, have: u32) -> Result<bool> {
        let (list, source) = self.list()?;
        let list = serde_json::from_slice(&list)
            .map_err(|_| invalid(t("L'elenco dei contenuti non è leggibile")))?;
        let system = std::env::consts::OS;
        let Some(release) = releases(&list).remove(system).filter(|r| r.build > have) else {
            return Ok(false);
        };
        let folder = program.parent().ok_or("—")?;
        let place = |c: &Change| {
            if c.path == PROGRAM {
                program.to_owned()
            } else {
                folder.join(&c.path)
            }
        };
        let mut needed = Vec::new();
        for c in &release.files {
            if !allowed(&c.path) || !c.zip.valid() {
                return Err(bad_file());
            }
            let same = File::open(place(c))
                .ok()
                .and_then(|mut f| hash(&mut f, &mut |_| true).ok())
                .is_some_and(|h| h.eq_ignore_ascii_case(&c.sha256));
            if !same {
                needed.push(c);
            }
        }
        self.told(Update::Fetching);
        std::fs::create_dir_all(self.root.join(super::PARTS))?;
        let total = needed.iter().map(|c| c.zip.size).sum();
        let mut before = 0;
        for c in &needed {
            self.fetch(&source, &c.zip, before, total)?;
            before += c.zip.size;
        }
        // Everything is unpacked and checked before the first is touched.
        self.phase(Phase::Installing, 0, total);
        let fresh = |c: &Change| {
            let mut name = place(c).into_os_string();
            name.push(".nuevo");
            PathBuf::from(name)
        };
        let unpack = || -> Result<()> {
            for c in &needed {
                self.checked(&c.zip)?;
                let mut zip = zip::Zip::open(&self.part(&c.zip))?;
                let [entry] = &zip.entries.clone()[..] else {
                    return Err(bad_file());
                };
                let to = fresh(c);
                std::fs::create_dir_all(to.parent().unwrap_or(folder))?;
                zip.extract(entry, &mut File::create(&to)?, &mut |_| true)?;
                let found = hash(&mut File::open(&to)?, &mut |_| true)?;
                if !found.eq_ignore_ascii_case(&c.sha256) {
                    return Err(bad_file());
                }
                #[cfg(unix)]
                if c.path == PROGRAM {
                    std::fs::set_permissions(&to, std::fs::metadata(program)?.permissions())?;
                }
            }
            Ok(())
        };
        let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut put = || -> Result<()> {
            // The program last: until then the old one would start again.
            let mut order = needed.clone();
            order.sort_by_key(|c| c.path == PROGRAM);
            for c in order {
                let to = place(c);
                if to.exists() {
                    let old = aside(&to);
                    shift(&to, &old)?;
                    moved.push((old, to.clone()));
                }
                shift(&fresh(c), &to)?;
            }
            Ok(())
        };
        let done = unpack().and_then(|()| put());
        for c in &needed {
            let _ = std::fs::remove_file(fresh(c));
        }
        if done.is_err() {
            for (old, to) in moved.iter().rev() {
                let _ = std::fs::remove_file(to);
                let _ = shift(old, to);
            }
        } else {
            for c in &needed {
                let _ = std::fs::remove_file(self.part(&c.zip));
            }
        }
        match done {
            Err(e) if no_leave(&*e) => Err(Denied(folder.into()).into()),
            done => done.map(|()| true),
        }
    }
}
