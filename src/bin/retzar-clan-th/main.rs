//! The campaign of the TH clan, a gift of the players' community: six maps
//! and their `campaign.txt`, written to a folder that goes in `Campaign`
//! beside the game. The story follows the clan's own, as told in «HISTORIA
//! DE TZAR: EL CLAN TH»; the maps and the lines are new.
//!
//! `retzar-clan-th --source ReTzar.dat --to "Campaign/El clan TH"`
mod kit;
mod missions;

use retzar::{Result, assets::GameAssets};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |key: &str| args.windows(2).find(|a| a[0] == key).map(|a| a[1].clone());
    let (Some(source), Some(to)) = (value("--source"), value("--to")) else {
        eprintln!("retzar-clan-th --source ReTzar.dat --to CARPETA");
        std::process::exit(2);
    };
    if let Err(e) = write(Path::new(&source), Path::new(&to)) {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn write(source: &Path, to: &Path) -> Result<()> {
    if source.is_file() {
        retzar::vfs::mount(source)?;
    }
    let assets = GameAssets::open(source)?;
    std::fs::create_dir_all(to)?;
    for make in missions::ALL {
        let (name, bytes) = make(&assets)?;
        std::fs::write(to.join(&name), bytes)?;
        println!("{name}");
    }
    std::fs::write(to.join("campaign.txt"), missions::DESCRIPTION)?;
    Ok(())
}
