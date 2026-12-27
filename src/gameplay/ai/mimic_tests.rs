//! The computer players that learn from the player, in the test world:
//! kingdom 1 with a castle and three peasants, kingdom 2 a European computer
//! player.
use super::*;
use crate::gameplay::tests::setup;

fn run(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    g: &mut MapGrid,
    lib: &ObjectLibrary,
    c: &Catalog,
    ticks: usize,
) {
    for _ in 0..ticks {
        advance(sim, m, g, lib, c, Duration::from_millis(TICK_MS), 10, false);
    }
}
/// A game won with archers, two barracks and an attack at ten minutes.
fn study() -> Study {
    let step = |ms, kind: &str, count| Step {
        ms,
        kind: kind.into(),
        count,
    };
    Study {
        game: 2,
        lessons: vec![Lesson {
            game: 1,
            ms: 1_200_000,
            won: true,
            steps: vec![
                step(0, "castle", 1),
                step(1_000, "peon", 9),
                step(1_000, "tower_wood", 200),
                step(600_000, "barrack", 2),
            ],
            fighters: [("archer".to_owned(), 30), ("footman".to_owned(), 10)].into(),
            army: vec![0; 20],
            raids: vec![
                Raid {
                    ms: 600_000,
                    size: 12,
                },
                Raid {
                    ms: 720_000,
                    size: 20,
                },
            ],
            ..Default::default()
        }],
    }
}
fn pupil(sim: &Simulation) -> &Pupil {
    sim.gameplay.ai.players[&2].pupil.as_deref().unwrap()
}

#[test]
#[ignore = "Requires installed original archives"]
fn only_the_games_of_one_player_teach() {
    let (_, _, mut m, _, mut sim) = setup(1);
    m.network = true;
    start(&mut sim, &m, study(), false);
    assert!(sim.gameplay.ai.mimic.is_none());
    (m.network, m.campaign) = (false, true);
    start(&mut sim, &m, study(), false);
    assert!(sim.gameplay.ai.mimic.is_none());
    m.campaign = false;
    start(&mut sim, &m, study(), false);
    assert!(sim.gameplay.ai.mimic.is_some());
}

#[test]
#[ignore = "Requires installed original archives"]
fn a_pupil_follows_the_earlier_game() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    new_unit(&mut sim, &mut m, &lib, class::PEON, 2, 1, [40, 40]).unwrap();
    start(&mut sim, &m, study(), false);
    run(&mut sim, &mut m, &mut g, &lib, &c, 200);
    let kind = |name: &str| c.ai.kind(name).unwrap();
    let x = pupil(&sim);
    // What is due by now, no more than a computer player can use of it.
    assert_eq!(x.wanted(class::PEON), 9);
    assert_eq!(x.wanted(class::TOWER_WOOD), 8);
    assert_eq!(x.wanted(class::BARRACK), 0);
    // Three archers for each footman.
    assert_eq!(x.likes[&kind("archer")], 3 * x.likes[&kind("footman")]);
    assert_eq!((x.first_raid, x.group, x.gap), (Some(600_000), 16, 120_000));
    // Its attacks wait for the player's hour.
    let grid = &g;
    let w = World {
        sim: &mut sim,
        m: &mut m,
        g: grid,
        lib: &lib,
        c: &c,
        cells: None,
    };
    let p = &w.sim.gameplay.ai.players[&2];
    assert!(p.waits(&w, 300_000));
    assert!(!p.waits(&w, 800_000));
}

#[test]
#[ignore = "Requires installed original archives"]
fn a_behaviour_chosen_by_name_is_left_alone() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    sim.gameplay.ai.players.get_mut(&2).unwrap().script = "data\\ai\\magic.ais".into();
    start(&mut sim, &m, study(), false);
    run(&mut sim, &mut m, &mut g, &lib, &c, 2);
    assert!(sim.gameplay.ai.players[&2].pupil.is_none());
}

#[test]
#[ignore = "Requires installed original archives"]
fn what_the_player_does_becomes_the_lesson_and_is_copied_later() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    m.game_rules.difficulty = 2;
    new_unit(&mut sim, &mut m, &lib, class::PEON, 2, 1, [40, 40]).unwrap();
    start(&mut sim, &m, Study::default(), false);
    run(&mut sim, &mut m, &mut g, &lib, &c, 40);
    for n in 0..2 {
        new_unit(&mut sim, &mut m, &lib, class::PEON, 1, 1, [20 + n, 20]).unwrap();
        new_unit(&mut sim, &mut m, &lib, 4, 1, 1, [20 + n, 24]).unwrap();
    }
    run(&mut sim, &mut m, &mut g, &lib, &c, 40);
    let told = lesson(&sim, &m).unwrap();
    assert_eq!(told.ms, 4_000);
    assert_eq!(told.fighters["archer"], 2);
    let last = |l: &Lesson| {
        (l.steps.iter().rev())
            .find(|s| s.kind == "peon")
            .map(|s| s.count)
    };
    assert_eq!(last(&told), Some(5));
    // Half a minute later, on hard, the pupil wants as many.
    assert_eq!(pupil(&sim).wanted(class::PEON), 0);
    run(&mut sim, &mut m, &mut g, &lib, &c, 800);
    assert_eq!(pupil(&sim).wanted(class::PEON), 5);
    // A game with cheats teaches nothing.
    m.cheater = true;
    assert!(lesson(&sim, &m).is_none());
}
