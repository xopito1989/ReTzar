//! Small changes to what is seen, one folder each in `mods/` beside the
//! settings, several at a time and with or without an HD pack. A mod says in
//! its `mod.ini` what it does; none can change the rules, and so the players of
//! a network game may each have their own. See `docs/descargas.md`.
use crate::{assets::Ini, bitmap::Bitmap};
use std::{
    path::{Path, PathBuf},
    sync::RwLock,
};

/// The folder of the mods, beside the settings.
pub const FOLDER: &str = "mods";

/// What the mods in use change.
#[derive(Clone, Debug, Default, PartialEq)]
struct Changes {
    /// `[trees] scale`: trees this many times their size, on the same cells.
    trees: Option<f32>,
    /// `[idle] mark`: a picture over the player's peasants without work.
    idle: Option<PathBuf>,
}
static ACTIVE: RwLock<Changes> = RwLock::new(Changes {
    trees: None,
    idle: None,
});

/// Puts in use the mods of `root` with these folders, those that are there.
pub fn select(root: &Path, folders: &[String]) {
    let mut all = Changes::default();
    for folder in folders {
        let dir = root.join(FOLDER).join(folder);
        let Ok(data) = std::fs::read(dir.join("mod.ini")) else {
            continue;
        };
        let ini = Ini::parse(&data);
        let scale = ini.get("trees", "scale").and_then(|s| s.trim().parse::<f32>().ok());
        if let Some(s) = scale.filter(|s| (0.25..=1.).contains(s)) {
            all.trees = Some(s);
        }
        // A name, not a way out of the folder.
        if let Some(name) = ini.get("idle", "mark").map(str::trim)
            && Path::new(name).file_name().is_some_and(|n| n == name)
        {
            all.idle = Some(dir.join(name));
        }
    }
    if let Ok(mut active) = ACTIVE.write() {
        *active = all;
    }
}
fn active() -> Changes {
    ACTIVE.read().map(|a| a.clone()).unwrap_or_default()
}
/// The size of the trees drawn, if not their own.
pub fn trees() -> Option<f32> {
    active().trees
}
/// The picture over the peasants without work.
pub fn idle_mark() -> Option<PathBuf> {
    active().idle
}

/// `b` on a canvas `density` times its own, drawn `scale` times its size
/// about the point `foot` of `b`, which stays where it was.
pub fn shrink(b: &Bitmap, scale: f32, density: u32, foot: [f32; 2]) -> Bitmap {
    let (w, h) = (b.width * density, b.height * density);
    let k = scale * density as f32;
    let mut small = b.clone();
    // The colour of what cannot be seen must not reach the edges.
    for p in small.rgba.chunks_exact_mut(4) {
        for c in 0..3 {
            p[c] = (p[c] as u32 * p[3] as u32 / 255) as u8;
        }
    }
    let size = [b.width, b.height].map(|n| ((n as f32 * k).round() as u32).max(1));
    let mut small = small.resample(size[0], size[1]);
    for p in small.rgba.chunks_exact_mut(4).filter(|p| p[3] != 0) {
        for c in 0..3 {
            p[c] = (p[c] as u32 * 255 / p[3] as u32).min(255) as u8;
        }
    }
    let at = foot.map(|f| (f * density as f32 - f * k).round() as i64);
    let mut out = Bitmap {
        width: w,
        height: h,
        rgba: vec![0; (w * h * 4) as usize],
    };
    for y in 0..small.height as i64 {
        for x in 0..small.width as i64 {
            let (tx, ty) = (x + at[0], y + at[1]);
            if (0..w as i64).contains(&tx) && (0..h as i64).contains(&ty) {
                let from = ((y * small.width as i64 + x) * 4) as usize;
                let to = ((ty * w as i64 + tx) * 4) as usize;
                out.rgba[to..to + 4].copy_from_slice(&small.rgba[from..from + 4]);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_smaller_tree_keeps_its_foot() {
        let mut b = Bitmap {
            width: 96,
            height: 128,
            rgba: vec![0; 96 * 128 * 4],
        };
        // A trunk of 4 pixels standing on (48, 112), from the top.
        for y in 0..112 {
            for x in 46..50 {
                let i = (y * 96 + x) * 4;
                b.rgba[i..i + 4].copy_from_slice(&[10, 200, 30, 255]);
            }
        }
        let s = shrink(&b, 0.5, 2, [48., 112.]);
        assert_eq!((s.width, s.height), (192, 256));
        let seen: Vec<(u32, u32)> = (0..256)
            .flat_map(|y| (0..192).map(move |x| (x, y)))
            .filter(|&(x, y)| s.rgba[((y * 192 + x) * 4 + 3) as usize] != 0)
            .collect();
        let (left, right) = (seen.iter().map(|p| p.0).min(), seen.iter().map(|p| p.0).max());
        assert_eq!((left, right), (Some(94), Some(97)));
        assert_eq!(seen.last().unwrap().1, 223);
        assert_eq!(seen[0].1, 112);
        let i = ((200 * 192 + 95) * 4) as usize;
        assert_eq!(s.rgba[i..i + 4], [10, 200, 30, 255]);
    }
}
