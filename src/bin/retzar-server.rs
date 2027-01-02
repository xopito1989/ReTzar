//! retzar-server: the room server of ReTzar's network games. The players
//! find each other's rooms on it, and it hands out their orders.
//!
//! cargo build --release --no-default-features --bin retzar-server
use std::time::Duration;

const HELP: &str = "\
retzar-server: servidor de salas para las partidas en red de ReTzar

Uso: retzar-server [--port PUERTO] [--bind DIRECCIÓN]
  --port PUERTO      puerto TCP (por defecto 47600)
  --bind DIRECCIÓN   interfaz donde escuchar (por defecto 0.0.0.0, todas)

Los jugadores escriben en el juego la dirección de este ordenador
(IP pública, nombre de dominio o IP de Hamachi/Radmin VPN).
Abre el puerto TCP en el router o en el cortafuegos si juegan desde fuera.
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{HELP}");
        return;
    }
    let value = |key: &str| {
        args.iter()
            .position(|a| a == key)
            .and_then(|i| args.get(i + 1))
            .cloned()
    };
    let port = value("--port")
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(retzar::net::DEFAULT_PORT);
    let bind = value("--bind").unwrap_or_else(|| "0.0.0.0".into());
    let address = if bind.contains(':') && !bind.starts_with('[') {
        format!("[{bind}]:{port}")
    } else {
        format!("{bind}:{port}")
    };
    // Beside the program: its games go on if it closes and opens again.
    let folder = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(retzar::net::journal::SERVER_FOLDER)))
        .unwrap_or_else(|| retzar::net::journal::SERVER_FOLDER.into());
    match retzar::net::server::spawn_keeping(&address, &folder) {
        Ok(h) => {
            eprintln!(
                "retzar-server {} escuchando en {} (protocolo {})",
                env!("CARGO_PKG_VERSION"),
                h.address,
                retzar::net::PROTOCOL
            );
            loop {
                std::thread::sleep(Duration::from_secs(3600));
            }
        }
        Err(e) => {
            eprintln!("No se pudo abrir {address}: {e}");
            std::process::exit(1);
        }
    }
}
