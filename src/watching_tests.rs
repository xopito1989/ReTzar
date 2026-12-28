use super::*;
use crate::{
    assets::GameAssets,
    game,
    gameplay::{self, Catalog},
    map::MapGrid,
    menu::Selection,
    terrain::Climate,
    world::{GameSetup, ObjectLibrary},
};
use std::time::Duration;

pub struct World {
    pub grid: MapGrid,
    pub m: MissionWorld,
    pub lib: ObjectLibrary,
    pub sim: Simulation,
}
/// A random game of `players`, the first of them a person.
pub fn open(assets: &GameAssets, players: usize, setup: GameSetup) -> World {
    let selection = Selection::Random { side: 128, seed: 7 };
    let setup = GameSetup {
        players: Some(players),
        human: Some(0),
        ..setup
    };
    let o = game::open(assets, &selection, None, Some(&setup)).unwrap();
    let lib = ObjectLibrary::load(assets, &o.biome).unwrap();
    let climate = Climate::load(assets, &o.biome).unwrap();
    let mut m = o.mission;
    game::start(
        &mut m,
        &o.grid,
        &lib,
        &o.biome,
        &selection,
        Some(&setup),
        climate,
    )
    .unwrap();
    let sim = m.simulation.take().unwrap();
    World {
        grid: o.grid,
        m,
        lib,
        sim,
    }
}
fn run(w: &mut World, c: &Catalog) {
    let step = Duration::from_millis(50);
    let (m, grid) = (&mut w.m, &mut w.grid);
    gameplay::advance_with_diplomacy(&mut w.sim, m, grid, &w.lib, c, step, 10, false, None);
    w.sim.sounds.clear();
    w.sim.flashes.clear();
    w.sim.bolts.clear();
}
const LOOKS: [Look; 4] = [
    Look {
        fog: true,
        explored: true,
    },
    Look {
        fog: false,
        explored: true,
    },
    Look {
        fog: true,
        explored: false,
    },
    Look {
        fog: false,
        explored: false,
    },
];
/// Draw a look on a fog aside, as the interface has it.
fn drawn(w: &mut World, eyes: &Eyes, k: u8, look: Look) -> Fog {
    let own = (w.sim.fog.clone(), w.sim.memory.clone());
    eyes.show(&mut w.sim, &w.m, k, look);
    let fog = std::mem::replace(&mut w.sim.fog, own.0);
    w.sim.memory = own.1;
    fog
}

/// A game looked at in every way at every step is the same game, to the
/// players' fog and what they explored; and each look shows what it says.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn the_game_does_not_know_it_is_watched() {
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    let mut watched = open(&assets, 4, GameSetup::default());
    let mut alone = open(&assets, 4, GameSetup::default());
    let kingdoms: Vec<u8> = watched.m.active_kingdoms().map(|(k, _)| k).collect();
    assert_eq!(kingdoms.len(), 4);
    let mut eyes = Eyes::default();
    eyes.join(&mut watched.sim, &mut watched.m);
    let mut turn = 0usize;
    while alone.sim.ticks < 6000 {
        run(&mut alone, &c);
        run(&mut watched, &c);
        eyes.look(&mut watched.sim, &mut watched.m);
        // Another player and another look every time.
        let (k, look) = (kingdoms[turn / 4 % 4], LOOKS[turn % 4]);
        drawn(&mut watched, &eyes, k, look);
        turn += 1;
    }
    assert_eq!(watched.m.viewer, alone.m.viewer);
    assert_eq!(
        gameplay::fingerprint(&watched.sim, &watched.m),
        gameplay::fingerprint(&alone.sim, &alone.m)
    );
    assert_eq!(watched.sim.fog.explored, alone.sim.fog.explored);
    assert_eq!(watched.sim.fog.visible, alone.sim.fog.visible);
    assert!(watched.sim.memory.keys().eq(alone.sim.memory.keys()));
    for (k, fog) in &watched.sim.gameplay.explored {
        let same = &alone.sim.gameplay.explored[k];
        assert_eq!(fog.explored, same.explored, "{k}");
    }
    let me = watched.m.player();
    let mut walked = false;
    for &k in &kingdoms {
        let [both, clear, now, whole] = LOOKS.map(|l| drawn(&mut watched, &eyes, k, l));
        let count = |v: &[bool]| v.iter().filter(|&&b| b).count();
        // Sight and exploration, with the fog between them.
        assert!(0 < count(&both.visible) && count(&both.visible) <= count(&both.explored));
        walked |= count(&both.visible) < count(&both.explored);
        assert!(count(&both.explored) < both.explored.len());
        if k == me {
            assert_eq!(both.explored, alone.sim.fog.explored);
            assert_eq!(both.visible, alone.sim.fog.visible);
        }
        // What was explored, all of it clear, and no more.
        assert_eq!(clear.explored, both.explored);
        assert_eq!(clear.visible, both.explored);
        // Only what is in sight.
        assert_eq!(now.visible, both.visible);
        assert_eq!(now.explored, both.visible);
        // The whole map.
        assert!(whole.explored.iter().all(|&b| b) && whole.visible.iter().all(|&b| b));
        // A drawing after another is always a new one.
        assert!(both.revision > watched.sim.fog.revision);
    }
    assert!(walked, "nobody went out exploring");
    // Who joins in the middle finds what the person had explored.
    let mut late = Eyes::default();
    late.join(&mut watched.sim, &mut watched.m);
    let found = drawn(&mut watched, &late, me, LOOKS[0]);
    assert_eq!(found.explored, alone.sim.fog.explored);
}

/// A kingdom with nothing left sees nothing and keeps what it explored; one
/// that never was does no harm. In a game without fog it can be asked for.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn a_fallen_player_can_still_be_watched() {
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let mut w = open(&assets, 2, GameSetup::default());
    w.m.game_rules.no_fog = true;
    let mut eyes = Eyes::default();
    eyes.join(&mut w.sim, &mut w.m);
    let k = w.m.active_kingdoms().map(|(k, _)| k).last().unwrap();
    let before = drawn(&mut w, &eyes, k, LOOKS[0]);
    assert!(before.visible.contains(&true));
    for o in w.m.objects.iter_mut().filter(|o| o.owner == k) {
        o.flags |= crate::world::FLAG_INACTIVE;
    }
    eyes.look(&mut w.sim, &mut w.m);
    let after = drawn(&mut w, &eyes, k, LOOKS[0]);
    assert!(!after.visible.contains(&true));
    assert_eq!(after.explored, before.explored);
    assert!(!drawn(&mut w, &eyes, k, LOOKS[2]).explored.contains(&true));
    assert!(!drawn(&mut w, &eyes, 8, LOOKS[0]).explored.contains(&true));
    assert!(!drawn(&mut w, &eyes, 8, LOOKS[3]).explored.contains(&false));
}
