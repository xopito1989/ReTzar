//! retzar-relay: carries the games of ReTzar's online mode that the lobby
//! (retzar-lobby) opens on it. See docs/servidor-online.md.
//!
//! cargo build --release --no-default-features --bin retzar-relay
use retzar::net::{lobby, relay};
use std::time::Duration;

const HELP: &str = "\
retzar-relay: transporte de las partidas del modo online de ReTzar

Se configura con variables de entorno:
  RETZAR_SECRET o RETZAR_SECRET_FILE   secreto compartido con el lobby
                                       (32 caracteres o más)
  RETZAR_TLS_CERT, RETZAR_TLS_KEY      certificado y clave (PEM)
  RETZAR_TLS=off                       sin cifrar, solo para pruebas locales
  RETZAR_RELAY_PUBLIC                  dominio:puerto donde lo alcanzan los
                                       jugadores (obligatorio)
  RETZAR_RELAY_BIND                    jugadores (por defecto 0.0.0.0:47611)
  RETZAR_LOBBY_LINK                    puerto de relays del lobby
                                       (por defecto 127.0.0.1:47612)
  RETZAR_RELAY_GAMES                   partidas a la vez (por defecto 200)

  --check   comprueba que el servidor de esta máquina responde
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let var = |name: &str, default: String| std::env::var(name).unwrap_or(default);
    let bind = var("RETZAR_RELAY_BIND", format!("0.0.0.0:{}", relay::PORT));
    if args.iter().any(|a| a == "--check") {
        std::process::exit(!retzar::net::serve::answers(&bind) as i32);
    }
    let started = lobby::Settings::read().and_then(|settings| {
        let public = var("RETZAR_RELAY_PUBLIC", String::new());
        if public.trim().is_empty() {
            return Err("falta RETZAR_RELAY_PUBLIC (dominio:puerto)".into());
        }
        let games = var("RETZAR_RELAY_GAMES", relay::GAMES.to_string());
        let place = relay::Place {
            bind,
            public: public.trim().into(),
            lobby: var(
                "RETZAR_LOBBY_LINK",
                format!("127.0.0.1:{}", lobby::LINK_PORT),
            ),
            games: games
                .trim()
                .parse()
                .map_err(|_| format!("RETZAR_RELAY_GAMES no es un número: {games}"))?,
        };
        relay::start(place, settings)
    });
    match started {
        Ok(r) => {
            eprintln!(
                "retzar-relay {}: jugadores en {} (protocolo {})",
                env!("CARGO_PKG_VERSION"),
                r.players.address,
                retzar::net::PROTOCOL
            );
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        Err(e) => {
            eprintln!("retzar-relay: {e}");
            std::process::exit(1);
        }
    }
}
