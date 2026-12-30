use super::*;
use crate::{assets::GameAssets, game, gameplay::Request, terrain::Climate, world::ObjectLibrary};

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("retzar-replay-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
fn recording(ticks: u64) -> Recording {
    Recording {
        meta: Meta {
            version: "1".into(),
            protocol: 1,
            title: "Prova".into(),
            selection: Selection::Random { side: 128, seed: 7 },
            scenario: None,
            setup: None,
            network: false,
            viewer: None,
            speed: 10,
            ticks,
            played_ms: None,
        },
        events: vec![(3, Event::Order(None, Order::Reply(1)))],
        checks: vec![(400, u64::MAX)],
    }
}

#[test]
fn a_replay_is_written_listed_kept_and_deleted() {
    let root = folder("files");
    assert!(list(&root).is_empty());
    write(&path(&root, LAST).unwrap(), &recording(1200)).unwrap();
    // The original's own demos and damaged files are left out.
    std::fs::write(root.join("Demos/viejo.wdm"), b"another format, long enough").unwrap();
    assert_eq!(
        keep(&root, " La <gran> partida. ").unwrap(),
        "La gran partida"
    );
    assert_eq!(keep(&root, "TZAR").unwrap(), "TZAR 2");
    // Without a usable name, one of its own; never over another.
    let proposed = keep(&root, " ?? ").unwrap();
    assert!(!proposed.is_empty() && proposed != LAST);
    let again = keep(&root, "").unwrap();
    assert_ne!(again.to_lowercase(), proposed.to_lowercase());
    write(&path(&root, LAST).unwrap(), &recording(2400)).unwrap();
    let second = keep(&root, "La gran partida").unwrap();
    assert_eq!(second, "La gran partida 2");
    assert_eq!(read(&root, "La gran partida").unwrap().meta.ticks, 1200);
    assert_eq!(read(&root, &second).unwrap().meta.ticks, 2400);
    for name in [&proposed, &again, &second] {
        delete(&root, name).unwrap();
    }
    let mut names: Vec<_> = list(&root).into_iter().map(|r| r.0).collect();
    names.sort();
    assert_eq!(names, ["La gran partida", "TZAR 2", "tzar"]);
    let r = read(&root, "La gran partida").unwrap();
    // 1200 steps of an older version, 62.5 ms each at normal speed.
    assert_eq!(r.meta.length(), "1:15");
    assert_eq!(r.checks, [(400, u64::MAX)]);
    assert!(matches!(
        r.events[0],
        (3, Event::Order(None, Order::Reply(1)))
    ));
    delete(&root, "La gran partida").unwrap();
    assert_eq!(list(&root).len(), 2);
    let mut bytes = encode(&recording(5)).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    assert!(decode(&bytes).is_err());
    std::fs::remove_dir_all(root).unwrap();
}
#[test]
fn missions_and_campaigns_keep_no_replay() {
    let random = Selection::Random { side: 128, seed: 7 };
    assert!(Meta::kept(&random, false) && Meta::kept(&random, true));
    for campaign in [None, Some(0)] {
        let mission = Selection::Scenario {
            campaign,
            mission: 0,
        };
        assert!(!Meta::kept(&mission, false));
        assert!(Meta::kept(&mission, true));
    }
}
#[test]
fn replay_names_are_safe_file_names() {
    assert_eq!(file_name("../../etc/passwd"), "etcpasswd");
    assert_eq!(file_name("con"), "_con");
    assert_eq!(file_name("LPT1.x"), "_LPT1.x");
    assert_eq!(file_name("Contra Ñu 2"), "Contra Ñu 2");
    assert!(path(Path::new("."), "../x").is_err());
}
#[test]
fn a_recorder_writes_a_game_worth_it() {
    let root = folder("drop");
    drop(Recorder::new(&root, recording(SHORT - 1)));
    assert!(list(&root).is_empty());
    drop(Recorder::new(&root, recording(SHORT)));
    assert_eq!(list(&root)[0].0, LAST);
    std::fs::remove_dir_all(root).unwrap();
}

struct World {
    grid: MapGrid,
    m: MissionWorld,
    lib: ObjectLibrary,
    sim: Simulation,
}
fn open(assets: &GameAssets, meta: &Meta) -> World {
    let o = game::open(assets, &meta.selection, None, meta.setup.as_ref()).unwrap();
    let lib = ObjectLibrary::load(assets, &o.biome).unwrap();
    let climate = Climate::load(assets, &o.biome).unwrap();
    let mut m = o.mission;
    game::start(
        &mut m,
        &o.grid,
        &lib,
        &o.biome,
        &meta.selection,
        meta.setup.as_ref(),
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
fn quiet(sim: &mut Simulation) {
    sim.sounds.clear();
    sim.flashes.clear();
    sim.bolts.clear();
    sim.gameplay.notices.clear();
    sim.gameplay.script.outbox.0.clear();
}

/// A game of one player run by uneven frames at changing speeds, with
/// orders, sounds drawn by the interface and a save loaded halfway, comes
/// out the same when its replay runs.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn a_replay_runs_the_same_game() {
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    let mut r = recording(0);
    r.events.clear();
    r.checks.clear();
    r.meta.protocol = crate::net::PROTOCOL;
    // The computer players learn: what they knew goes with the setup.
    r.meta.setup = Some(GameSetup {
        players: Some(4),
        human: Some(0),
        study: Some(crate::study::Study {
            game: 2,
            lessons: vec![crate::study::Lesson {
                game: 1,
                steps: vec![crate::study::Step {
                    ms: 30_000,
                    kind: "barrack".into(),
                    count: 1,
                }],
                fighters: [("footman".to_owned(), 20)].into(),
                ..Default::default()
            }],
        }),
        ..Default::default()
    });
    let root = folder("same");
    let mut w = open(&assets, &r.meta);
    let mut recorder = Recorder::new(&root, r);
    recorder.swap(&mut w.sim);
    let minutes: u64 = std::env::var("REPLAY_MINUTES")
        .ok()
        .and_then(|m| m.parse().ok())
        .unwrap_or(4);
    let frames = [16u64, 17, 33, 7, 90, 50];
    let (mut frame, mut orders, mut loaded) = (0usize, 0, false);
    while w.sim.ticks < minutes * 1200 {
        // The interface draws as many sounds as it likes.
        w.sim.gameplay.aux_rng.range(0, 1000);
        let units: Vec<usize> = (0..w.m.objects.len())
            .filter(|&i| {
                let o = &w.m.objects[i];
                o.owner == w.m.player() && crate::selection::unit(o) && o.selectable()
            })
            .collect();
        if frame % 211 == 0 && !units.is_empty() {
            let at = w.m.objects[units[frame % units.len()]].location();
            let spot = [
                ((at[0] / 32.) as usize + frame % 17).clamp(9, 118) as u16,
                ((-at[1] / 32.) as usize + frame % 13).clamp(9, 118) as u16,
            ];
            // By turns a walk, the hunt of a kind of enemy, exploring and a cow.
            let find = |f: &dyn Fn(&crate::world::MapObject) -> bool| {
                (w.m.objects.iter()).position(|o| o.selectable() && f(o))
            };
            let mut request = Request {
                order: "context".into(),
                selected: units,
                cell: Some(spot),
                point: Some([1., 2.]),
                ..Default::default()
            };
            let me = w.m.player();
            match orders % 4 {
                1 => {
                    let foe = find(&|o| (1..=8).contains(&o.owner) && o.owner != me && crate::selection::unit(o));
                    request.alt = true;
                    request.target = foe;
                }
                2 => request.order = "explore".into(),
                3 => request.target = find(&|o| o.owner == me && o.class == crate::world::class::COW),
                _ => {}
            }
            if let Some(t) = request.target {
                request.cell = Some([w.m.objects[t].x, w.m.objects[t].y]);
            }
            let order = Order::Request(request);
            recorder.order(&w.sim, None, &order);
            recorder.swap(&mut w.sim);
            let _ = carry_out(&mut w.sim, &mut w.m, &w.grid, &w.lib, &c, None, &order);
            recorder.swap(&mut w.sim);
            orders += 1;
        }
        if !loaded && w.sim.ticks > minutes * 600 {
            loaded = true;
            let (kept, aux) = recorder.saved();
            w.sim.gameplay.aux_rng = aux;
            let json = serde_json::to_vec(&w.sim).unwrap();
            w.sim = serde_json::from_slice(&json).unwrap();
            let json = serde_json::to_vec(&w.m).unwrap();
            w.m = serde_json::from_slice(&json).unwrap();
            let kept = serde_json::from_slice(&serde_json::to_vec(&kept).unwrap()).unwrap();
            recorder = Recorder::new(&root, kept);
            recorder.swap(&mut w.sim);
            recorder.event(&w.sim, Event::Loaded);
        }
        let dt = Duration::from_millis(frames[frame % frames.len()]);
        let speed = [10, 20, 5][frame / 500 % 3];
        let before = w.sim.ticks;
        recorder.swap(&mut w.sim);
        gameplay::advance_with_diplomacy(
            &mut w.sim,
            &mut w.m,
            &mut w.grid,
            &w.lib,
            &c,
            dt,
            speed,
            true,
            None,
        );
        recorder.ran(&w.sim, &w.m, before);
        recorder.swap(&mut w.sim);
        quiet(&mut w.sim);
        frame += 1;
    }
    recorder.write().unwrap();
    let replay = read(&root, LAST).unwrap();
    eprintln!(
        "{} passi, {orders} ordini, {} controlli, {} byte",
        replay.meta.ticks,
        replay.checks.len(),
        std::fs::metadata(path(&root, LAST).unwrap()).unwrap().len()
    );
    assert!(replay.checks.len() as u64 >= minutes * 3 - 1 && orders > 3);
    let mut v = open(&assets, &replay.meta);
    assert!(v.sim.gameplay.ai.mimic.is_some());
    let mut playback = Playback::new(replay, &mut v.sim, &mut v.m);
    let mut progress = Progress::default();
    while !progress.finished {
        progress = playback.advance(
            &mut v.sim,
            &mut v.m,
            &mut v.grid,
            &v.lib,
            &c,
            Duration::from_millis(37),
            false,
            Duration::MAX,
        );
        assert!(!progress.strayed, "passo {}", v.sim.ticks);
        quiet(&mut v.sim);
    }
    assert_eq!(playback.check, playback.recording.checks.len());
    // Every kingdom has its own sight, and the player's is the game's.
    let mut seen = Vec::new();
    for (k, _) in v.m.active_kingdoms() {
        let sight = playback.sights.of(&v.sim, k);
        assert!(sight.fog.explored.iter().any(|&e| e) && !sight.fog.explored.iter().all(|&e| e));
        let home = v.m.objects.iter().filter(|o| o.owner == k && o.building());
        for o in home.filter(|o| o.selectable()) {
            assert!(sight.fog.at(o.x as usize, o.y as usize).1, "regno {k}");
        }
        seen.push(sight.fog.explored);
    }
    assert_eq!(seen.len(), 4);
    for i in 1..seen.len() {
        assert!(!seen[..i].contains(&seen[i]));
    }
    assert_eq!(v.sim.fog.explored, w.sim.fog.explored);
    assert_eq!(v.sim.fog.visible, w.sim.fog.visible);
    assert_eq!(v.sim.memory.len(), w.sim.memory.len());
    assert_eq!(v.sim.ticks, w.sim.ticks);
    recorder.swap(&mut w.sim);
    assert_eq!(
        gameplay::fingerprint(&v.sim, &v.m),
        gameplay::fingerprint(&w.sim, &w.m)
    );
    std::fs::remove_dir_all(root).unwrap();
}

/// The end window keeps the replay of its game under a name, and the load
/// page lists, opens and deletes the replays.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn the_menus_keep_and_open_the_replays() {
    use crate::menu::{Action, Effect, Menu, MenuSkin, Screen};
    let root = folder("menus");
    std::fs::create_dir_all(&root).unwrap();
    let language = crate::lang::Language::Spanish.index();
    std::fs::write(
        root.join("settings.json"),
        format!("{{\"language\": {language}}}"),
    )
    .unwrap();
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let mut menu = Menu::new(crate::vfs::test_root(), &root).unwrap();
    let skin = MenuSkin::load(&assets).unwrap();
    let has = |menu: &Menu, a: &Action| {
        let w = skin.widgets(menu).into_iter().find(|w| w.action == *a);
        w.is_some_and(|w| w.enabled)
    };
    write(&path(&root, LAST).unwrap(), &recording(1200)).unwrap();
    menu.selection = Some(Selection::Random { side: 128, seed: 7 });
    menu.ending = Some((true, false));
    menu.open(Screen::End);
    assert!(!has(&menu, &Action::KeepReplay));
    menu.recorded = true;
    assert!(has(&menu, &Action::KeepReplay));
    menu.activate(Action::KeepReplay).unwrap();
    assert_eq!(menu.screen, Screen::Save);
    assert!(
        menu.listed_saves().is_empty(),
        "tzar is not to be written over"
    );
    // A name is proposed, which the player may change.
    assert!(!menu.save_name.is_empty());
    menu.save_name.clear();
    menu.type_save_name("Buena partida");
    menu.activate(Action::SaveSlot).unwrap();
    assert_eq!(menu.screen, Screen::End);
    assert!(menu.notice.contains("Demos/Buena partida.wdm"));
    // The saves' own page does not show them.
    menu.open(Screen::Pause);
    menu.open(Screen::Save);
    assert!(menu.listed_saves().is_empty());
    menu.open(Screen::Single);
    menu.open(Screen::Load);
    menu.activate(Action::LoadType(-1)).unwrap();
    assert_eq!(menu.listed_saves().len(), 2);
    assert!(has(&menu, &Action::KeepReplay));
    let kept = menu.saves.iter().position(|s| s.file == "Buena partida");
    menu.activate(Action::Slot(kept.unwrap())).unwrap();
    let Effect::Replay(name) = menu.activate(Action::LoadSlot).unwrap() else {
        panic!("no replay")
    };
    assert_eq!(name, "Buena partida");
    menu.activate(Action::KeepReplay).unwrap();
    menu.activate(Action::Back).unwrap();
    assert_eq!(menu.screen, Screen::Load);
    menu.activate(Action::Back).unwrap();
    assert_eq!(menu.screen, Screen::Single);
    menu.open(Screen::Load);
    menu.activate(Action::Slot(kept.unwrap())).unwrap();
    menu.activate(Action::DeleteSlot).unwrap();
    assert_eq!(list(&root).len(), 1);
    std::fs::remove_dir_all(root).unwrap();
}

/// Runs the replay `REPLAY_FILE` and tells where it strays.
#[test]
#[ignore = "Requires a replay (REPLAY_FILE) and the game data (TZAR_DATA_ROOT)"]
fn a_replay_file_runs_as_recorded() {
    let Some(file) = std::env::var_os("REPLAY_FILE") else {
        return;
    };
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    let replay = decode(&std::fs::read(file).unwrap()).unwrap();
    for (tick, event) in &replay.events {
        eprintln!("{tick}: {event:?}");
    }
    let mut v = open(&assets, &replay.meta);
    // As the window does: an older recording runs by its rules.
    v.sim.gameplay.rules = replay.meta.protocol.min(crate::gameplay::RULES);
    let mut playback = Playback::new(replay, &mut v.sim, &mut v.m);
    while !playback.finished {
        playback.advance(
            &mut v.sim,
            &mut v.m,
            &mut v.grid,
            &v.lib,
            &c,
            Duration::from_millis(50),
            false,
            Duration::MAX,
        );
        assert!(!playback.strayed, "passo {}", v.sim.ticks);
        quiet(&mut v.sim);
    }
}

/// The sights kept beside the simulation are those the simulation keeps for
/// its own player, whichever kingdom that is, and time what they cost.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn the_sights_are_those_of_the_game() {
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    let mut r = recording(0);
    r.events.clear();
    r.checks.clear();
    r.meta.setup = Some(GameSetup {
        players: Some(8),
        human: Some(0),
        ..Default::default()
    });
    let mut w = open(&assets, &r.meta);
    let own = w.m.player();
    let mut sights = Sights::new(&mut w.sim, &mut w.m);
    // The player's too, beside the simulation's.
    let mut fog = Fog::new(w.sim.fog.side);
    fog.explored.fill(false);
    let memory = BTreeMap::new();
    sights.others.insert(own, Sight { fog, memory });
    sights.look(&mut w.sim, &mut w.m);
    let (mut spent, mut looks) = (Duration::ZERO, 0u32);
    while w.sim.ticks < 12_000 {
        let before = w.sim.ticks;
        gameplay::advance_with_diplomacy(
            &mut w.sim,
            &mut w.m,
            &mut w.grid,
            &w.lib,
            &c,
            Duration::from_millis(50),
            10,
            false,
            None,
        );
        quiet(&mut w.sim);
        if w.sim.ticks != before && w.sim.ticks % gameplay::SIGHT_EVERY == 0 {
            let now = std::time::Instant::now();
            sights.look(&mut w.sim, &mut w.m);
            spent += now.elapsed();
            looks += 1;
            let sight = &sights.others[&own];
            assert_eq!(sight.fog.explored, w.sim.fog.explored, "{}", w.sim.ticks);
            assert_eq!(sight.fog.visible, w.sim.fog.visible, "{}", w.sim.ticks);
            assert!(sight.memory.keys().eq(w.sim.memory.keys()));
        }
    }
    assert_eq!(w.m.viewer, None);
    eprintln!(
        "{} oggetti, {:?} per sguardo",
        w.m.objects.len(),
        spent / looks
    );
}

/// Jumps back and forward in a replay come to the very game a straight run
/// goes through, and it goes on from there without straying.
#[test]
#[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
fn a_replay_jumps_to_any_moment() {
    let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
    let c = Catalog::load(&assets).unwrap();
    let root = folder("jumps");
    let mut r = recording(0);
    r.events.clear();
    r.checks.clear();
    r.meta.setup = Some(GameSetup {
        players: Some(3),
        human: Some(0),
        ..Default::default()
    });
    let length = 3 * 1200;
    let step = Duration::from_millis(50);
    let mut w = open(&assets, &r.meta);
    let mut recorder = Recorder::new(&root, r);
    recorder.swap(&mut w.sim);
    while w.sim.ticks < length {
        if w.sim.ticks % 700 == 10 {
            let units = (0..w.m.objects.len()).filter(|&i| {
                let o = &w.m.objects[i];
                o.owner == w.m.player() && crate::selection::unit(o) && o.selectable()
            });
            let order = Order::Request(Request {
                order: "context".into(),
                selected: units.collect(),
                cell: Some([20 + (w.sim.ticks / 100) as u16, 40]),
                ..Default::default()
            });
            recorder.order(&w.sim, None, &order);
            recorder.swap(&mut w.sim);
            let _ = carry_out(&mut w.sim, &mut w.m, &w.grid, &w.lib, &c, None, &order);
            recorder.swap(&mut w.sim);
        }
        let before = w.sim.ticks;
        recorder.swap(&mut w.sim);
        gameplay::advance_with_diplomacy(
            &mut w.sim,
            &mut w.m,
            &mut w.grid,
            &w.lib,
            &c,
            step,
            10,
            true,
            None,
        );
        recorder.ran(&w.sim, &w.m, before);
        recorder.swap(&mut w.sim);
        quiet(&mut w.sim);
    }
    recorder.write().unwrap();
    let replay = read(&root, LAST).unwrap();
    let ticks = replay.meta.ticks;
    let mut v = open(&assets, &replay.meta);
    let mut playback = Playback::new(replay, &mut v.sim, &mut v.m);
    let mut at = Playback::position(&v.sim, &v.m, &v.grid);
    let stops = [350u64, 1199, 1777, 2500, 3400];
    let mut prints = Vec::new();
    let long = Duration::MAX;
    for stop in stops {
        assert!(playback.run_to(stop, &mut at, &v.lib, &c, false, long));
        assert_eq!(at.sim.ticks, stop);
        let sight = playback.sights.of(&at.sim, 1).fog.explored;
        prints.push((gameplay::fingerprint(&at.sim, &at.mission), sight));
    }
    assert!(playback.run_to(ticks, &mut at, &v.lib, &c, false, long));
    let end = gameplay::fingerprint(&at.sim, &at.mission);
    // Back from the end, forward and back again.
    for i in [3usize, 0, 4, 1, 2] {
        // Kept moments are found from any place, never one after it.
        assert!(
            playback
                .kept_before(stops[i])
                .is_some_and(|t| t <= stops[i])
        );
        at = playback.back_to(stops[i]).unwrap();
        assert!(playback.run_to(stops[i], &mut at, &v.lib, &c, false, long));
        assert_eq!(at.sim.ticks, stops[i]);
        let sight = playback.sights.of(&at.sim, 1).fog.explored;
        assert!(
            prints[i] == (gameplay::fingerprint(&at.sim, &at.mission), sight),
            "{i}"
        );
    }
    // And from there to the end, with every check of the recording met.
    let mut strayed = false;
    let mut progress = Progress::default();
    while !progress.finished {
        progress = playback.advance(
            &mut at.sim,
            &mut at.mission,
            &mut at.grid,
            &v.lib,
            &c,
            step,
            false,
            long,
        );
        strayed |= progress.strayed;
    }
    assert!(!strayed && at.sim.ticks == ticks);
    assert_eq!(gameplay::fingerprint(&at.sim, &at.mission), end);
    assert_eq!(playback.check, playback.recording.checks.len());
    assert_eq!(playback.tick_at(0.5), ticks / 2);
    assert_eq!(playback.ticks_of(Duration::from_secs(30)), 480);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_demo_of_the_original_called_as_the_last_game_is_not_written_over() {
    let root = folder("original");
    std::fs::create_dir_all(root.join(FOLDER)).unwrap();
    let theirs = crate::vintage::demo::tests::made(3);
    std::fs::write(path(&root, LAST).unwrap(), &theirs).unwrap();
    spare_original(&root).unwrap();
    write(&path(&root, LAST).unwrap(), &recording(1200)).unwrap();
    // Nor is one of this version moved away.
    spare_original(&root).unwrap();
    assert_eq!(list(&root).len(), 1);
    let kept = std::fs::read(path(&root, "Tzar original").unwrap()).unwrap();
    assert_eq!(kept, theirs);
    std::fs::remove_dir_all(root).unwrap();
}
