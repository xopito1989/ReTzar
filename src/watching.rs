//! What a spectator of a network game sees of it (an addition of this
//! version): for each player, with or without their fog and their
//! exploration, as the spectator chooses.
//!
//! All of it is the spectator's drawing. The sights here are their own,
//! looked up from the game after each step: nothing of the simulation, of
//! what the players see or of what they explored is written.
use crate::{
    replay::Sight,
    simulation::{Fog, Simulation},
    world::MissionWorld,
};
use std::collections::BTreeMap;

/// How the spectator sees one player's game. Neither shows the whole map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// What the player does not see now is under the fog of war.
    pub fog: bool,
    /// What the player has explored shows, and no more.
    pub explored: bool,
}
impl Look {
    /// The whole map, as it is.
    pub fn whole(self) -> bool {
        self == Self::default()
    }
}

/// What each kingdom sees and has explored, kept up while the game runs.
#[derive(Clone, Debug, Default)]
pub struct Eyes(BTreeMap<u8, Sight>);
impl Eyes {
    /// The game as it stands, just opened or received again, while the
    /// simulation has its own fog. What the players had explored is in it;
    /// of the computers, which explore nothing, only from now on.
    pub fn join(&mut self, sim: &mut Simulation, m: &mut MissionWorld) {
        for (k, _) in m.active_kingdoms().collect::<Vec<_>>() {
            let sight = self.0.entry(k).or_insert_with(|| {
                let mut fog = Fog::new(sim.fog.side);
                if m.game_rules.explored {
                    fog.explore_all();
                }
                Sight {
                    fog,
                    memory: BTreeMap::new(),
                }
            });
            if k == m.player() || sim.gameplay.explored.contains_key(&k) {
                let known = sim.explored_by(m, k);
                let both = |a: &mut Vec<bool>, b: &[bool]| {
                    a.iter_mut().zip(b).for_each(|(a, b)| *a |= *b);
                };
                both(&mut sight.fog.explored, &known.explored);
                both(&mut sight.fog.explored_vertices, &known.explored_vertices);
            }
        }
        self.look(sim, m);
    }
    /// Bring the sights up to the game after a step of it.
    pub fn look(&mut self, sim: &mut Simulation, m: &mut MissionWorld) {
        let viewer = m.viewer;
        for (&k, sight) in &mut self.0 {
            std::mem::swap(&mut sim.fog, &mut sight.fog);
            std::mem::swap(&mut sim.memory, &mut sight.memory);
            m.viewer = Some(k);
            // The fog is there to be asked for, also in a game without it.
            sim.look_with(m, None, false);
            sim.fog.changed.clear();
            std::mem::swap(&mut sim.fog, &mut sight.fog);
            std::mem::swap(&mut sim.memory, &mut sight.memory);
        }
        m.viewer = viewer;
    }
    /// Put on the screen what kingdom `k` sees, as chosen. The simulation's
    /// own fog must be aside: this one is the interface's.
    pub fn show(&self, sim: &mut Simulation, m: &MissionWorld, k: u8, look: Look) {
        let mut sight = self.0.get(&k).cloned().unwrap_or_else(|| Sight {
            fog: Fog::new(sim.fog.side),
            memory: BTreeMap::new(),
        });
        let fog = &mut sight.fog;
        match (look.fog, look.explored) {
            (true, true) => {}
            (false, true) => {
                fog.visible.clone_from(&fog.explored);
                fog.visible_vertices.clone_from(&fog.explored_vertices);
                sight.memory.clear();
            }
            (true, false) => {
                fog.explored.clone_from(&fog.visible);
                fog.explored_vertices.clone_from(&fog.visible_vertices);
                sight.memory.clear();
            }
            (false, false) => {
                fog.explore_all();
                fog.visible.fill(true);
                fog.visible_vertices.fill(true);
                sight.memory.clear();
            }
        }
        // Each drawing has its own number.
        fog.revision = sim.fog.revision.wrapping_add(1);
        fog.changed.clear();
        sim.fog = sight.fog;
        sim.memory = sight.memory;
        sim.unveiled = look.whole();
        sim.measure(m);
    }
}

#[cfg(test)]
#[path = "watching_tests.rs"]
pub mod tests;
