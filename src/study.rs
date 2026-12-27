//! What the computer players know of how the player plays (an addition of
//! this version). Every game of one player leaves a [`Lesson`]: the order
//! the player built, trained and researched in, the fighters they like and
//! when and with how many they attack. The last ones are kept in
//! `aprendizaje.json`, beside the settings, and go into the next game with
//! its setup, so that a replay or a save has what its game was played with.
//! `gameplay::ai::mimic` takes them from there and plays like that.
use crate::{Result, write_atomic};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

/// The file, beside the settings. Deleting it forgets everything.
pub const FILE: &str = "aprendizaje.json";
/// The lessons kept, and the steps and attacks of each.
pub const LESSONS: usize = 8;
pub const STEPS: usize = 400;
pub const RAIDS: usize = 40;
/// A shorter game teaches nothing.
pub const SHORT_MS: u64 = 300_000;

/// The player came to have `count` of a type at `ms` of the game.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Step {
    pub ms: u64,
    /// The type's name in the game's data (`barrack`, `te_fields`…).
    pub kind: String,
    pub count: u16,
}
/// An attack on another kingdom's home: when, and the most fighters in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Raid {
    pub ms: u64,
    pub size: u16,
}
/// How the player played a game.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson {
    /// The game: one played on from a save replaces what it left before.
    pub game: u64,
    pub civilization: u8,
    /// How long it lasted.
    pub ms: u64,
    pub won: bool,
    /// Buildings, workers, siege, magic and researches, in order.
    pub steps: Vec<Step>,
    /// The fighters trained, by type.
    pub fighters: BTreeMap<String, u32>,
    /// The fighters alive at the end of each minute.
    pub army: Vec<u16>,
    /// The peasants at work on gold, stone, food and wood then.
    pub work: Vec<[u16; 4]>,
    pub raids: Vec<Raid>,
}

/// What a game starts with: its own number and the lessons of the games
/// before, the oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Study {
    pub game: u64,
    pub lessons: Vec<Lesson>,
}
impl Study {
    /// What is kept in `root`; nothing when there is no file or it cannot
    /// be read.
    pub fn read(root: &Path) -> Self {
        let mut study: Self = std::fs::read(root.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        study.trim();
        study
    }
    /// A new game's.
    pub fn for_game(root: &Path) -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_millis() as u64);
        Self {
            game: now,
            ..Self::read(root)
        }
    }
    fn trim(&mut self) {
        let extra = self.lessons.len().saturating_sub(LESSONS);
        self.lessons.drain(..extra);
        for l in &mut self.lessons {
            l.steps.truncate(STEPS);
            l.raids.truncate(RAIDS);
        }
    }
    /// Put in a lesson, in the place of what its game had left.
    pub fn learn(&mut self, lesson: Lesson) {
        self.lessons.retain(|l| l.game != lesson.game);
        self.lessons.push(lesson);
        self.trim();
    }
    /// Keeps a game's lesson in `root`; a short one teaches nothing.
    pub fn keep(root: &Path, lesson: Lesson) -> Result<()> {
        if lesson.ms < SHORT_MS {
            return Ok(());
        }
        let mut study = Self::read(root);
        study.learn(lesson);
        study.game = 0;
        write_atomic(&root.join(FILE), &serde_json::to_vec(&study)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lesson(game: u64, ms: u64) -> Lesson {
        Lesson {
            game,
            ms,
            ..Default::default()
        }
    }
    #[test]
    fn the_last_games_are_kept_once_each() {
        let root = std::env::temp_dir().join(format!("retzar-study-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let keep = |l: Lesson| Study::keep(&root, l).unwrap();
        // A short game teaches nothing.
        keep(lesson(1, SHORT_MS - 1));
        assert!(!root.join(FILE).exists());
        for game in 1..=10 {
            keep(lesson(game, SHORT_MS));
        }
        // Played on from a save: the same game, its new lesson.
        keep(lesson(9, 2 * SHORT_MS));
        let study = Study::read(&root);
        let games: Vec<u64> = study.lessons.iter().map(|l| l.game).collect();
        assert_eq!(games, [3, 4, 5, 6, 7, 8, 10, 9]);
        assert_eq!(study.lessons[7].ms, 2 * SHORT_MS);
        // A damaged file is as none.
        std::fs::write(root.join(FILE), b"{").unwrap();
        assert!(Study::read(&root).lessons.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
