//! The rules the host of a network game chooses in its settings: the limit
//! of catapults, magic, sharing resources, towers in the population limit
//! and the assistant of the computer.

use super::ai;
use super::cheats::Cheat;
use super::tests::setup;
use super::*;

/// The order that builds `class`, on the menu of the peasants of `civ`.
fn building(c: &Catalog, lib: &ObjectLibrary, m: &MissionWorld, class: usize) -> String {
    c.orders
        .section_names()
        .find(|key| {
            c.action(key).starts_with("build ")
                && c.class_name(key) == CLASSES[class]
                && c.permitted(key, &m.objects[1], lib)
        })
        .unwrap()
        .to_owned()
}
fn build(
    sim: &mut Simulation,
    m: &mut MissionWorld,
    g: &MapGrid,
    lib: &ObjectLibrary,
    c: &Catalog,
    class: usize,
    cell: [u16; 2],
) -> std::result::Result<String, String> {
    let request = Request {
        order: building(c, lib, m, class),
        selected: vec![1],
        cell: Some(cell),
        ..Default::default()
    };
    issue(sim, m, g, lib, c, &request)
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn without_the_limit_a_player_has_as_many_catapults_as_it_pays() {
    let (c, lib, mut m, mut g, mut sim) = setup(1);
    m.network = true;
    m.game_rules.siege_limit = false;
    sync(&mut sim, &mut m, &lib);
    m.population_limit.insert(1, 100);
    m.population_base.insert(1, 0);
    let shop = new_unit(&mut sim, &mut m, &lib, class::WORKSHOP, 1, 1, [30, 30]).unwrap();
    for class in [21, 20, 19, 21] {
        ai::produce(&mut sim, &m, &c, shop, JobKind::Train(class), [0; 4]);
    }
    for _ in 0..20 * 400 {
        let tick = Duration::from_millis(TICK_MS);
        advance(&mut sim, &mut m, &mut g, &lib, &c, tick, 10, false);
    }
    assert_eq!(siege_count(&m, 1), 4);
    assert!(sim.gameplay.actors[shop].jobs.is_empty());
    assert!((19..=21).all(|class| !siege_full(&m, 1, class)));
    // With it, two are enough.
    m.game_rules.siege_limit = true;
    assert!((19..=21).all(|class| siege_full(&m, 1, class)));
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn without_magic_nobody_builds_a_mage_tower() {
    for civ in 1..=3 {
        let (c, lib, mut m, g, mut sim) = setup(civ);
        sync(&mut sim, &mut m, &lib);
        sim.fog.explore_all();
        // Not even who needs no research.
        m.cheats.no_tech = u8::MAX;
        m.game_rules.magic = false;
        let tower = class::MAGETOWER;
        let refused = build(&mut sim, &mut m, &g, &lib, &c, tower, [20, 20]);
        assert_eq!(refused, Err(no_magic()), "{civ}");
        assert!(!m.objects.iter().any(|o| o.class == tower));
        // One the map brings makes no mages and studies nothing.
        let old = new_unit(&mut sim, &mut m, &lib, tower, 1, civ, [30, 30]).unwrap();
        let orders: Vec<String> = c
            .orders
            .section_names()
            .filter(|key| {
                let action = c.action(key);
                ["create ", "technology ", "research ", "upgrade "]
                    .iter()
                    .any(|a| action.starts_with(a))
                    && c.permitted(key, &m.objects[old], &lib)
            })
            .map(str::to_owned)
            .collect();
        assert!(!orders.is_empty());
        for order in orders {
            let refused = c.available(&order, &m.objects[old], &m, false);
            assert_eq!(refused, Err(no_magic()), "{civ}: {order}");
        }
        for class in [class::MAGETOWER, class::MAGE] {
            assert!(m.left_out(CLASSES[class]));
            let request = Request {
                order: "cheat".into(),
                cell: Some([45, 45]),
                cheat: Some(Cheat::Spawn {
                    class,
                    civ,
                    owner: 1,
                }),
                ..Default::default()
            };
            assert!(issue(&mut sim, &mut m, &g, &lib, &c, &request).is_err());
        }
        // The rest of the buildings stay, and with magic so does the tower.
        build(&mut sim, &mut m, &g, &lib, &c, class::FARM, [14, 14]).unwrap();
        m.game_rules.magic = true;
        build(&mut sim, &mut m, &g, &lib, &c, tower, [20, 20]).unwrap();
        assert!(m.objects.iter().any(|o| o.class == tower && o.x == 20));
    }
}

/// The buildings of the peasant's menu are the original's, but for the
/// mage tower; the menu of a tower the map brings keeps no spell to study.
#[test]
#[ignore = "Requires the installed original game archives"]
fn without_magic_the_menus_have_no_mage_tower() {
    let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
    let skin = crate::hud::HudSkin::load(&assets).unwrap();
    let locale = crate::assets::Ini::default();
    for (civ, menu) in [(1, "e_guilds"), (2, "r_guilds"), (3, "a_guilds")] {
        let (_, lib, mut m, _, mut sim) = setup(civ);
        sync(&mut sim, &mut m, &lib);
        let old = new_unit(&mut sim, &mut m, &lib, class::MAGETOWER, 1, civ, [30, 30]).unwrap();
        m.simulation = Some(sim);
        let orders = |m: &MissionWorld, i: usize, menu: Option<&str>| {
            let state = crate::hud::HudState {
                selected: vec![i],
                command_menu: menu.map(str::to_owned),
                ..Default::default()
            };
            crate::hud::commands(&skin, &locale, &state, m, &lib)
                .into_iter()
                .map(|c| c.order)
                .collect::<Vec<_>>()
        };
        let with = orders(&m, 1, Some(menu));
        let studies = orders(&m, old, None).len();
        m.game_rules.magic = false;
        let without = orders(&m, 1, Some(menu));
        let left: Vec<_> = with.iter().filter(|o| !without.contains(o)).collect();
        assert!(left.len() == 1 && left[0].contains("magetower"), "{left:?}");
        assert!(orders(&m, old, None).len() < studies);
    }
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn who_does_not_share_sends_no_tribute_either() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    m.diplomacy[1] = 0x47;
    m.diplomacy[8] = 0x47;
    let tribute = Request {
        order: "tribute".into(),
        target: Some(2),
        amount: 500,
        ..Default::default()
    };
    assert_ne!(relation(&m, 1, 2) & 2, 0);
    m.game_rules.share_resources = false;
    assert_eq!(relation(&m, 1, 2), 0x45);
    assert!(issue(&mut sim, &mut m, &g, &lib, &c, &tribute).is_err());
    assert_eq!(m.kingdoms[0].resources, [10000; 4]);
    m.game_rules.share_resources = true;
    issue(&mut sim, &mut m, &g, &lib, &c, &tribute).unwrap();
    assert_eq!(m.kingdoms[0].resources.iter().sum::<u32>(), 39_500);
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn towers_take_places_of_the_population_limit() {
    let (c, lib, mut m, g, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    sim.fog.explore_all();
    m.cheats.no_tech = u8::MAX;
    m.game_rules.population = 5;
    let cap = population_parts(&m, &lib, 1).2;
    for x in [30, 34] {
        new_unit(&mut sim, &mut m, &lib, class::TOWER_WOOD, 1, 1, [x, 30]).unwrap();
    }
    assert_eq!(population_parts(&m, &lib, 1).2, cap);
    m.game_rules.towers_pop = true;
    assert_eq!(population_parts(&m, &lib, 1).2, cap - 2);
    // The three peasants and the two towers fill the five places.
    assert_eq!(cap, 5);
    let full = build(&mut sim, &mut m, &g, &lib, &c, class::TOWER_WOOD, [20, 20]);
    assert_eq!(full, Err(c.poplimit[1].clone()));
    build(&mut sim, &mut m, &g, &lib, &c, class::FARM, [14, 14]).unwrap();
}

#[test]
#[ignore = "Requires the installed original game archives"]
fn without_the_assistant_nobody_commands_the_computer() {
    let (_, lib, mut m, _, mut sim) = setup(1);
    sync(&mut sim, &mut m, &lib);
    m.game_rules.ai_assist = false;
    assert!(ai::chat(&mut sim, &m, "AI full").is_err());
    // What is not a command is said as always.
    ai::chat(&mut sim, &m, "hola").unwrap();
}
