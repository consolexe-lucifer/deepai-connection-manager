//! Generates assets/app.ico (and tray variants) from the icon renderer.
//! Run with: cargo run --release --example make_icon

use std::path::PathBuf;

use deepai_connection_manager::icon::{write_ico, Tile};

fn main() -> std::io::Result<()> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets)?;
    write_ico(
        &assets.join("app.ico"),
        &[16, 20, 24, 32, 40, 48, 64, 128, 256],
        Tile::Dark,
    )?;
    write_ico(&assets.join("tray-dark.ico"), &[16, 20, 24, 32], Tile::Dark)?;
    write_ico(
        &assets.join("tray-light.ico"),
        &[16, 20, 24, 32],
        Tile::Light,
    )?;
    println!("icons written to {}", assets.display());
    Ok(())
}
