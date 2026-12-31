//! A random game opened as the program opens it, for the tests that need one.
use crate::{
    assets::GameAssets,
    game,
    map::MapGrid,
    menu::Selection,
    simulation::Simulation,
    terrain::Climate,
    world::{GameSetup, MissionWorld, ObjectLibrary},
};

pub struct World {
    pub grid: MapGrid,
    pub m: MissionWorld,
    pub lib: ObjectLibrary,
    pub sim: Simulation,
}
/// A random game of `players`, the first of them a person.
pub fn open(assets: &GameAssets, players: usize, setup: GameSetup) -> World {
    open_on(assets, 128, 7, players, setup)
}
/// The same on the map of another seed.
pub fn open_seed(assets: &GameAssets, seed: u64, players: usize) -> World {
    open_on(assets, 128, seed, players, GameSetup::default())
}
fn open_on(assets: &GameAssets, side: usize, seed: u64, players: usize, setup: GameSetup) -> World {
    let selection = Selection::Random { side, seed };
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
