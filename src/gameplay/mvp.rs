//! The most valuable player of a game (an addition of this version): the
//! kingdom that did best in its economy and in war taken together, whether it
//! won or not. Computed from the statistics alone, in whole numbers, so that
//! every computer names the same one. See `docs/estadisticas.md`.
use super::tally::{Report, TallyRow};

/// What a full share of a count is worth.
const WHOLE: u128 = 1_000_000;

/// A count of a category and its weight in it.
type Count = (fn(&TallyRow) -> u64, u128);

/// What its peasants, boats and traders brought in, the peasants it kept and
/// what it researched. The gold of the tavern's exchange is left out: it was
/// counted when the resources given for it were gathered.
const ECONOMY: [Count; 3] = [
    (
        |r| r.tally.gathered.iter().sum::<u64>() + r.tally.gold_traded,
        60,
    ),
    (|r| r.tally.max_peasants.into(), 20),
    (|r| r.tally.technologies.into(), 20),
];
/// Its kills, the fewer it lost the better, the buildings it destroyed and
/// the army it raised. The damage is left out: it is that of the same fights.
const WAR: [Count; 3] = [
    (
        |r| {
            let (won, lost) = (
                u64::from(r.tally.units_killed),
                u64::from(r.tally.units_lost),
            );
            won * won * 1000 / (won + lost).max(1)
        },
        50,
    ),
    (|r| r.tally.buildings_destroyed.into(), 25),
    (|r| r.tally.units_trained.into(), 25),
];

/// The share of a category each kingdom has, up to [`WHOLE`]: every count
/// against the best of the game, weighed. A count nobody has leaves its
/// weight to the others; `None` when nobody has any.
fn shares(rows: &[TallyRow], counts: &[Count]) -> Option<Vec<u128>> {
    let counted: Vec<_> = (counts.iter())
        .map(|&(value, weight)| (value, weight, rows.iter().map(value).max().unwrap_or(0)))
        .filter(|&(_, _, best)| best > 0)
        .collect();
    let all: u128 = counted.iter().map(|&(_, weight, _)| weight).sum();
    (all > 0).then(|| {
        rows.iter()
            .map(|r| {
                (counted.iter())
                    .map(|&(value, weight, best)| {
                        weight * WHOLE * u128::from(value(r)) / u128::from(best)
                    })
                    .sum::<u128>()
                    / all
            })
            .collect()
    })
}

/// The kingdom's row in the report, and its mark from 0 to 100. Of two with
/// the same one goes first the better in the weaker of its two categories,
/// then who dealt more damage, has more points, won, and the lowest player.
pub fn mvp(report: &Report) -> Option<(usize, u32)> {
    let rows = &report.rows;
    // Nobody is the best of one.
    if rows.len() < 2 {
        return None;
    }
    let parts: Vec<_> = [&ECONOMY, &WAR]
        .into_iter()
        .filter_map(|counts| shares(rows, counts))
        .collect();
    let mark = |i: usize| parts.iter().map(|p| p[i]).sum::<u128>() / parts.len().max(1) as u128;
    let best = (0..rows.len()).max_by_key(|&i| {
        let r = &rows[i];
        (
            mark(i),
            parts.iter().map(|p| p[i]).min(),
            r.tally.damage_dealt,
            r.score,
            r.won == Some(true),
            std::cmp::Reverse(r.player),
        )
    })?;
    Some((best, ((mark(best) * 100 + WHOLE / 2) / WHOLE) as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gameplay::tally::Tally;

    fn game(tallies: &[Tally]) -> Report {
        Report {
            time_ms: 1,
            clock_ms: None,
            full: true,
            rows: (1u8..)
                .zip(tallies)
                .map(|(player, &tally)| TallyRow {
                    player,
                    name: format!("G{player}"),
                    color: player,
                    team: 0,
                    won: Some(player == 1),
                    score: 0,
                    civilization: None,
                    tally,
                })
                .collect(),
        }
    }
    fn who(tallies: &[Tally]) -> u8 {
        let report = game(tallies);
        report.rows[mvp(&report).unwrap().0].player
    }

    #[test]
    fn both_halves_count_the_same() {
        // One excels in war and does half in the economy, the other the
        // reverse, by a little less.
        let warrior = Tally {
            units_killed: 100,
            units_trained: 60,
            buildings_destroyed: 10,
            gathered: [5_000, 0, 0, 0],
            max_peasants: 20,
            technologies: 5,
            ..Default::default()
        };
        let farmer = Tally {
            units_killed: 40,
            units_trained: 30,
            buildings_destroyed: 5,
            gathered: [10_000, 0, 0, 0],
            max_peasants: 40,
            technologies: 10,
            ..Default::default()
        };
        assert_eq!(who(&[farmer, warrior]), 2);
        // Many kills with everything lost are worth less than fewer clean
        // ones.
        let wasteful = Tally {
            units_killed: 50,
            units_lost: 200,
            ..Default::default()
        };
        let clean = Tally {
            units_killed: 40,
            ..Default::default()
        };
        assert_eq!(who(&[wasteful, clean]), 2);
    }
    #[test]
    fn the_same_deeds_are_never_counted_twice() {
        let base = Tally {
            units_killed: 10,
            gathered: [1000; 4],
            ..Default::default()
        };
        let exchanged = Tally {
            gold_converted: 90_000,
            damage_dealt: 0,
            ..base
        };
        // Neither the exchange nor the damage moves the mark: only the tie
        // looks at the damage.
        let hit = Tally {
            damage_dealt: 5,
            ..base
        };
        assert_eq!(who(&[exchanged, hit]), 2);
        let report = game(&[exchanged, hit]);
        assert_eq!(mvp(&report).unwrap().1, 100);
    }
    #[test]
    fn there_is_always_one_and_only_one() {
        // Nobody did anything: the winner, and then the first.
        assert_eq!(who(&[Tally::default(); 8]), 1);
        let mut report = game(&[Tally::default(); 3]);
        report.rows[0].won = Some(false);
        report.rows[2].won = Some(true);
        assert_eq!(mvp(&report).unwrap().0, 2);
        // Who ties goes by the lower player wherever its row is.
        report.rows[2].won = Some(false);
        report.rows.reverse();
        assert_eq!(report.rows[mvp(&report).unwrap().0].player, 1);
        // Not with fewer than two.
        assert_eq!(mvp(&game(&[Tally::default()])), None);
        assert_eq!(mvp(&Report::default()), None);
    }
    #[test]
    fn a_fallen_player_may_be_the_best_and_an_idle_one_is_not() {
        let fallen = Tally {
            units_killed: 90,
            units_lost: 30,
            units_trained: 80,
            gathered: [9_000; 4],
            max_peasants: 50,
            ..Default::default()
        };
        let winner = Tally {
            units_killed: 20,
            units_trained: 30,
            gathered: [4_000; 4],
            max_peasants: 30,
            ..Default::default()
        };
        assert_eq!(who(&[winner, Tally::default(), fallen]), 3);
    }
    #[test]
    fn a_game_without_war_goes_by_its_economy() {
        let rich = Tally {
            gathered: [9_000; 4],
            ..Default::default()
        };
        let poor = Tally {
            gathered: [1_000; 4],
            ..Default::default()
        };
        let report = game(&[poor, rich]);
        assert_eq!(mvp(&report), Some((1, 100)));
    }
}
