//! Takes audium's command line out of audium itself: the file it is in, and the
//! version, from the very crate that `bin/audium` pins. `audium --help` is then
//! what that release says, and not a copy that has to follow it.
//!
//! The file and not the crate, because the crate keeps it to itself, and on
//! anything but a web page comes with a sound card to be linked to.

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use serde_json::Value;

fn main() -> Result<(), Box<dyn Error>> {
    let root = Path::new(&env::var("CARGO_MANIFEST_DIR")?).join("../..");
    let asked = Command::new(env::var("CARGO")?)
        .args(["metadata", "--format-version", "1", "--locked"])
        .current_dir(&root)
        .output()?;
    if !asked.status.success() {
        return Err(String::from_utf8_lossy(&asked.stderr).into());
    }

    let metadata: Value = serde_json::from_slice(&asked.stdout)?;
    let audium = metadata["packages"]
        .as_array()
        .and_then(|all| all.iter().find(|package| package["name"] == "audium"))
        .ok_or("audium is not in the workspace")?;
    let field = |name: &str| audium[name].as_str().ok_or("audium has no such field");
    let cli = PathBuf::from(field("manifest_path")?).with_file_name("src/cli.rs");

    // Without the comment about the file, which is only allowed to open one.
    let code: String = fs::read_to_string(&cli)
        .map_err(|error| format!("{}: {error}", cli.display()))?
        .lines()
        .filter(|line| !line.starts_with("//!"))
        .flat_map(|line| [line, "\n"])
        .collect();
    fs::write(Path::new(&env::var("OUT_DIR")?).join("audium.rs"), code)?;

    let mut out = std::io::stdout();
    for line in [
        format!("rustc-env=AUDIUM_VERSION={}", field("version")?),
        format!("rerun-if-changed={}", cli.display()),
        format!("rerun-if-changed={}", root.join("Cargo.lock").display()),
        "rerun-if-changed=build.rs".to_owned(),
    ] {
        std::io::Write::write_all(&mut out, format!("cargo::{line}\n").as_bytes())?;
    }
    Ok(())
}
