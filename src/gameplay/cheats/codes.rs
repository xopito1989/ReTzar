//! The cheats as they are typed in the chat: «hm» and a command, as the
//! original reads them (parser 0x424c40). What each does is in
//! [`super::apply`], or the interface's when it only shows something.
use super::Cheat;
use crate::{
    lang::fill,
    world::{CLASSES, class},
};

/// What a line of the chat asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Code {
    /// A command for the simulation, on the selected objects if it takes any
    /// ([`takes_selection`]).
    Order(Cheat),
    /// «spawn class»: the next click on the map puts it there.
    Spawn(usize),
    /// «next»: the campaign's next map.
    Next,
    /// «map»: the name of the map being played.
    Map,
    /// «resign».
    Resign,
    /// «ischeater»: who used a cheat.
    IsCheater,
    /// «calc expression», with its result.
    Calc(String),
    /// «grid»: the cells of the map drawn, or no more.
    Grid,
    /// «threads»: what the game is running.
    Threads,
}

/// The code of the original that allows the cheats of a network game, once
/// every player typed it.
const PASSWORD: &str = "prettypleasewithsugarontop";

/// Whether the command acts on the selected objects.
pub fn takes_selection(cheat: &Cheat) -> bool {
    matches!(
        cheat,
        Cheat::God | Cheat::Usurp | Cheat::Spy | Cheat::Kingdom(_)
    )
}

/// The cheat a line of the chat is, in any case; none when it is a message,
/// and an error (to be shown) when what follows the command is wrong.
pub fn parse(line: &str) -> Option<Result<Code, String>> {
    let line = line.trim();
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let (word, rest) = (word.to_ascii_lowercase(), rest.trim());
    let command = word.strip_prefix("hm")?;
    let order = |cheat| Ok(Code::Order(cheat));
    Some(match command {
        PASSWORD => order(Cheat::Agree),
        "dvaleva" => order(Cheat::Resources(1)),
        "petleva" => order(Cheat::Resources(5)),
        "nopop" => order(Cheat::NoPop),
        "god" => order(Cheat::God),
        "nofog" => order(Cheat::NoFog),
        "reveal" => order(Cheat::Reveal),
        "notech" => order(Cheat::NoTech),
        "buildozer" => order(Cheat::InstantBuild),
        "hunt" => order(Cheat::Hunt),
        "usurp" => order(Cheat::Usurp),
        "spy" => order(Cheat::Spy),
        "discover" if rest.is_empty() => Err(usage("hmdiscover te_learning")),
        "discover" => order(Cheat::Discover(technology(rest))),
        "spawn" => match spawn_class(rest) {
            Some(class) => Ok(Code::Spawn(class)),
            None if rest.is_empty() => Err(usage("hmspawn eagle")),
            None => Err(fill("Unità o edificio sconosciuto: {}", &[&rest])),
        },
        "kingdom" => match rest.parse() {
            Ok(k @ (0..=8 | crate::gameplay::DISCORD_OWNER)) => order(Cheat::Kingdom(k)),
            _ => Err(usage("hmkingdom 4")),
        },
        "time" => clock(rest)
            .map(|minutes| Code::Order(Cheat::Time(minutes)))
            .ok_or_else(|| usage("hmtime 13:00")),
        "calc" => match calculate(rest) {
            Some(n) => Ok(Code::Calc(format!("{rest} = {n}"))),
            None => Err(usage("hmcalc 5*10")),
        },
        "next" => Ok(Code::Next),
        "map" => Ok(Code::Map),
        "resign" => Ok(Code::Resign),
        "ischeater" => Ok(Code::IsCheater),
        "grid" => Ok(Code::Grid),
        "threads" => Ok(Code::Threads),
        _ => return None,
    })
}

fn usage(example: &str) -> String {
    fill("Scrivi il trucco così: {}", &[&example])
}

/// The researches whose name in the game's files is spelled another way than
/// it is commonly written.
fn technology(name: &str) -> String {
    let name = name.to_ascii_lowercase();
    match name.as_str() {
        "te_buddhism" => "te_budhism".into(),
        "te_invisibility" => "te_invinsibility".into(),
        _ => name,
    }
}

/// The class «spawn» puts by that name: units, buildings and what is found
/// on a map; not the shots, items and marks of the class table.
fn spawn_class(name: &str) -> Option<usize> {
    let k = CLASSES.iter().position(|c| c.eq_ignore_ascii_case(name))?;
    let real = class::is_unit(k)
        || (class::TOWER_STONE..=class::EVILCASTLE).contains(&k)
        || class::is_deposit(k)
        || matches!(k, class::CRUSADEANCHOR | class::DUMMY);
    real.then_some(k)
}

/// `h` or `h:mm`, in minutes from midnight.
fn clock(text: &str) -> Option<u16> {
    let (h, m) = text.split_once(':').unwrap_or((text, "0"));
    let (h, m): (u16, u16) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// The value of an expression of numbers, `+ - * /` and parentheses, as it
/// is written.
fn calculate(text: &str) -> Option<String> {
    let bytes: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let mut at = 0;
    let value = sum(&bytes, &mut at, 0)?;
    if at != bytes.len() || !value.is_finite() {
        return None;
    }
    // At most four decimals, without the zeros at the end.
    let text = format!("{value:.4}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    Some(if text == "-0" { "0" } else { text }.to_owned())
}
/// Parentheses and signs one inside another: no line of the chat needs more.
const DEPTH: u32 = 64;
fn sum(b: &[u8], at: &mut usize, depth: u32) -> Option<f64> {
    let mut v = product(b, at, depth)?;
    while let Some(op @ (b'+' | b'-')) = b.get(*at) {
        *at += 1;
        let w = product(b, at, depth)?;
        v = if *op == b'+' { v + w } else { v - w };
    }
    Some(v)
}
fn product(b: &[u8], at: &mut usize, depth: u32) -> Option<f64> {
    let mut v = factor(b, at, depth)?;
    while let Some(op @ (b'*' | b'/')) = b.get(*at) {
        *at += 1;
        let w = factor(b, at, depth)?;
        v = if *op == b'*' { v * w } else { v / w };
    }
    Some(v)
}
fn factor(b: &[u8], at: &mut usize, depth: u32) -> Option<f64> {
    if depth > DEPTH {
        return None;
    }
    match b.get(*at)? {
        b'-' => {
            *at += 1;
            Some(-factor(b, at, depth + 1)?)
        }
        b'(' => {
            *at += 1;
            let v = sum(b, at, depth + 1)?;
            (b.get(*at) == Some(&b')')).then(|| *at += 1)?;
            Some(v)
        }
        _ => {
            let from = *at;
            while b.get(*at).is_some_and(|c| c.is_ascii_digit() || *c == b'.') {
                *at += 1;
            }
            std::str::from_utf8(&b[from..*at]).ok()?.parse().ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_are_read_in_any_case_and_messages_are_left_alone() {
        let order = |c| Some(Ok(Code::Order(c)));
        assert_eq!(parse("hmprettypleasewithsugarontop"), order(Cheat::Agree));
        assert_eq!(parse(" HmDvaleva "), order(Cheat::Resources(1)));
        assert_eq!(parse("hmpetleva"), order(Cheat::Resources(5)));
        assert_eq!(parse("hmkingdom 4"), order(Cheat::Kingdom(4)));
        assert_eq!(parse("hmtime 13:30"), order(Cheat::Time(13 * 60 + 30)));
        assert_eq!(parse("hmtime 7"), order(Cheat::Time(7 * 60)));
        assert_eq!(
            parse("hmdiscover TE_Buddhism"),
            order(Cheat::Discover("te_budhism".into()))
        );
        assert_eq!(parse("hmspawn eagle"), Some(Ok(Code::Spawn(class::EAGLE))));
        for wrong in [
            "hmspawn",
            "hmspawn arrow",
            "hmkingdom",
            "hmkingdom 9",
            "hmtime 24:00",
            "hmdiscover",
            "hmcalc",
        ] {
            assert!(matches!(parse(wrong), Some(Err(_))), "{wrong}");
        }
        for message in ["hm", "hmm, vale", "hola", "hmgodo", "eh hmgod", ""] {
            assert_eq!(parse(message), None, "{message}");
        }
    }

    #[test]
    fn the_calculator_follows_the_usual_order() {
        for (text, value) in [
            ("5*10", "50"),
            ("2 + 3 * 4", "14"),
            ("(2+3)*4", "20"),
            ("-3 - -1", "-2"),
            ("10/4", "2.5"),
            ("0*-1", "0"),
        ] {
            assert_eq!(calculate(text).as_deref(), Some(value), "{text}");
        }
        for wrong in ["", "5*", "1/0", "2 3 x", "(1", &"(".repeat(200)] {
            assert_eq!(calculate(wrong), None, "{wrong}");
        }
    }
}
