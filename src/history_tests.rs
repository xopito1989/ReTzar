use super::*;

fn folder(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("retzar-history-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    root
}
fn keeper(root: &Path, resumed: bool) -> Keeper {
    let map = Selection::Random { side: 96, seed: 7 };
    Keeper::new(root, false, "Mapa aleatorio", &map, 1, resumed)
}
fn seen(k: &mut Keeper, time_ms: u64) {
    k.game.report.time_ms = time_ms;
    k.game.players = vec![Player {
        kingdom: 1,
        name: "Ana".into(),
        civilization: 3,
        computer: false,
    }];
    k.dirty = true;
}

#[test]
fn moments_read_as_dates_and_as_file_names() {
    let at = Moment::of(951_782_400 + 3 * 3600 + 7 * 60);
    assert_eq!(at.to_string(), "29/02/2000 03:07");
    assert_eq!(at.file_words(), "2000-02-29 03.07");
    assert_eq!(Moment::of(-60).to_string(), "31/12/1969 23:59");
    // Whatever this computer's time zone, it is within a day of UTC, at the
    // end of a month too.
    for seconds in [0, 951_782_400, 1_798_675_199, 1_798_761_600] {
        let ahead = offset(seconds);
        assert!(ahead.abs() <= 14 * 3600 && ahead % 900 == 0, "{ahead}");
    }
}

#[test]
fn a_game_cut_short_stays_as_interrupted_and_a_new_one_does_not_replace_it() {
    let root = folder("cut");
    {
        let mut k = keeper(&root, false);
        seen(&mut k, 65_000);
        // Dropped as when the link breaks or the program closes.
    }
    let games = list(&root);
    assert_eq!(games.len(), 1);
    assert!(!games[0].finished && games[0].won.is_none());
    assert_eq!(games[0].report.time_ms, 65_000);
    assert_eq!(games[0].players[0].name, "Ana");
    // Another of the same map in the same minute has files of its own.
    {
        let mut k = keeper(&root, false);
        seen(&mut k, 1);
        k.game.finished = true;
        k.game.won = Some(true);
        assert_ne!(k.replay(), games[0].replay(&root));
    }
    assert_eq!(list(&root).len(), 2);
    // Coming back to the one interrupted goes on with it.
    {
        let mut k = keeper(&root, true);
        assert_eq!(k.game.id, games[0].id);
        seen(&mut k, 90_000);
        k.game.finished = true;
    }
    let games = list(&root);
    assert_eq!(games.len(), 2);
    assert!(games.iter().all(|g| g.finished));
    // One that never began leaves nothing.
    drop(keeper(&root, false));
    assert_eq!(list(&root).len(), 2);
    // A damaged file is left out, and the rest stay.
    std::fs::write(root.join(FOLDER).join("rota.json"), b"{").unwrap();
    assert_eq!(list(&root).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}
