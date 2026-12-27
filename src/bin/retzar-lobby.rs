//! retzar-lobby: the lobby of ReTzar's online mode. It keeps the rooms and
//! hands each game to a relay (retzar-relay). See docs/servidor-online.md.
//!
//! cargo build --release --no-default-features --bin retzar-lobby
use retzar::net::lobby;
use std::time::Duration;

const HELP: &str = "\
retzar-lobby: lista de partidas y salas del modo online de ReTzar

Se configura con variables de entorno:
  RETZAR_SECRET o RETZAR_SECRET_FILE   secreto compartido con los relays
                                       (32 caracteres o más)
  RETZAR_TLS_CERT, RETZAR_TLS_KEY      certificado y clave (PEM)
  RETZAR_TLS=off                       sin cifrar, solo para pruebas locales
  RETZAR_LOBBY_BIND                    jugadores (por defecto 0.0.0.0:47610)
  RETZAR_DATA                          carpeta de la clasificatoria (sin ella no se guarda)
  RETZAR_LINK_BIND                     relays (por defecto 127.0.0.1:47612)

  --check   comprueba que el servidor de esta máquina responde
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let var = |name: &str, default: String| std::env::var(name).unwrap_or(default);
    let bind = var("RETZAR_LOBBY_BIND", format!("0.0.0.0:{}", lobby::PORT));
    let link = var(
        "RETZAR_LINK_BIND",
        format!("127.0.0.1:{}", lobby::LINK_PORT),
    );
    if args.iter().any(|a| a == "--check") {
        std::process::exit(!retzar::net::serve::answers(&bind) as i32);
    }
    let started = lobby::Settings::read().and_then(|settings| lobby::start(&bind, &link, settings));
    match started {
        Ok(l) => {
            eprintln!(
                "retzar-lobby {}: jugadores en {}, relays en {} (protocolo {})",
                env!("CARGO_PKG_VERSION"),
                l.players.address,
                l.relays.address,
                retzar::net::PROTOCOL
            );
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        Err(e) => {
            eprintln!("retzar-lobby: {e}");
            std::process::exit(1);
        }
    }
}
