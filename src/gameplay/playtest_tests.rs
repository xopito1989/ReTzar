//! What this version does otherwise than the original, asked for by those
//! who play it: exploration of the whole map, one technology at a time, the
//! meat of a cow around it, professions of the peasants, and giving up.

use super::tests::{request, setup, ticks};
use super::*;

#[test]
#[ignore = "Requires the installed original game archives"]
fn explorers_end_up_seeing_the_whole_map() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    sim.refresh_visibility(&m, None);
    let unknown = |sim: &Simulation| {
        let side = 64;
        (0..side * side)
            .filter(|n| unknown_cell(&sim.fog, [n % side, n / side]))
            .count()
    };
    let start = unknown(&sim);
    for unit in [1, 2, 3] {
        let order = request("explore", vec![unit], [20, 20], None);
        issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    }
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 100);
    // They go to different places…
    let to: Vec<[u16; 2]> = [1, 2, 3]
        .iter()
        .map(|&i: &usize| sim.gameplay.actors[i].explore_target.unwrap())
        .collect();
    for (a, b) in [(0, 1), (0, 2), (1, 2)] {
        let apart = (to[a][0].abs_diff(to[b][0])).max(to[a][1].abs_diff(to[b][1]));
        assert!(apart > 3, "{to:?}");
    }
    // …always unexplored, and stop when none is left.
    for _ in 0..200 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 100);
        if [1, 2, 3]
            .iter()
            .all(|&i| sim.gameplay.actors[i].intent.is_none())
        {
            break;
        }
    }
    assert_eq!(unknown(&sim), 0, "of {start}, after {} ticks", sim.ticks);
    assert!(
        [1, 2, 3]
            .iter()
            .all(|&i| sim.gameplay.actors[i].intent.is_none())
    );
    // Asked again, a unit walks to the point.
    let order = request("explore", vec![1], [30, 30], None);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 1200);
    assert!(m.objects[1].x.abs_diff(30) <= 1 && m.objects[1].y.abs_diff(30) <= 1);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn each_player_of_a_network_game_explores_by_its_own_map() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    m.network = true;
    m.kingdoms[1].computer = false;
    let scout = new_unit(&mut sim, &mut m, &lib, class::PEON, 2, 1, [50, 50]).unwrap();
    sim.refresh_visibility(&m, None);
    sim.look_for_the_others(&m);
    // The first kingdom knows the whole map; the second its corner.
    sim.fog.explore_all();
    assert!(!unknown_cell(sim.explored_by(&m, 2), [50, 50]));
    assert!(unknown_cell(sim.explored_by(&m, 2), [5, 5]));
    m.acting = Some(2);
    let order = request("explore", vec![scout], [40, 50], None);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    m.acting = None;
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 400);
    assert!(matches!(
        sim.gameplay.actors[scout].intent,
        Some(Intent::Explore(_))
    ));
    let p = [m.objects[scout].x, m.objects[scout].y];
    assert!(p[0].abs_diff(50).max(p[1].abs_diff(50)) > 4, "{p:?}");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_meat_of_a_cow_lies_on_cells_of_its_own_around_it() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let cow = new_unit(&mut sim, &mut m, &lib, class::COW, 1, 1, [30, 30]).unwrap();
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
    // A second cow dies on the same spot: its pieces avoid the first's.
    let mut lying = BTreeSet::new();
    let mut pieces = 0;
    for (cow, meat) in [(cow, 600), (usize::MAX, 300)] {
        let cow = if cow == usize::MAX {
            new_unit(&mut sim, &mut m, &lib, class::COW, 1, 1, [30, 30]).unwrap()
        } else {
            cow
        };
        let at = [m.objects[cow].x, m.objects[cow].y];
        sim.gameplay.meat.insert(cow, meat);
        let before = m.objects.len();
        kill(&mut sim, &mut m, &g, &lib, cow);
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
        for o in &m.objects[before..] {
            if o.class != class::RESITEM {
                continue;
            }
            pieces += 1;
            let p = [o.x, o.y];
            assert_eq!((o.word(0x62), o.custom_image.as_str()), (100, "item_meat"));
            assert_ne!(p, at);
            assert!(p[0].abs_diff(at[0]).max(p[1].abs_diff(at[1])) <= 3, "{p:?}");
            assert!(lying.insert(p), "two pieces at {p:?}");
        }
    }
    assert_eq!(pieces, 9);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_building_works_at_one_technology_at_a_time() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let castle = 0;
    let ready: Vec<String> = c
        .menus
        .entries(lib.property(&m.objects[castle], "menu").unwrap())
        .iter()
        .map(|(key, _)| key.clone())
        .filter(|key| c.action(key) == "technology")
        .collect();
    let ask = |sim: &mut Simulation, m: &mut MissionWorld, g: &MapGrid, order: &str| {
        let order = Request::command(order, vec![castle]);
        issue(sim, m, g, &lib, &c, &order)
    };
    // The first one the castle takes.
    let takes: Vec<&String> = ready
        .iter()
        .filter(|key| {
            let mut trial = (sim.clone(), m.clone());
            ask(&mut trial.0, &mut trial.1, &g, key).is_ok()
                && trial.0.gameplay.actors[castle].jobs.len() == 1
        })
        .collect();
    assert!(takes.len() > 1, "{takes:?}");
    ask(&mut sim, &mut m, &g, takes[0]).unwrap();
    let gold = m.kingdoms[0].resources;
    assert!(ask(&mut sim, &mut m, &g, takes[1]).is_err());
    assert_eq!(m.kingdoms[0].resources, gold);
    assert_eq!(sim.gameplay.actors[castle].jobs.len(), 1);
    // Units are still trained.
    ask(&mut sim, &mut m, &g, "e_peon").unwrap();
    assert_eq!(sim.gameplay.actors[castle].jobs.len(), 2);
    // Free again once it is done.
    for _ in 0..200 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 100);
        if sim.gameplay.actors[castle].jobs.is_empty() {
            break;
        }
    }
    ask(&mut sim, &mut m, &g, takes[1]).unwrap();
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_peasant_shows_its_profession_and_nothing_when_idle() {
    let (_, lib, mut m, _, mut sim) = setup(1);
    let field = new_unit(&mut sim, &mut m, &lib, class::FARM, 1, 1, [30, 30]).unwrap();
    let cow = new_unit(&mut sim, &mut m, &lib, class::COW, 1, 1, [40, 30]).unwrap();
    let mut shown = |intent: Option<Intent>| {
        sim.gameplay.actors[1].intent = intent;
        let mut w = m.clone();
        w.simulation = Some(sim.clone());
        crate::hud::name_lines(&w, &lib, &lib.locale, "Io", 1).1
    };
    let name = |key: &str| lib.locale.label("peons", key);
    assert_eq!(shown(None), "");
    assert_eq!(shown(Some(Intent::Move([9, 9]))), "");
    assert_eq!(shown(Some(Intent::Chop([9, 9]))), name("chop"));
    assert_eq!(shown(Some(Intent::Harvest(field))), name("dig"));
    assert_eq!(shown(Some(Intent::Harvest(cow))), name("tend cows"));
    assert_eq!(shown(Some(Intent::Build(0))), name("build"));
    assert_eq!(shown(Some(Intent::Explore([9, 9]))), name("explore"));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn who_gives_up_loses_and_the_other_wins() {
    // Alone: the game ends at once, even before another step.
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let foe = new_unit(&mut sim, &mut m, &lib, class::CASTLE, 2, 1, [40, 40]);
    assert!(foe.is_ok());
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 20);
    let mut net = (sim.clone(), m.clone());
    resign(&mut sim, &m, 1);
    assert!(matches!(sim.gameplay.script.over, Some((false, _))));

    // In a network game it goes on for the others.
    let (sim, m) = (&mut net.0, &mut net.1);
    m.network = true;
    m.kingdoms[1].computer = false;
    assert_eq!(network_outcome(&sim.gameplay.script, 1), None);
    resign(sim, m, 1);
    assert_eq!(sim.gameplay.script.over, None);
    ticks(sim, m, &mut g, &lib, &c, 40);
    assert_eq!(network_outcome(&sim.gameplay.script, 1), Some(false));
    assert_eq!(network_outcome(&sim.gameplay.script, 2), Some(true));
    // Nobody gives up twice, nor once the game is decided.
    let told = sim.gameplay.script.outbox.0.len();
    resign(sim, m, 1);
    assert_eq!(sim.gameplay.script.outbox.0.len(), told);
}
