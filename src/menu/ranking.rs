//! The ranking of the online mode (an addition of this version): its two
//! ladders, and the page of the player clicked in them. What they show comes
//! from the lobby ([`crate::net::ranking`]).
use super::{
    Action, Bitmap, Controls, Face, Menu, MenuSkin, NetAction, Screen, ScrollTarget, Scrollbar,
    Style, Text, color, r, settings,
};
use crate::{
    assets::Ini,
    lang::{fill, t, tr},
    net::ranking::{Ladder, Profile, RaceTotals, Ranking, Rated, Standing},
};

/// What the ranking's screens show.
#[derive(Default)]
pub struct RankingMenu {
    pub ladder: Ladder,
    /// By [`Ladder::index`], once the lobby answered.
    pub ladders: [Option<Ranking>; 2],
    /// The player whose page is open, and the page once it is there.
    pub player: String,
    pub profile: Option<Profile>,
    /// Where the ladder was when the page opened.
    pub(super) scroll: i32,
}

/// The part of the page the texts are on, and its right edge.
const LEFT: i32 = 52;
const RIGHT: i32 = 772;
/// The table of a ladder.
const HEAD: i32 = 88;
const TOP: i32 = 108;
const STEP: i32 = 20;
pub(super) const ROWS: usize = 20;
const NAME: i32 = 112;
/// The columns of numbers: points, won, lost, percentage.
const NUMBERS: [(i32, i32); 4] = [(400, 86), (486, 86), (572, 86), (658, 80)];
/// The player's page: its two ladders, what it does in a minute, its games.
const LADDERS: [i32; 2] = [LEFT, 416];
const LADDER_W: i32 = 356;
const LADDER_Y: i32 = 76;
const MINUTE_Y: i32 = 224;
const GAMES_Y: i32 = 344;
const LINE: i32 = 18;
const GAME: [(i32, i32); 6] = [
    (62, 78),
    (142, 92),
    (236, 84),
    (322, 76),
    (400, 40),
    (446, 320),
];

/// Games won of those played.
fn ratio(won: u32, lost: u32) -> String {
    match won + lost {
        0 => "–".into(),
        n => format!("{} %", (100 * won + n / 2) / n),
    }
}
/// A day (UTC) as day/month/year, from seconds since 1970.
fn day(at: u64) -> String {
    // Days to a date of the Gregorian calendar, its years starting in March.
    let z = (at / 86_400) as i64 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, (mp + 2) % 12 + 1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{d:02}/{m:02}/{y}")
}
/// Hours and minutes played.
fn hours(ms: u64) -> String {
    let m = ms / 60_000;
    format!("{} h {:02} min", m / 60, m % 60)
}
/// So much in a minute of play, with a decimal when it is little.
fn each_minute(n: u64, ms: u64) -> String {
    let v = n as f64 * 60_000. / ms.max(1) as f64;
    if v < 9.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    }
}
fn race_name(race: u8, locale: &Ini) -> String {
    match race {
        1..=3 => locale.label("mp_mplayer", &format!("race_{race}")),
        _ => "–".into(),
    }
}

/// What a player did in a minute, by civilization.
type Minute = (&'static str, fn(&RaceTotals) -> u64);
const MINUTE: [Minute; 7] = [
    ("Unità uccise", |r| r.units_killed),
    ("Unità perse", |r| r.units_lost),
    ("Cibo raccolto", |r| r.gathered[2]),
    ("Legna tagliata", |r| r.gathered[3]),
    ("Pietra estratta", |r| r.gathered[1]),
    ("Oro estratto", |r| r.gathered[0]),
    ("Oro dal commercio", |r| r.gold_traded),
];

impl Menu {
    pub(super) fn open_ranking(&mut self, ladder: Ladder) {
        self.net.ranking.ladder = ladder;
        self.net.online = true;
        self.net.status.clear();
        self.open(Screen::Ranking);
        self.net
            .requests
            .push(super::NetRequest::Ranking(self.net.ranking.ladder));
    }
    pub(super) fn open_player(&mut self, player: String) {
        let ranking = &mut self.net.ranking;
        if ranking.player != player {
            ranking.profile = None;
        }
        ranking.player = player.clone();
        ranking.scroll = self.scroll;
        self.net.status.clear();
        self.open(Screen::Player);
        self.net.requests.push(super::NetRequest::Profile(player));
    }
    fn shown_ladder(&self) -> Option<&Ranking> {
        let ranking = &self.net.ranking;
        ranking.ladders[ranking.ladder.index()].as_ref()
    }
    /// The first row of the ladder shown.
    fn ladder_top(&self, ranking: &Ranking) -> usize {
        let last = ranking.rows.len().saturating_sub(ROWS);
        (self.scroll.max(0) as usize).min(last)
    }
    /// The bar of the ladder.
    pub(super) fn ranking_bar(&self) -> Option<Scrollbar> {
        let ranking = self
            .shown_ladder()
            .filter(|_| self.screen == Screen::Ranking)?;
        Some(Scrollbar {
            target: ScrollTarget::List,
            track: r(745, TOP, 26, ROWS as i32 * STEP),
            total: ranking.rows.len(),
            visible: ROWS,
            offset: self.ladder_top(ranking),
            shown: ranking.rows.len() > ROWS,
            end: super::ARROW,
        })
    }
    /// Whether the game of the room counts, as a line of its settings.
    pub(super) fn rated_line(&self) -> Option<(String, String)> {
        let rated = self.net.room.as_ref()?.rated.as_ref()?;
        let value = match rated {
            Rated::Counts(ladder) => t(ladder.name()).into(),
            Rated::No(why) => fill("No ({})", &[&tr(why)]),
        };
        Some((t("Classifica").into(), value))
    }

    pub(super) fn ranking_widgets(&self, screen: Screen, locale: &Ini, c: &mut Controls) {
        let net = |a| Action::Net(a);
        const STONE: Style = Style::Button("D_MSGWND/BTN");
        if screen == Screen::Player {
            let back = locale.label("mp_search", "back");
            c.add(r(306, 556, 189, 27), back, Action::Back, STONE);
            return;
        }
        for (ladder, x) in Ladder::ALL.into_iter().zip([182, 416]) {
            let w = c.add(
                r(x, 50, 226, 30),
                t(ladder.name()).to_uppercase(),
                net(NetAction::Ladder(ladder)),
                Style::Tab,
            );
            w.checked = Some(self.net.ranking.ladder == ladder);
        }
        let own = self.shown_ladder().and_then(|l| l.own.as_ref());
        if let Some(ranking) = self.shown_ladder() {
            let first = self.ladder_top(ranking);
            for (i, row) in ranking.rows.iter().skip(first).take(ROWS).enumerate() {
                let w = c.add(
                    r(NAME, TOP + STEP * i as i32, 280, STEP),
                    row.name.clone(),
                    net(NetAction::Player(row.player.clone())),
                    Style::Item,
                );
                w.checked = Some(own.is_some_and(|o| o.player == row.player));
            }
        }
        let page = own.map(|o| o.player.clone());
        c.add(
            r(200, 556, 189, 27),
            t("LA TUA SCHEDA").into(),
            net(NetAction::Player(page.clone().unwrap_or_default())),
            STONE,
        )
        .enabled = page.is_some();
        c.add(
            r(411, 556, 189, 27),
            locale.label("mp_search", "back"),
            Action::Back,
            STONE,
        );
    }

    pub(super) fn ranking_texts(&self, locale: &Ini, out: &mut Vec<Text>) {
        let page = self.net.ranking.profile.as_ref();
        let title = match (self.screen, page) {
            (Screen::Player, Some(p)) => p.name.clone(),
            _ => t("CLASSIFICA").into(),
        };
        out.push(Text {
            rect: r(LEFT, 14, RIGHT - LEFT, 29),
            text: title,
            face: Face::Title,
            color: color::WHITE,
            centered: true,
        });
        match self.screen {
            Screen::Player => match page {
                Some(p) => player_texts(p, locale, out),
                None => self.waiting(out),
            },
            _ => self.ladder_texts(out),
        }
    }
    /// Why there is nothing to show yet.
    fn waiting(&self, out: &mut Vec<Text>) {
        let text = match self.net.status.as_str() {
            "" => t("Si chiede la classifica…").to_owned(),
            status => status.to_owned(),
        };
        out.push(Text {
            rect: r(LEFT + 60, 250, RIGHT - LEFT - 120, 50),
            text,
            face: Face::Small,
            color: color::CREAM,
            centered: true,
        });
    }
    fn ladder_texts(&self, out: &mut Vec<Text>) {
        let Some(ranking) = self.shown_ladder() else {
            return self.waiting(out);
        };
        let mut cell = |x, y, w, text: String, color, centered| {
            out.push(Text {
                rect: r(x, y, w, 16),
                text,
                face: Face::Small,
                color,
                centered,
            })
        };
        if ranking.rows.is_empty() {
            let text = t("Nessuno ha ancora giocato: la prima partita apre la classifica");
            cell(LEFT, 250, RIGHT - LEFT, text.into(), color::CREAM, true);
        } else {
            cell(NAME + 2, HEAD, 200, t("Nome").into(), color::GOLD, false);
            for ((x, w), name) in NUMBERS.into_iter().zip(["Punti", "Vinte", "Perse", "%"]) {
                cell(x, HEAD, w, t(name).into(), color::GOLD, true);
            }
        }
        let first = self.ladder_top(ranking);
        let own = ranking.own.as_ref();
        for (i, row) in ranking.rows.iter().skip(first).take(ROWS).enumerate() {
            let y = TOP + STEP * i as i32 + 1;
            let mine = own.is_some_and(|o| o.player == row.player);
            let c = if mine { color::WHITE } else { color::GOLD };
            cell(LEFT + 6, y, 50, row.place.to_string(), c, true);
            for ((x, w), text) in NUMBERS.into_iter().zip([
                row.points.to_string(),
                row.won.to_string(),
                row.lost.to_string(),
                ratio(row.won, row.lost),
            ]) {
                cell(x, y, w, text, c, true);
            }
        }
        let foot = match own {
            Some(o) => fill(
                "La tua posizione: {} di {}, con {} punti",
                &[&o.place, &ranking.total, &o.points],
            ),
            None => t("Contano le partite online su mappa casuale, senza computer: 1 contro 1 o due squadre uguali")
                .into(),
        };
        cell(LEFT, 522, RIGHT - LEFT, foot, color::CREAM, true);
    }

    /// Under the classic page: its tables darkened on the marble.
    pub(super) fn ranking_backdrop(&self, out: &mut Bitmap) {
        let bands = |out: &mut Bitmap, x, y, w, step, rows: i32| {
            for row in (0..rows).step_by(2) {
                settings::tint(out, r(x, y + row * step, w, step), color::GOLD, 0.07);
            }
        };
        let width = RIGHT - LEFT;
        match self.screen {
            Screen::Ranking => {
                let h = TOP - HEAD + 6 + ROWS as i32 * STEP;
                settings::tint(out, r(LEFT, HEAD - 4, width, h), color::BLACK, 0.45);
                let rows = self.shown_ladder().map_or(0, |l| l.rows.len().min(ROWS));
                bands(out, LEFT, TOP - 1, 690, STEP, rows as i32);
            }
            Screen::Player if self.net.ranking.profile.is_some() => {
                for x in LADDERS {
                    settings::tint(out, r(x, LADDER_Y - 4, LADDER_W, 142), color::BLACK, 0.45);
                }
                for (y, h) in [(MINUTE_Y, 114), (GAMES_Y, 206)] {
                    settings::tint(out, r(LEFT, y - 4, width, h), color::BLACK, 0.45);
                }
                bands(out, LEFT, MINUTE_Y + 53, width, LINE, 3);
                bands(out, LEFT, GAMES_Y + 21, width, LINE, 10);
            }
            _ => {}
        }
    }
}

fn player_texts(p: &Profile, locale: &Ini, out: &mut Vec<Text>) {
    let mut put = |x, y, w, text: String, face, color, centered| {
        out.push(Text {
            rect: r(x, y, w, if face == Face::Big { 18 } else { 16 }),
            text,
            face,
            color,
            centered,
        })
    };
    use Face::{Big, Small};
    let games: u32 = p.ladders.iter().map(|l| l.won + l.lost).sum();
    let mut facts = vec![
        fill("Partite classificate: {}", &[&games]),
        fill("Tempo di gioco: {}", &[&hours(p.ms)]),
    ];
    if !p.names.is_empty() {
        facts.push(fill("Ha giocato anche come: {}", &[&p.names.join(", ")]));
    }
    let facts = facts.join("   ·   ");
    put(LEFT, 50, RIGHT - LEFT, facts, Small, color::GOLD, true);
    for (ladder, x) in Ladder::ALL.into_iter().zip(LADDERS) {
        let s: &Standing = &p.ladders[ladder.index()];
        let name = t(ladder.name()).into();
        put(x + 10, LADDER_Y, 200, name, Big, color::WHITE, false);
        let Some(place) = s.place else {
            let text = t("Non ha ancora giocato").into();
            put(x + 10, LADDER_Y + 24, 330, text, Small, color::CREAM, false);
            continue;
        };
        let lines = [
            fill(
                "Posizione {}: {} punti (massimo {})",
                &[&place, &s.points, &s.best],
            ),
            fill(
                "Vinte {}, perse {} ({})",
                &[&s.won, &s.lost, &ratio(s.won, s.lost)],
            ),
        ];
        for (text, y) in lines.into_iter().zip([24, 42]) {
            put(x + 10, LADDER_Y + y, 336, text, Small, color::CREAM, false);
        }
        let columns = [(x + 122, 76), (x + 198, 76), (x + 274, 72)];
        for ((x, w), name) in columns.into_iter().zip(["Vinte", "Perse", "%"]) {
            put(
                x,
                LADDER_Y + 64,
                w,
                t(name).into(),
                Small,
                color::GOLD,
                true,
            );
        }
        for (race, [won, lost]) in (1u8..).zip(s.races) {
            let y = LADDER_Y + 64 + LINE * i32::from(race);
            let name = race_name(race, locale);
            put(x + 10, y, 110, name, Small, color::GOLD, false);
            let values = [won.to_string(), lost.to_string(), ratio(won, lost)];
            for ((x, w), text) in columns.into_iter().zip(values) {
                put(x, y, w, text, Small, color::CREAM, true);
            }
        }
    }
    let title = |y, text: &'static str| (LEFT + 10, y, 500, t(text).to_owned(), Big, color::WHITE);
    let (x, y, w, text, face, c) = title(MINUTE_Y, "MEDIA PER MINUTO DI GIOCO");
    put(x, y, w, text, face, c, false);
    let (x, y, w, text, face, c) = title(GAMES_Y, "ULTIME PARTITE");
    put(x, y, w, text, face, c, false);
    const FROM: i32 = 182;
    let w = (RIGHT - FROM) / MINUTE.len() as i32;
    for (x, (name, _)) in (0..).map(|i| FROM + i * w).zip(MINUTE) {
        out_two_lines(&mut put, x, w, t(name));
    }
    for (race, totals) in (1u8..).zip(&p.races) {
        let y = MINUTE_Y + 36 + LINE * i32::from(race);
        let name = race_name(race, locale);
        put(LEFT + 10, y, 116, name, Small, color::GOLD, false);
        for (x, (_, value)) in (0..).map(|i| FROM + i * w).zip(MINUTE) {
            let text = match totals.ms {
                0 => "–".into(),
                ms => each_minute(value(totals), ms),
            };
            put(x, y, w, text, Small, color::CREAM, true);
        }
    }
    for (i, g) in (0..).zip(&p.latest) {
        let y = GAMES_Y + 22 + LINE * i;
        let rivals = fill("contro {}", &[&g.rivals.join(", ")]);
        let c = if g.won {
            color::WHITE
        } else {
            color::DARK_GOLD
        };
        for (((x, w), text), c) in GAME
            .into_iter()
            .zip([
                day(g.at),
                t(g.ladder.name()).into(),
                race_name(g.race, locale),
                t(if g.won { "Vittoria" } else { "Sconfitta" }).into(),
                format!("{:+}", g.change),
                rivals,
            ])
            .zip([color::GOLD, color::GOLD, color::GOLD, c, c, color::CREAM])
        {
            put(x, y, w, text, Small, c, false);
        }
    }
}
/// A header of the averages, its words over one another when they are two.
fn out_two_lines(
    put: &mut impl FnMut(i32, i32, i32, String, Face, [u8; 3], bool),
    x: i32,
    w: i32,
    text: &str,
) {
    let half = text.len() / 2;
    let cut = text
        .match_indices(' ')
        .map(|m| m.0)
        .min_by_key(|&i| i.abs_diff(half));
    let (a, b) = cut.map_or((text, ""), |i| (&text[..i], &text[i + 1..]));
    let y = MINUTE_Y + 20;
    for (text, y) in [(a, y), (b, y + 14)] {
        if !text.is_empty() {
            put(x + 1, y, w - 2, text.into(), Face::Small, color::GOLD, true);
        }
    }
}

impl MenuSkin {
    pub(super) fn ranking_page(&self, out: &mut Bitmap, menu: &Menu) {
        if matches!(menu.screen, Screen::Ranking | Screen::Player) {
            menu.ranking_backdrop(out);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::{
        gameplay::tally::Tally,
        net::ranking::{Board, Outcome, Played},
    };

    #[test]
    fn days_read_as_dates() {
        assert_eq!(day(0), "01/01/1970");
        assert_eq!(day(951_782_400), "29/02/2000");
        assert_eq!(day(1_798_379_080), "27/12/2026");
        assert_eq!(each_minute(30, 600_000), "3.0");
        assert_eq!(each_minute(5000, 600_000), "500");
        assert_eq!((ratio(2, 1), ratio(0, 0)), ("67 %".into(), "–".into()));
    }

    /// A ranking of `n` players who played a while.
    pub fn board(n: usize) -> Board {
        let mut board = Board::default();
        let names = [
            "Piski",
            "[TH] Xopito",
            "Doctor",
            "Calisto",
            "Juanjo",
            "Makynen",
            "Lucario",
            "Mitrandir",
        ];
        let player = |i: usize| Played {
            account: format!("{i:024x}"),
            name: match names.get(i) {
                Some(name) => (*name).into(),
                None => format!("Jugador {}", i + 1),
            },
            won: false,
            race: 1 + (i % 3) as u8,
            tally: Tally {
                units_killed: 60 + i as u32,
                units_lost: 41,
                gathered: [31_000, 9_500, 48_000, 27_250],
                gold_traded: 1200,
                ..Default::default()
            },
        };
        for k in 0..12 * n {
            let (a, b) = (k % n, (k * 7 + 1 + k / n) % n);
            let team = k % 3 == 0;
            let mut players = vec![player(a), player(b)];
            if team {
                players.extend([player((a + 1) % n), player((b + 2) % n)]);
            }
            let mut seen = std::collections::HashSet::new();
            if !players.iter().all(|p| seen.insert(p.account.clone())) {
                continue;
            }
            // The first of the list wins more often.
            let first = (a < b) != (k % 5 == 0);
            for (i, p) in players.iter_mut().enumerate() {
                p.won = (i % 2 == 0) == first;
            }
            let outcome = Outcome {
                session: k.to_string(),
                ladder: if team { Ladder::Team } else { Ladder::Duel },
                at: 1_797_000_000 + 40_000 * k as u64,
                ms: 1_500_000,
                players,
            };
            board.add(&outcome).unwrap();
        }
        board
    }
    /// The screens filled in, as after the lobby's answers.
    pub fn fill_in(menu: &mut Menu, n: usize) {
        let board = board(n);
        let me = format!("{:024x}", 1);
        for ladder in Ladder::ALL {
            menu.net.ranking.ladders[ladder.index()] = Some(board.ranking(ladder, Some(&me)));
        }
        menu.net.ranking.player = me.clone();
        menu.net.ranking.profile = board.profile(&me);
    }

    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn a_click_on_a_name_opens_its_page() {
        let root = std::env::temp_dir().join(format!("retzar-rank-menu-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
        let mut menu = Menu::new(crate::vfs::test_root(), &root).unwrap();
        let skin = MenuSkin::load(&assets).unwrap();
        menu.activate(Action::Open(Screen::Connection)).unwrap();
        menu.activate(Action::Net(NetAction::Ladder(Ladder::Duel)))
            .unwrap();
        assert_eq!(menu.screen, Screen::Ranking);
        let asked = std::mem::take(&mut menu.net.requests);
        assert_eq!(asked, [super::super::NetRequest::Ranking(Ladder::Duel)]);
        // Before the answer, and with nobody in it.
        skin.render(&menu);
        menu.net.ranking.ladders[0] = Some(Ranking::default());
        skin.render(&menu);
        fill_in(&mut menu, 60);
        let bar = skin.scrollbars(&menu);
        assert!(bar.len() == 1 && bar[0].max() == 40);
        menu.scroll = 40;
        let last = skin.widgets(&menu);
        let names: Vec<_> = last.iter().filter(|w| w.style == Style::Item).collect();
        assert_eq!(names.len(), ROWS);
        skin.render(&menu);
        menu.activate(names[3].action.clone()).unwrap();
        assert_eq!(menu.screen, Screen::Player);
        assert!(matches!(
            &menu.net.requests[..],
            [super::super::NetRequest::Profile(_)]
        ));
        fill_in(&mut menu, 60);
        skin.render(&menu);
        // Back to the ladder, then to the ways to play, without its link.
        menu.net.requests.clear();
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::Ranking);
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::Connection);
        assert_eq!(
            menu.net.requests.last(),
            Some(&super::super::NetRequest::Disconnect)
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
