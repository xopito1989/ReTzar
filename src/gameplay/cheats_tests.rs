//! The cheat panel's commands against the original's handler (0x424140).

use super::cheats::{Cheat, Kind, next_map, pertinent, researches_left};
use super::tests::setup;
use super::*;

fn cheat(cheat: Cheat, selected: Vec<usize>) -> Request {
    Request {
        order: "cheat".into(),
        selected,
        cheat: Some(cheat),
        ..Default::default()
    }
}

fn ticks(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    g: &mut MapGrid,
    lib: &ObjectLibrary,
    c: &Catalog,
    n: u64,
) {
    for _ in 0..n {
        advance(sim, m, g, lib, c, Duration::from_millis(TICK_MS), 10, false);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn resources_population_fog_and_time_as_the_original_commands() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    assert!(!m.cheater);
    // 0x424277: «dvaleva» gives 10 000 of each resource, «petleva» the
    // same five times; either marks the player a cheater (0x4240e0).
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Resources(1), vec![]),
    )
    .unwrap();
    assert!(m.cheater);
    assert_eq!(m.kingdoms[0].resources, [20000; 4]);
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Resources(5), vec![]),
    )
    .unwrap();
    assert_eq!(m.kingdoms[0].resources, [70000; 4]);
    assert_eq!(m.kingdoms[1].resources, [10000; 4]);
    // 0x424530: housing and cap at 1000; a later Supply Storage adds its
    // quarter of the game's limit to the cap (0x4d3819).
    assert!(pertinent(&m, &lib, Kind::NoPop));
    issue(&mut sim, &mut m, &g, &lib, &c, &cheat(Cheat::NoPop, vec![])).unwrap();
    let (_, housing, cap) = population_parts(&m, &lib, 1);
    assert_eq!((housing, cap), (1000, 1000));
    assert!(!pertinent(&m, &lib, Kind::NoPop));
    finish_research(&mut sim, &mut m, &lib, 1, "te_supplystorage");
    assert_eq!(population_parts(&m, &lib, 1).2, 1000 + 200 * 25 / 100);
    // 0x4424d0, 0x442420: the fog goes, the map is explored; done once.
    assert!(pertinent(&m, &lib, Kind::NoFog));
    issue(&mut sim, &mut m, &g, &lib, &c, &cheat(Cheat::NoFog, vec![])).unwrap();
    assert!(m.game_rules.no_fog && !pertinent(&m, &lib, Kind::NoFog));
    m.simulation = Some(sim.clone());
    assert!(pertinent(&m, &lib, Kind::Reveal));
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Reveal, vec![]),
    )
    .unwrap();
    assert!(sim.fog.explored_vertices.iter().all(|&e| e));
    m.simulation = Some(sim.clone());
    assert!(!pertinent(&m, &lib, Kind::Reveal));
    m.simulation = None;
    // 0x42465a → 0x42b520: the day clock to the hour.
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Time(14 * 60), vec![]),
    )
    .unwrap();
    assert_eq!(sim.clock_minutes(), 14 * 60);
    // King of the Hill with «molte» resources keeps every stock: nothing
    // to give.
    m.game_rules.game_type = 1;
    m.game_rules.resource_level = 2;
    assert!(!pertinent(&m, &lib, Kind::Resources));
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Resources(1), vec![]),
    )
    .unwrap();
    assert_eq!(m.kingdoms[0].resources, [70000; 4]);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_selection_turns_god_changes_kingdom_and_is_usurped_or_watched() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    let enemy = new_unit(&mut sim, &mut m, &lib, class::PEON, 2, 1, [40, 40]).unwrap();
    sim.refresh_visibility(&m, None);
    // The objects' commands wait for the object clicked after them.
    assert!(pertinent(&m, &lib, Kind::God));
    // 0x4245e3: flag 0x200 on, then off, for each selected object.
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::God, vec![1, 2]),
    )
    .unwrap();
    assert!(m.objects[1].flags & FLAG_GOD != 0 && m.objects[2].flags & FLAG_GOD != 0);
    issue(&mut sim, &mut m, &g, &lib, &c, &cheat(Cheat::God, vec![1])).unwrap();
    assert!(m.objects[1].flags & FLAG_GOD == 0 && m.objects[2].flags & FLAG_GOD != 0);
    // 0x424774: the player commands an enemy unit, then no more; its own
    // peasant it gives up.
    assert!(!m.commands(&m.objects[enemy]));
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Usurp, vec![enemy]),
    )
    .unwrap();
    assert!(m.commands(&m.objects[enemy]));
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Usurp, vec![enemy]),
    )
    .unwrap();
    assert!(!m.commands(&m.objects[enemy]));
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Usurp, vec![3]),
    )
    .unwrap();
    assert_eq!(m.objects[3].control[0], 2);
    assert!(!m.commands(&m.objects[3]));
    // 0x4247fd: the player sees what the enemy unit sees (+0xa4 = 1).
    assert!(!sim.visible(&m.objects[enemy]));
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Spy, vec![enemy]),
    )
    .unwrap();
    assert_eq!(m.objects[enemy].sight[0], 1);
    assert!(sim.visible(&m.objects[enemy]));
    // 0x42436e: the selected peasant goes to kingdom 2 (vt+0x274).
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Kingdom(2), vec![2]),
    )
    .unwrap();
    assert_eq!(m.objects[2].owner, 2);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn instant_building_no_requirements_hunt_relations_and_discoveries() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    // 0x424404: a bit of kingdom 1's relation toward 2, set then cleared.
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(
            Cheat::Relation {
                from: 1,
                to: 2,
                bit: 1,
                set: true,
            },
            vec![],
        ),
    )
    .unwrap();
    assert_eq!(m.diplomacy[1] & 2, 2);
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(
            Cheat::Relation {
                from: 1,
                to: 2,
                bit: 1,
                set: false,
            },
            vec![],
        ),
    )
    .unwrap();
    assert_eq!(m.diplomacy[1] & 2, 0);
    // 0x494bbf: «notech» lets a forbidden unit be trained.
    m.rules[0].forbidden_units = vec!["peon".into()];
    assert!(
        issue(
            &mut sim,
            &mut m,
            &g,
            &lib,
            &c,
            &Request::command("e_peon", vec![0])
        )
        .is_err()
    );
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::NoTech, vec![]),
    )
    .unwrap();
    assert!(m.no_tech(1) && m.no_tech(2));
    // 0x41f113: «buildozer» ends the step at its first tick.
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::InstantBuild, vec![]),
    )
    .unwrap();
    let count = m.objects.len();
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &Request::command("e_peon", vec![0]),
    )
    .unwrap();
    ticks(&mut sim, &mut m, &mut g, &lib, &c, 3);
    assert_eq!(m.objects.len(), count + 1);
    // 0x4246ed: the units of kingdom 10 leave the map.
    let bear = new_unit(&mut sim, &mut m, &lib, 26, DISCORD_OWNER, 0, [50, 50]).unwrap();
    m.simulation = Some(sim.clone());
    assert!(pertinent(&m, &lib, Kind::Hunt));
    m.simulation = None;
    issue(&mut sim, &mut m, &g, &lib, &c, &cheat(Cheat::Hunt, vec![])).unwrap();
    assert!(m.objects[bear].flags & FLAG_INACTIVE != 0);
    // 0x424886: a research completed at once; an unknown name does nothing.
    let left = researches_left(&c, &lib, &m);
    let first = left.first().cloned().expect("a research to discover");
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &cheat(Cheat::Discover(first.clone()), vec![]),
    )
    .unwrap();
    assert!(m.rules[0].initial_researches.contains(&first));
    assert!(!researches_left(&c, &lib, &m).contains(&first));
    assert!(
        issue(
            &mut sim,
            &mut m,
            &g,
            &lib,
            &c,
            &cheat(Cheat::Discover("te_none".into()), vec![])
        )
        .is_err()
    );
    // «next» belongs to a campaign map whose scripts name one.
    assert!(next_map(&m).is_none() && !pertinent(&m, &lib, Kind::Next));
    m.campaign = true;
    m.script.actions.push(crate::script::Named {
        name: "fine".into(),
        value: crate::script::Action::LoadMap("CAMPAIGN\\NEXT.TZM".into()),
    });
    assert_eq!(next_map(&m), Some("CAMPAIGN\\NEXT.TZM"));
    assert!(pertinent(&m, &lib, Kind::Next));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn spawned_units_stand_where_clicked_and_buildings_come_built() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    let spawn_for = |class, civ, owner, cell| Request {
        cell: Some(cell),
        ..cheat(Cheat::Spawn { class, civ, owner }, vec![])
    };
    let spawn = |class, civ, cell, _: Vec<usize>| spawn_for(class, civ, 1, cell);
    // A unit on the cell clicked, of the player's kingdom.
    let count = m.objects.len();
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &spawn(3, 2, [30, 30], vec![]),
    )
    .unwrap();
    let footman = &m.objects[count];
    assert_eq!(
        (
            footman.class,
            footman.owner,
            footman.civilization,
            [footman.x, footman.y]
        ),
        (3, 1, 2, [30, 30])
    );
    // A building around the pointer, built at once at no price.
    let before = m.kingdoms[0].resources;
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &spawn(45, 1, [40, 20], vec![]),
    )
    .unwrap();
    let barrack = &m.objects[count + 1];
    assert!(barrack.class == 45 && barrack.flags & FLAG_CONSTRUCTION == 0);
    assert_eq!(barrack.health, barrack.max_health);
    let [w, h] = footprint(&lib, barrack);
    assert_eq!(
        [barrack.x, barrack.y],
        [40 - (w / 2) as u16, 20 - (h / 2) as u16]
    );
    assert_eq!(m.kingdoms[0].resources, before);
    // The panel names the kingdom.
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &spawn_for(4, 1, 2, [52, 52]),
    )
    .unwrap();
    assert_eq!(m.objects.last().unwrap().owner, 2);
    // A house counts for the population at once.
    let (_, housing, _) = population_parts(&m, &lib, 1);
    issue(
        &mut sim,
        &mut m,
        &g,
        &lib,
        &c,
        &spawn(66, 1, [60, 20], vec![]),
    )
    .unwrap();
    assert!(population_parts(&m, &lib, 1).1 > housing);
    // A place its site test refuses puts nothing (on the castle).
    let count = m.objects.len();
    assert!(issue(&mut sim, &mut m, &g, &lib, &c, &spawn(3, 1, [6, 6], vec![])).is_err());
    assert_eq!(m.objects.len(), count);
}
/// The names the guide of tzaronline.com gives for «discover» and «spawn».
const TECHNOLOGIES: &[&str] = &[
    "te_halberd",
    "te_magiccarpet",
    "te_supplystorage",
    "te_gambling",
    "te_learning",
    "te_longbow",
    "te_platearmor",
    "te_scalearmor",
    "te_architecture",
    "te_warfare",
    "te_crossbow",
    "te_banking",
    "te_bless",
    "te_witchcrafts",
    "te_buddhism",
    "te_bushido",
    "te_horsemanship",
    "te_stoneplus",
    "te_armoredchariot",
    "te_mapmaking",
    "te_scimitar",
    "te_concentration",
    "te_freeze",
    "te_turntostone",
    "te_chainmail",
    "te_crusade",
    "te_cowpoaching",
    "te_healing",
    "te_berserk",
    "te_artofriding",
    "te_livestock",
    "te_mastery",
    "te_dragon",
    "te_ridinghorses",
    "te_slavery",
    "te_espionage",
    "te_tactics",
    "te_fame",
    "te_fanaticism",
    "te_feudalism",
    "te_philosophy",
    "te_orefloatation",
    "te_jin",
    "te_stonegolem",
    "te_greatwall",
    "te_heroesquest",
    "te_heroism",
    "te_temperiron",
    "te_honor",
    "te_tradetaxes",
    "te_engineering",
    "te_inquisition",
    "te_invisibility",
    "te_janissary",
    "te_jihad",
    "te_jewelry",
    "te_kungfu",
    "te_suntzubook",
    "te_nobility",
    "te_rainoffire",
    "te_medicine",
    "te_meditation",
    "te_mercenaries",
    "te_goldplus",
    "te_bat",
    "te_necromancy",
    "te_ninjas",
    "te_seafood",
    "te_rocketarrow",
    "te_gunpowder",
    "te_bodybuilding",
    "te_chemistry",
    "te_flamebolt",
    "te_lightning",
    "te_irrigation",
    "te_whirlpool",
    "te_fields",
    "te_traderoutes",
    "te_woodplus",
    "te_bribery",
    "te_siegetactics",
    "te_landingtactics",
    "te_tournaments",
    "te_cannontower",
    "te_usury",
    "te_magicvision",
];
const SPAWNS: &[&str] = &[
    "academy",
    "eagle",
    "carpet",
    "storage",
    "archer",
    "horse_archer",
    "longbowman",
    "catapult",
    "fishpatch",
    "fishing_boat",
    "heavy_cavalry",
    "knight",
    "tcguild",
    "peon",
    "chariot",
    "house",
    "castle",
    "evilcastle",
    "ballista",
    "hcatapult",
    "cathedral",
    "crusadeanchor",
    "crusader",
    "barrack",
    "field",
    "dragon",
    "wall_wood",
    "dwarf",
    "spy",
    "skeleton",
    "stable",
    "ghost",
    "galleon",
    "hulk",
    "bird",
    "jinn",
    "troll",
    "xebec",
    "mosque",
    "farm",
    "jihad_warrior",
    "blacksmith",
    "footman",
    "enichar",
    "pikeman",
    "mage",
    "market",
    "monk",
    "dummy",
    "wall_stone",
    "bat",
    "ninja",
    "ork",
    "res_gold",
    "bear",
    "res_stone",
    "bridge",
    "gate_wood",
    "gate_stone",
    "magicgateway",
    "harbor",
    "outpost",
    "priest",
    "horse_samurai",
    "lumber",
    "shaolinn",
    "maceman",
    "tavern",
    "workshop",
    "magicworkshop",
    "tower_stone2",
    "tower_wood2",
    "tower_stone",
    "tower_rocket",
    "magetower",
    "tower_wood",
    "cow",
];

#[test]
#[ignore = "Requires the installed original game archives"]
fn every_name_of_the_guide_is_known() {
    use super::cheats::codes::{Code, parse};
    let (c, lib, _, _, _) = setup(1);
    let trees: Vec<_> = (1..=3).map(|k| ai::tree::names(&c, &lib, k)).collect();
    let mut wrong = Vec::new();
    for name in TECHNOLOGIES {
        let Some(Ok(Code::Order(Cheat::Discover(name)))) = parse(&format!("hmdiscover {name}"))
        else {
            panic!("{name}");
        };
        let known = c
            .technologies
            .section_names()
            .any(|s| s.eq_ignore_ascii_case(&name));
        if !known || !trees.iter().any(|t| t.contains(&name)) {
            wrong.push(name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
    // Each unit and building stands on the map, for any civilization.
    for name in SPAWNS {
        let Some(Ok(Code::Spawn(class))) = parse(&format!("hmspawn {name}")) else {
            panic!("{name}");
        };
        for own in 1..=3 {
            let (c, lib, mut m, mut g, mut sim) = setup(own);
            // A lake with a shore for the ships, the harbour and the fish.
            for y in 24..64 {
                let kind = if y == 24 { 0x10 } else { 0 };
                g.cells[y * 64 + 32..y * 64 + 64].fill(kind);
            }
            sync(&mut sim, &mut m, &lib);
            let (civ, owner) = cheats::spawn_for(&lib, class, own, 1);
            let count = m.objects.len();
            let request = |x, y| Request {
                cell: Some([x, y]),
                ..cheat(Cheat::Spawn { class, civ, owner }, vec![])
            };
            // Ships, bridges and harbours want water: anywhere will do.
            let side = g.side as u16;
            let put = (0..side * side).step_by(7).any(|n| {
                issue(&mut sim, &mut m, &g, &lib, &c, &request(n % side, n / side)).is_ok()
            });
            if !put {
                wrong.push(format!("{name} ({own})"));
                continue;
            }
            assert_eq!(m.objects[count].class, class, "{name}");
            ticks(&mut sim, &mut m, &mut g, &lib, &c, 40);
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn over_the_network_nobody_cheats_until_every_player_agrees() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    m.network = true;
    for k in 0..2 {
        (m.kingdoms[k].active, m.kingdoms[k].computer) = (true, false);
    }
    for k in 2..m.kingdoms.len() {
        m.kingdoms[k].active = false;
    }
    let give = |sim: &mut Simulation, m: &mut MissionWorld, k: u8, what: Cheat| {
        m.acting = Some(k);
        let result = issue(sim, m, &g, &lib, &c, &cheat(what, vec![]));
        m.acting = None;
        result
    };
    let before = m.kingdoms.iter().map(|k| k.resources).collect::<Vec<_>>();
    assert!(give(&mut sim, &mut m, 1, Cheat::Resources(1)).is_err());
    give(&mut sim, &mut m, 1, Cheat::Agree).unwrap();
    give(&mut sim, &mut m, 1, Cheat::Agree).unwrap();
    assert!(give(&mut sim, &mut m, 1, Cheat::Resources(1)).is_err());
    assert!(give(&mut sim, &mut m, 2, Cheat::NoFog).is_err());
    assert_eq!(
        before,
        m.kingdoms.iter().map(|k| k.resources).collect::<Vec<_>>()
    );
    assert!(!m.cheater);
    give(&mut sim, &mut m, 2, Cheat::Agree).unwrap();
    // Each cheat is for who types it.
    give(&mut sim, &mut m, 2, Cheat::Resources(1)).unwrap();
    assert_eq!(m.kingdoms[0].resources, before[0]);
    assert_eq!(m.kingdoms[1].resources, before[1].map(|n| n + 10_000));
    for what in [
        Cheat::NoFog,
        Cheat::Reveal,
        Cheat::NoTech,
        Cheat::InstantBuild,
    ] {
        give(&mut sim, &mut m, 2, what).unwrap();
    }
    assert!(m.no_fog(2) && !m.no_fog(1) && m.no_tech(2) && !m.no_tech(1));
    assert!(m.instant_build(2) && !m.instant_build(1));
    assert_eq!(m.cheats.used, 2);
    let seen = |sim: &mut Simulation, m: &mut MissionWorld, k: u8| {
        m.viewer = Some(k);
        let mut own = sim.clone();
        own.fog = crate::simulation::Fog::new(sim.fog.side);
        own.look(m, None);
        m.viewer = None;
        own.fog.visible_vertices.iter().all(|&v| v)
    };
    assert!(seen(&mut sim, &mut m, 2) && !seen(&mut sim, &mut m, 1));
    // The simulation itself keeps the first kingdom's fog.
    sim.look(&m, None);
    assert!(!sim.fog.explored_vertices.iter().all(|&v| v));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn the_third_catapult_waits_finished_until_one_is_lost() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    m.population_limit.insert(1, 100);
    m.population_base.insert(1, 0);
    let shop = new_unit(&mut sim, &mut m, &lib, class::WORKSHOP, 1, 1, [30, 30]).unwrap();
    // Any two kinds count together; the other kingdom's do not.
    let first = new_unit(&mut sim, &mut m, &lib, 21, 1, 1, [40, 40]).unwrap();
    new_unit(&mut sim, &mut m, &lib, 20, 2, 1, [50, 40]).unwrap();
    new_unit(&mut sim, &mut m, &lib, 20, 2, 1, [50, 44]).unwrap();
    for class in [20, 19] {
        ai::produce(&mut sim, &m, &c, shop, JobKind::Train(class), [0; 4]);
    }
    let mut run = |sim: &mut Simulation, m: &mut MissionWorld| {
        ticks(sim, m, &mut g, &lib, &c, 20 * 200);
    };
    run(&mut sim, &mut m);
    assert_eq!(siege_count(&m, 1), 2);
    let jobs = &sim.gameplay.actors[shop].jobs;
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].remaining, 0, "done, it waits");
    assert!(sim.gameplay.actors[shop].production_blocked.is_some());
    assert_eq!(
        (sim.gameplay.notices.iter())
            .filter(|n| **n == siege_refusal())
            .count(),
        1
    );
    // Nor does «spawn» go beyond them.
    let one_more = Request {
        cell: Some([45, 45]),
        ..cheat(
            Cheat::Spawn {
                class: 19,
                civ: 1,
                owner: 1,
            },
            vec![],
        )
    };
    let (c2, lib2, _, g2, _) = setup(1);
    assert!(issue(&mut sim, &mut m, &g2, &lib2, &c2, &one_more).is_err());
    vanish(&mut sim, &mut m, first);
    assert_eq!(siege_count(&m, 1), 1);
    run(&mut sim, &mut m);
    assert_eq!(siege_count(&m, 1), 2);
    assert!(sim.gameplay.actors[shop].jobs.is_empty());
    assert!(sim.gameplay.actors[shop].production_blocked.is_none());
    // A mission with a script keeps its own numbers, unless it is played
    // over the network.
    assert!(siege_full(&m, 1, 19));
    m.script.rules.push(crate::script::Rule {
        name: "Start".into(),
        condition: "1".into(),
        actions: vec![],
    });
    assert!(!siege_full(&m, 1, 19));
    m.network = true;
    assert!(siege_full(&m, 1, 19));
}
