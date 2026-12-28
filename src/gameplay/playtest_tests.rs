//! What this version does otherwise than the original, asked for by those
//! who play it: exploration of the whole map, one technology at a time, the
//! meat of a cow around it, professions of the peasants, cowherds that share
//! the cows, and giving up.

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
    // Together to the point, and once there…
    while [1, 2, 3]
        .iter()
        .any(|&i: &usize| sim.gameplay.actors[i].explore_target.is_none())
        && sim.ticks < 2000
    {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
    }
    // …they go to different places…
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
    // No unit is trained meanwhile either.
    assert!(ask(&mut sim, &mut m, &g, "e_peon").is_err());
    assert_eq!(m.kingdoms[0].resources, gold);
    assert_eq!(sim.gameplay.actors[castle].jobs.len(), 1);
    // Free again once it is done.
    for _ in 0..200 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 100);
        if sim.gameplay.actors[castle].jobs.is_empty() {
            break;
        }
    }
    ask(&mut sim, &mut m, &g, "e_peon").unwrap();
    ask(&mut sim, &mut m, &g, takes[1]).unwrap();
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_peasant_shows_its_profession_and_its_class_when_idle() {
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
    let class = lib.class_label(&m.objects[1]);
    assert!(!class.is_empty());
    assert_eq!(shown(None), class);
    assert_eq!(shown(Some(Intent::Move([9, 9]))), class);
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
    // Of two, the other has won at once, even in a pause.
    assert_eq!(network_outcome(&sim.gameplay.script, 2), Some(true));
    ticks(sim, m, &mut g, &lib, &c, 40);
    assert_eq!(network_outcome(&sim.gameplay.script, 1), Some(false));
    assert_eq!(network_outcome(&sim.gameplay.script, 2), Some(true));
    // Nobody gives up twice, nor once the game is decided.
    let told = sim.gameplay.script.outbox.0.len();
    resign(sim, m, 1);
    assert_eq!(sim.gameplay.script.outbox.0.len(), told);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn who_gives_up_among_three_leaves_the_others_playing() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    m.kingdoms.push(m.kingdoms[1].clone());
    for k in [2, 3] {
        let at = 20 + 10 * k as u16;
        new_unit(&mut sim, &mut m, &lib, class::CASTLE, k, 1, [at, at]).unwrap();
        m.kingdoms[k as usize - 1].active = true;
        m.kingdoms[k as usize - 1].computer = false;
    }
    m.network = true;
    resign(&mut sim, &m, 1);
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 40);
    let st = &sim.gameplay.script;
    assert!(resigned(st, 1) && !st.decided);
    assert_eq!(
        [1, 2, 3].map(|p| network_outcome(st, p)),
        [Some(false), None, None]
    );
    resign(&mut sim, &m, 3);
    let st = &sim.gameplay.script;
    assert_eq!(
        [2, 3].map(|p| network_outcome(st, p)),
        [Some(true), Some(false)]
    );
}

/// A farm at (30, 30), and full cows at the given cells.
fn pasture(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    lib: &ObjectLibrary,
    cows: &[[u16; 2]],
) -> Vec<usize> {
    let farm = new_unit(sim, m, lib, class::FARM, 1, 1, [30, 30]).unwrap();
    m.objects[farm].flags &= !FLAG_CONSTRUCTION;
    (cows.iter())
        .map(|&p| {
            let cow = new_unit(sim, m, lib, class::COW, 1, 1, p).unwrap();
            sim.objects[cow].mana = sim.objects[cow].max_mana;
            cow
        })
        .collect()
}
fn milkers(sim: &Simulation, cow: usize) -> usize {
    (sim.gameplay.actors.iter())
        .filter(|a| a.intent == Some(Intent::Harvest(cow)) && a.work_target == Some(cow))
        .count()
}
/// Three peasants beside the pasture.
fn herders(sim: &mut Simulation, m: &mut MissionWorld, lib: &ObjectLibrary) -> Vec<usize> {
    [[38, 38], [39, 40], [38, 42]]
        .iter()
        .map(|&p| new_unit(sim, m, lib, class::PEON, 1, 1, p).unwrap())
        .collect()
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cow_is_milked_by_one_peasant_and_the_others_go_to_other_cows() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let cows = pasture(&mut sim, &mut m, &lib, &[[36, 36], [44, 36], [36, 44]]);
    let men = herders(&mut sim, &mut m, &lib);
    let mut order = request("harvest", men.clone(), [36, 36], None);
    order.target = Some(cows[0]);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    let food = m.kingdoms[0].resources[2];
    let mut milked_at = BTreeSet::new();
    for _ in 0..3000 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
        for &cow in &cows {
            let n = milkers(&sim, cow);
            assert!(n <= 1, "{n} milk {cow} at {}", sim.ticks);
            if n == 1 {
                milked_at.insert(cow);
            }
        }
    }
    assert_eq!(milked_at.len(), 3, "{milked_at:?}");
    assert!(m.kingdoms[0].resources[2] >= food + 150);
    for &i in &men {
        assert!(matches!(
            sim.gameplay.actors[i].intent,
            Some(Intent::Harvest(_))
        ));
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn cowherds_fetch_the_meat_of_a_dead_cow_and_go_to_another() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let cows = pasture(&mut sim, &mut m, &lib, &[[38, 36], [46, 36]]);
    let man = herders(&mut sim, &mut m, &lib)[0];
    let mut order = request("harvest", vec![man], [38, 36], None);
    order.target = Some(cows[0]);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    for _ in 0..600 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
        if milkers(&sim, cows[0]) == 1 {
            break;
        }
    }
    assert_eq!(milkers(&sim, cows[0]), 1);
    sim.gameplay.meat.insert(cows[0], 300);
    kill(&mut sim, &mut m, &g, &lib, cows[0]);
    let meat = |m: &MissionWorld| {
        (m.objects.iter())
            .filter(|o| o.class == class::RESITEM && o.flags & (FLAG_INACTIVE | FLAG_HELD) == 0)
            .count()
    };
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
    assert_eq!(meat(&m), 3);
    let food = m.kingdoms[0].resources[2];
    let mut second = 0;
    let mut pieces = 0;
    for _ in 0..4000 {
        let lying: Vec<[u16; 2]> = (m.objects.iter())
            .filter(|o| o.class == class::RESITEM && o.flags & (FLAG_INACTIVE | FLAG_HELD) == 0)
            .map(|o| [o.x, o.y])
            .collect();
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
        if meat(&m) < lying.len() {
            // Taken only from under its feet.
            pieces += 1;
            let o = &m.objects[man];
            assert!(lying.contains(&[o.x, o.y]), "{}", sim.ticks);
        }
        assert!(sim.gameplay.actors[man].intent.is_some(), "{}", sim.ticks);
        if milkers(&sim, cows[1]) == 1 {
            second = sim.ticks;
            break;
        }
    }
    assert_ne!(second, 0);
    assert_eq!(pieces, 3);
    assert_eq!(meat(&m), 0);
    assert!(m.kingdoms[0].resources[2] >= food + 300);
    // With no cow at all it waits, a cowherd still.
    kill(&mut sim, &mut m, &g, &lib, cows[1]);
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 4000);
    assert_eq!(meat(&m), 0);
    assert!(matches!(
        sim.gameplay.actors[man].intent,
        Some(Intent::Harvest(_))
    ));
    // A new one is taken by itself.
    let cow = new_unit(&mut sim, &mut m, &lib, class::COW, 1, 1, [40, 36]).unwrap();
    sim.objects[cow].mana = sim.objects[cow].max_mana;
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 40);
    // One of those waiting, and only one: they wandered about meanwhile, so
    // which one is nearest is not known.
    let takers = (sim.gameplay.actors.iter()).filter(|a| a.intent == Some(Intent::Harvest(cow)));
    assert_eq!(takers.count(), 1);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cow_short_of_milk_is_milked_when_the_player_says_so() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let cows = pasture(&mut sim, &mut m, &lib, &[[38, 36], [46, 36], [30, 40]]);
    sim.objects[cows[0]].mana = 12;
    sim.objects[cows[2]].mana = 12;
    let man = herders(&mut sim, &mut m, &lib)[0];
    let mut order = request("harvest", vec![man], [38, 36], None);
    order.target = Some(cows[0]);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    let food = m.kingdoms[0].resources[2];
    let mut milked = Vec::new();
    let mut first = 0;
    for _ in 0..3000 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
        for &cow in &cows {
            if milkers(&sim, cow) == 1 && milked.last() != Some(&cow) {
                milked.push(cow);
            }
        }
        if first == 0 {
            first = m.kingdoms[0].resources[2] - food;
        }
        if milked.len() == 2 {
            break;
        }
    }
    // The chosen one first, its little milk delivered, then the full one.
    assert_eq!(milked, cows[..2]);
    assert!((12..50).contains(&first), "{first}");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_cow_deleted_while_milked_dies_when_the_peasant_is_done() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    let cows = pasture(&mut sim, &mut m, &lib, &[[38, 36], [46, 36]]);
    let man = herders(&mut sim, &mut m, &lib)[0];
    let mut order = request("harvest", vec![man], [38, 36], None);
    order.target = Some(cows[0]);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    for _ in 0..600 {
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
        if milkers(&sim, cows[0]) == 1 {
            break;
        }
    }
    let die = Request::command("die", cows.clone());
    issue(&mut sim, &mut m, &g, &lib, &c, &die).unwrap();
    // The one nobody milks dies at once.
    assert!(alive(&m.objects[cows[0]]) && !alive(&m.objects[cows[1]]));
    let mut full = false;
    for _ in 0..2000 {
        if milkers(&sim, cows[0]) == 0 {
            // The next step kills it.
            ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
            assert!(!alive(&m.objects[cows[0]]));
        } else {
            assert!(alive(&m.objects[cows[0]]));
        }
        if !alive(&m.objects[cows[0]]) {
            full = sim.gameplay.actors[man].cargo[2] == 50;
            break;
        }
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
    }
    assert!(full, "{:?}", sim.gameplay.actors[man].cargo);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_loaded_peasant_repairs_a_damaged_store_and_delivers_to_a_whole_one() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    pasture(&mut sim, &mut m, &lib, &[]);
    let farm = m.objects.len() - 1;
    let man = herders(&mut sim, &mut m, &lib)[0];
    sim.gameplay.actors[man].cargo[2] = 50;
    let action = |sim: &Simulation, m: &MissionWorld| {
        right_click(sim, m, &g, &lib, &c, man, Some(farm), None)
    };
    assert_eq!(action(&sim, &m), "deliver");
    m.objects[farm].health -= 10;
    assert_eq!(action(&sim, &m), "repair");
    sim.gameplay.actors[man].cargo[2] = 0;
    assert_eq!(action(&sim, &m), "repair");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn peasants_left_alone_after_building_a_store_go_to_work_for_it() {
    for (kind, at) in [
        (class::STORAGE, [20, 20]),
        (class::LUMBER, [20, 20]),
        (class::FARM, [20, 20]),
    ] {
        let (c, lib, mut m, mut g, mut sim) = setup(1);
        let mine = new_unit(&mut sim, &mut m, &lib, class::RES_GOLD, 0, 1, [28, 20]).unwrap();
        m.objects[mine].data.resize(0x60, 0);
        m.objects[mine].data[0x3f] = 1;
        let cow = new_unit(&mut sim, &mut m, &lib, class::COW, 1, 1, [28, 28]).unwrap();
        g.cells[26 * g.side + 18] = 0x90 | 4 << 11;
        let site = new_unit(&mut sim, &mut m, &lib, kind, 1, 1, at).unwrap();
        m.objects[site].flags |= FLAG_CONSTRUCTION;
        let a = &mut sim.gameplay.actors[site];
        a.construction_total = 40;
        a.construction = 40;
        let men: Vec<usize> = [[18, 24], [20, 25], [22, 25]]
            .iter()
            .map(|&p| new_unit(&mut sim, &mut m, &lib, class::PEON, 1, 1, p).unwrap())
            .collect();
        for &i in &men {
            sim.gameplay.actors[i].intent = Some(Intent::Build(site));
        }
        let mut done = 0;
        for _ in 0..600 {
            ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
            if men.iter().all(|&i| sim.gameplay.actors[i].intent.is_none()) {
                done = sim.ticks;
                break;
            }
        }
        assert_ne!(done, 0, "class {kind}");
        // One of them gets another order and keeps to it.
        let stop = Request::command("stop", vec![men[2]]);
        issue(&mut sim, &mut m, &g, &lib, &c, &stop).unwrap();
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 150);
        assert!(men.iter().all(|&i| sim.gameplay.actors[i].intent.is_none()));
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 60);
        for &i in &men[..2] {
            let intent = sim.gameplay.actors[i].intent.clone();
            let works = match (kind, &intent) {
                (class::STORAGE, Some(Intent::Harvest(j))) => *j == mine,
                (class::LUMBER, Some(Intent::Chop(_))) => true,
                (class::FARM, Some(Intent::Harvest(j))) => *j == cow,
                _ => false,
            };
            assert!(works, "class {kind}: {intent:?}");
        }
        assert!(sim.gameplay.actors[men[2]].intent.is_none());
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn every_person_of_a_network_game_is_told_of_its_own_units() {
    let (_, lib, mut m, _, mut sim) = setup(1);
    m.network = true;
    let them = new_unit(&mut sim, &mut m, &lib, class::PEON, 2, 1, [30, 30]).unwrap();
    m.kingdoms[1].active = true;
    m.kingdoms[1].computer = false;
    for i in [1, them] {
        event(&mut sim, &m, &lib, 3, i, i);
        assert!(sim.sounds.iter().any(|s| s.object == i));
        tell(&mut sim, &m, m.objects[i].owner, "x".into());
    }
    assert_eq!(sim.gameplay.notices.len(), 1);
    assert_eq!(sim.gameplay.others_notices, [(2, "x".to_owned())]);
    let owners: Vec<u8> = sim.gameplay.events.iter().map(|e| e.owner).collect();
    assert_eq!(owners, [2, 1]);
    // A computer player hears nothing.
    m.kingdoms[1].computer = true;
    sim.sounds.clear();
    event(&mut sim, &m, &lib, 3, them, them);
    assert!(sim.sounds.is_empty());
}

/// Many cowherds and few cows, close together, sent to and fro, and cows that
/// die: nobody stays with the milk in hand, milks the air or walks in place.
#[test]
#[ignore = "Requires the installed original game archives"]
fn crowded_cowherds_never_get_stuck() {
    for seed in 0..6u64 {
        let (c, lib, mut m, mut g, mut sim) = setup(1);
        let mut state = seed * 7919 + 13;
        let mut draw = |n: usize| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) as usize % n
        };
        let gap = 2 + (seed % 3) as u16;
        let cells: Vec<[u16; 2]> = (0..4 + (seed % 4) as u16 * 3)
            .map(|k| [35 + (k % 4) * gap, 27 + (k / 4) * gap])
            .collect();
        let mut cows = pasture(&mut sim, &mut m, &lib, &cells);
        let men: Vec<usize> = (0..10)
            .map(|k| new_unit(&mut sim, &mut m, &lib, class::PEON, 1, 1, [34 + k, 46]).unwrap())
            .collect();
        let mut since = BTreeMap::new();
        for t in 0..4000u64 {
            if t % 300 == 0 {
                let some: Vec<usize> = (0..1 + draw(5)).map(|_| men[draw(10)]).collect();
                let k = draw(cows.len());
                let at = [m.objects[cows[k]].x, m.objects[cows[k]].y];
                let mut order = request("harvest", some, at, None);
                order.target = Some(cows[k]);
                issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
                if draw(4) == 0 {
                    let die = Request::command("die", vec![cows[k]]);
                    issue(&mut sim, &mut m, &g, &lib, &c, &die).unwrap();
                    cows[k] = new_unit(&mut sim, &mut m, &lib, class::COW, 1, 1, [36, 34]).unwrap();
                }
            }
            ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
            for &i in &men {
                let (o, a, pose) = (&m.objects[i], &sim.gameplay.actors[i], sim.objects[i].order);
                let near = a
                    .work_target
                    .is_some_and(|j| alive(&m.objects[j]) && distance(&lib, o, &m.objects[j]) <= 1);
                let at = [o.x, o.y];
                for (what, limit, on, same) in [
                    ("keeps its load", 100, a.cargo != [0; 4], (at, a.cargo)),
                    (
                        "walks in place",
                        40,
                        pose == OrderState::Moving,
                        (at, [0; 4]),
                    ),
                    (
                        "milks nothing",
                        3,
                        pose == OrderState::Working && !near,
                        ([0; 2], [0; 4]),
                    ),
                ] {
                    let start = since.entry((i, what)).or_insert((t, same));
                    if !on || start.1 != same {
                        *start = (t, same);
                    }
                    assert!(t - start.0 < limit, "{seed}: {i} {what} at {t}: {a:?}");
                }
            }
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn every_selected_priest_heals_and_blesses() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    m.game_rules.no_fog = true;
    m.rules[0].initial_researches.push("te_healing".into());
    m.rules[0].initial_researches.push("te_bless".into());
    let priests: Vec<usize> = (0..4)
        .map(|k| {
            let p = new_unit(&mut sim, &mut m, &lib, 18, 1, 1, [28 + 2 * k, 30]).unwrap();
            sim.objects[p].max_mana = 500;
            sim.objects[p].mana = 500;
            p
        })
        .collect();
    let hurt = new_unit(&mut sim, &mut m, &lib, class::FOOTMAN, 1, 1, [31, 33]).unwrap();
    m.objects[hurt].max_health = 2000;
    m.objects[hurt].health = 1;
    // One without mana goes too, and waits for it.
    sim.objects[priests[3]].mana = 0;
    let heals = |sim: &Simulation, i: usize| {
        matches!(&sim.gameplay.actors[i].intent,
            Some(Intent::Cast { key, target, .. }) if key == "spell_heal" && *target == Some(hurt))
    };
    for order in ["spell_heal", "context"] {
        for &p in &priests {
            finish(&mut sim, p);
        }
        let order = request(order, priests.clone(), [31, 33], Some(hurt));
        issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
        assert!(priests.iter().all(|&p| heals(&sim, p)));
    }
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 200);
    assert!(priests[..3].iter().all(|&p| sim.objects[p].mana < 500));
    assert!(m.objects[hurt].health > 1);
    let before: Vec<u16> = priests.iter().map(|&p| sim.objects[p].mana).collect();
    let order = request("spell_bless", priests[..3].to_vec(), [31, 32], None);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 200);
    for k in 0..3 {
        assert!(
            sim.objects[priests[k]].mana + 20 < before[k],
            "{k}: {} {}",
            sim.objects[priests[k]].mana,
            before[k]
        );
    }
    assert!(has_effect(&sim, hurt, effect::BLESS));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn trainees_go_on_with_another_dummy() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    m.game_rules.no_fog = true;
    m.rules[0].initial_researches.push("te_learning".into());
    let mut dummy = |sim: &mut Simulation, m: &mut MissionWorld, owner: u8, p: [u16; 2]| {
        let j = new_unit(sim, m, &lib, class::DUMMY, owner, 1, p).unwrap();
        m.objects[j].max_health = 60000;
        m.objects[j].health = 60000;
        j
    };
    let near = dummy(&mut sim, &mut m, 1, [30, 30]);
    let far = dummy(&mut sim, &mut m, 1, [40, 30]);
    let foe = dummy(&mut sim, &mut m, 2, [34, 36]);
    // More than fit round one of them.
    let units: Vec<usize> = (0..20)
        .map(|k| {
            let p = [24 + k % 5, 38 + k / 5];
            new_unit(&mut sim, &mut m, &lib, class::FOOTMAN, 1, 1, p).unwrap()
        })
        .collect();
    let order = request("context", units.clone(), [30, 30], Some(near));
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    let on = |sim: &Simulation, j: usize| {
        (units.iter())
            .filter(|&&u| sim.gameplay.actors[u].intent == Some(Intent::Attack(j)))
            .count()
    };
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 600);
    let first = on(&sim, near);
    assert!(
        first >= 6 && on(&sim, far) >= 6,
        "{first} {}",
        on(&sim, far)
    );
    assert_eq!(on(&sim, foe), 0);
    // It burns no more than a field does.
    m.objects[far].health = 6000;
    burn(&mut sim, &m, &lib, far);
    assert_eq!(sim.gameplay.actors[far].fire_level, 0);
    // One falls: its trainees go to the others with room, and those who
    // have learnt all they can stop.
    let third = dummy(&mut sim, &mut m, 1, [30, 24]);
    let learnt = *(units.iter())
        .find(|&&u| sim.gameplay.actors[u].intent == Some(Intent::Attack(near)))
        .unwrap();
    set_level(&mut sim, &mut m, &lib, learnt, 4);
    kill(&mut sim, &mut m, &g, &lib, near);
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 300);
    assert_eq!(on(&sim, near), 0);
    assert!(on(&sim, third) >= 5, "{}", on(&sim, third));
    assert_eq!(sim.gameplay.actors[learnt].intent, None);
    assert!(m.objects[third].health < 60000);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn mages_gather_the_mana_of_their_great_creatures() {
    for (civ, key, creature, cost) in [
        (1, "spell_spawnstonegolem", 16, 600u64),
        (2, "spell_spawnjin", 30, 300),
        (2, "spell_spawncarpet", 22, 500),
        (3, "spell_spawndragon", 32, 800),
    ] {
        let (c, lib, mut m, mut g, mut sim) = setup(civ);
        for r in ["te_stonegolem", "te_jin", "te_dragon", "te_magiccarpet"] {
            m.rules[0].initial_researches.push(r.into());
        }
        let mages: Vec<usize> = (0..2)
            .map(|k| {
                let p = [30 + 4 * k, 30];
                new_unit(&mut sim, &mut m, &lib, class::MAGE, 1, civ, p).unwrap()
            })
            .collect();
        assert_eq!(sim.objects[mages[0]].max_mana, 100);
        let order = request(key, mages.clone(), [32, 32], None);
        issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
        let called = |m: &MissionWorld| m.objects.iter().filter(|o| o.class == creature).count();
        // Two points a second from the hundred they have; they stand still.
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 200);
        let at = [m.objects[mages[0]].x, m.objects[mages[0]].y];
        let missing = (cost - 100) / 2 * 20;
        ticks(&mut sim, &mut m, &mut g, &lib, &c, missing - 400);
        assert!(mages.iter().all(|&i| gathering(&sim, i)), "{key}");
        assert_eq!(at, [m.objects[mages[0]].x, m.objects[mages[0]].y]);
        assert_eq!(called(&m), 0);
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 500);
        assert_eq!(called(&m), 2, "{key}");
        for &i in &mages {
            assert!(!gathering(&sim, i));
            assert!(sim.objects[i].mana < 40, "{}", sim.objects[i].mana);
        }
    }
}

/// A mage of civilization `civ` with all it takes for `key`, and houses.
fn summoner(
    civ: u8,
) -> (
    Catalog,
    ObjectLibrary,
    MissionWorld,
    MapGrid,
    Simulation,
    usize,
) {
    let (c, lib, mut m, g, mut sim) = setup(civ);
    m.game_rules.no_fog = true;
    for r in ["te_stonegolem", "te_jin", "te_dragon", "te_magiccarpet", "te_bat"] {
        m.rules[0].initial_researches.push(r.into());
    }
    let mage = new_unit(&mut sim, &mut m, &lib, class::MAGE, 1, civ, [30, 30]).unwrap();
    (c, lib, m, g, sim, mage)
}
const CREATURES: [(u8, &str, usize, u16, u32); 4] = [
    (1, "spell_spawnstonegolem", 16, 600, 120),
    (2, "spell_spawnjin", 30, 300, 80),
    (2, "spell_spawncarpet", 22, 500, 80),
    (3, "spell_spawndragon", 32, 800, 80),
];

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_great_creature_costs_its_gold_and_mana_and_comes_once() {
    for (civ, key, creature, mana, gold) in CREATURES {
        let (c, lib, mut m, mut g, mut sim, mage) = summoner(civ);
        sim.objects[mage].max_mana = mana;
        sim.objects[mage].mana = mana - 2;
        let had = m.kingdoms[0].resources;
        let (pop, ..) = population_parts(&m, &lib, 1);
        let order = request(key, vec![mage], [32, 32], None);
        issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
        // The order alone costs nothing; giving it again neither.
        assert_eq!(m.kingdoms[0].resources, had);
        issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
        let of = |m: &MissionWorld| -> Vec<usize> {
            (0..m.objects.len())
                .filter(|&k| m.objects[k].class == creature)
                .collect()
        };
        let mut born = None;
        for _ in 0..400 {
            ticks(&mut sim, &mut m, &mut g, &lib, &c, 1);
            if born.is_none() && !of(&m).is_empty() {
                born = Some(sim.ticks);
                let k = of(&m)[0];
                // It comes out under the original's `spawn`, a second long,
                // and with the voice of `@summon_spell`.
                assert_eq!(sim.gameplay.actors[k].action_image, "spawn", "{key}");
                assert_eq!(sim.gameplay.actors[k].appearing_until, sim.ticks + 20);
                assert_eq!(sim.objects[k].order, OrderState::Appearing);
                assert!(sim.sounds.iter().any(|s| s.property.contains("summon")), "{key}");
                assert!(sim.objects[mage].mana <= 1, "left without mana");
            }
        }
        assert!(born.is_some(), "{key}");
        let creatures = of(&m);
        assert_eq!(creatures.len(), 1, "{key}: one and no more");
        let x = &m.objects[creatures[0]];
        assert_eq!((x.owner, alive(x)), (1, true));
        assert!(m.commands_at(creatures[0]), "at the player's orders");
        assert_eq!(had[0] - m.kingdoms[0].resources[0], gold, "{key}");
        assert_eq!(had[1..], m.kingdoms[0].resources[1..]);
        assert_eq!(population_parts(&m, &lib, 1).0, pop + 1);
        assert!(sim.gameplay.actors[mage].intent.is_none());
        // It obeys.
        issue(
            &mut sim,
            &mut m,
            &g,
            &lib,
            &c,
            &request("move", creatures.clone(), [45, 45], None),
        )
        .unwrap();
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 600);
        assert_eq!([m.objects[creatures[0]].x, m.objects[creatures[0]].y], [45, 45]);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn a_stopped_or_killed_mage_has_spent_nothing() {
    for (civ, key, creature, mana, _) in CREATURES {
        for dies in [false, true] {
            // Stopped while it gathers, and in the middle of the casting.
            for casting in [false, true] {
                let (c, lib, mut m, mut g, mut sim, mage) = summoner(civ);
                sim.objects[mage].max_mana = mana;
                sim.objects[mage].mana = if casting { mana } else { mana / 2 };
                let had = m.kingdoms[0].resources;
                let order = request(key, vec![mage], [32, 32], None);
                issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
                ticks(&mut sim, &mut m, &mut g, &lib, &c, 4);
                assert_eq!(gathering(&sim, mage), !casting);
                assert_eq!(sim.objects[mage].order == OrderState::Casting, casting);
                let mana = sim.objects[mage].mana;
                if dies {
                    m.objects[mage].health = 0;
                    kill(&mut sim, &mut m, &g, &lib, mage);
                } else {
                    let stop = request("stop", vec![mage], [30, 30], None);
                    issue(&mut sim, &mut m, &g, &lib, &c, &stop).unwrap();
                    assert!(!gathering(&sim, mage));
                }
                ticks(&mut sim, &mut m, &mut g, &lib, &c, 400);
                assert!(m.objects.iter().all(|o| o.class != creature), "{key}");
                assert_eq!(m.kingdoms[0].resources, had, "{key}");
                if !dies {
                    assert!(sim.objects[mage].mana >= mana, "{key}");
                }
            }
        }
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn creatures_ask_for_gold_and_for_a_place_in_the_population() {
    for (civ, key, creature, mana, gold) in CREATURES {
        let (c, lib, mut m, mut g, mut sim, mage) = summoner(civ);
        sim.objects[mage].max_mana = mana;
        sim.objects[mage].mana = mana;
        let order = request(key, vec![mage], [32, 32], None);
        let count = |m: &MissionWorld| m.objects.iter().filter(|o| o.class == creature).count();
        // Without the gold the order is refused, with the game's message.
        m.kingdoms[0].resources[0] = gold - 1;
        let e = issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap_err();
        assert_eq!(e, c.notres[0]);
        m.kingdoms[0].resources[0] = 1000;
        // Nor with the population full.
        let (pop, _, _) = population_parts(&m, &lib, 1);
        m.population_limit.insert(1, pop as _);
        let sum = housing_sum(&m, &lib, 1);
        m.population_base.insert(1, sum as _);
        assert!(issue(&mut sim, &mut m, &g, &lib, &c, &order).is_err());
        // Filled up while the mage was at it: it waits, and calls it as soon
        // as there is a place.
        m.population_limit.remove(&1);
        issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
        m.population_limit.insert(1, pop as _);
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 200);
        assert_eq!(count(&m), 0, "{key}");
        assert_eq!(m.kingdoms[0].resources[0], 1000);
        assert!(sim.gameplay.actors[mage].intent.is_some());
        m.population_limit.remove(&1);
        ticks(&mut sim, &mut m, &mut g, &lib, &c, 200);
        assert_eq!(count(&m), 1, "{key}");
        assert_eq!(m.kingdoms[0].resources[0], 1000 - gold);
    }
    // Bats: one for every 25 mana, as many as there are places for.
    let (c, lib, mut m, mut g, mut sim, mage) = summoner(1);
    sim.objects[mage].mana = 100;
    let order = request("spell_spawnbat", vec![mage], [32, 32], None);
    issue(&mut sim, &mut m, &g, &lib, &c, &order).unwrap();
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 100);
    assert_eq!(m.objects.iter().filter(|o| o.class == 15).count(), 4);
}
