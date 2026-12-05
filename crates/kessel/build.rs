//! The app's build: checks the flow documents in `flows/` against kessel-proc's signatures and
//! compiles them in, then gathers the migrations of rannoch-events and kessel-spice into the
//! committed `migrations/` and writes `schema.json` there, each file only when its bytes differ,
//! as rannoch's `docs/app-crates.md` describes.

use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

/// The migrations directory of every crate with tables.
const CRATES: &[&str] = &[rannoch_events::MIGRATIONS_DIR, kessel_spice::MIGRATIONS_DIR];

fn main() -> Result<(), Box<dyn Error>> {
    rannoch_processor::compile(Path::new("flows"), &[kessel_proc::SIGNATURES]);
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR")?).join("migrations");
    fs::create_dir_all(&here)?;
    let mut wanted = Vec::new();
    for dir in CRATES {
        println!("cargo:rerun-if-changed={dir}");
        for entry in fs::read_dir(dir)? {
            let from = entry?.path();
            if is_json(&from) {
                let name = from
                    .file_name()
                    .ok_or("a migration file has no name")?
                    .to_owned();
                write_if_changed(&here.join(&name), &fs::read(&from)?)?;
                wanted.push(name);
            }
        }
    }
    let schema = OsString::from("schema.json");
    for entry in fs::read_dir(&here)? {
        let path = entry?.path();
        if is_json(&path)
            && path
                .file_name()
                .is_some_and(|n| n != schema && !wanted.iter().any(|w| w == n))
        {
            fs::remove_file(path)?;
        }
    }
    let migrations = migratr::load_dir(&here)?;
    let mut exec = migratr::RusqliteExecutor::new(rusqlite::Connection::open_in_memory()?);
    migratr::up(&mut exec, &migrations, None)?;
    let scratch = PathBuf::from(std::env::var("OUT_DIR")?).join("schema");
    fs::create_dir_all(&scratch)?;
    migratr::write_schema(&mut exec, &scratch)?;
    write_if_changed(&here.join(&schema), &fs::read(scratch.join(&schema))?)?;
    Ok(())
}

fn is_json(path: &Path) -> bool {
    path.extension().is_some_and(|x| x == "json")
}

/// Writes `body` to `to` only when the file's bytes differ, so an unchanged build leaves the
/// committed files untouched.
fn write_if_changed(to: &Path, body: &[u8]) -> Result<(), Box<dyn Error>> {
    if fs::read(to).ok().as_deref() != Some(body) {
        fs::write(to, body)?;
    }
    Ok(())
}
