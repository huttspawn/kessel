//! The build's `spice_build` row: its key `branch:codeChangelist:dbVersion` and its version from
//! /resources/version.txt (read through kessel-decode's `read_version`), `valid_ms` from the day
//! the operator gives, and `steam_buildid` from Steam's `appmanifest_<app>.acf` when present.

use std::io::ErrorKind;
use std::path::Path;

use serde_json::{Value, json};

use crate::{Branch, Error, Load};

/// The build's key and its `spice_build` row, from its version.txt bytes `version`.
pub(crate) fn row(load: &Load, version: &[u8]) -> Result<(String, Value), Error> {
    let read = kessel_decode::read_version(version, &serde_json::Map::new())
        .map_err(|e| Error::Unit(e.to_string()))?;
    let build = format!(
        "{}:{}:{}",
        load.branch.name(),
        read["code_changelist"],
        read["db_version"]
    );
    let row = json!({
        "build": build,
        "branch": load.branch.name(),
        "valid_ms": valid_ms(load.valid)?,
        "apes_version": read["apes_version"],
        "code_changelist": read["code_changelist"],
        "db_version": read["db_version"],
        "steam_buildid": steam_buildid(load.assets, load.branch)?,
    });
    Ok((build, row))
}

/// 00:00 UTC of the day `day` (`YYYY-MM-DD`), in milliseconds since the Unix epoch.
pub(crate) fn valid_ms(day: &str) -> Result<i64, Error> {
    let bad = || Error::Valid(day.to_owned());
    let parts: Vec<&str> = day.split('-').collect();
    let [y, m, d] = parts.as_slice() else {
        return Err(bad());
    };
    if y.len() != 4 || m.len() != 2 || d.len() != 2 {
        return Err(bad());
    }
    let number = |s: &str| s.parse::<i64>().map_err(|_| bad());
    let (y, m, d) = (number(y)?, number(m)?, number(d)?);
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days_in_month = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return Err(bad()),
    };
    if !(1..=days_in_month).contains(&d) {
        return Err(bad());
    }
    // Days from the civil date (Howard Hinnant's days_from_civil).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Ok((era * 146_097 + doe - 719_468) * 86_400_000)
}

/// The buildid of `appmanifest_<app>.acf` in the Steam library's steamapps directory, which is
/// `<assets>/../../../` of the assets directory's real path; none when that file is absent.
fn steam_buildid(assets: &Path, branch: Branch) -> Result<Value, Error> {
    let app = match branch {
        Branch::Live => 1_286_830,
        Branch::Pts => 1_433_120,
    };
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| Error::Io { path, source }
    };
    let real = assets.canonicalize().map_err(io(assets))?;
    let Some(steamapps) = real.ancestors().nth(3) else {
        return Ok(Value::Null);
    };
    let manifest = steamapps.join(format!("appmanifest_{app}.acf"));
    let text = match std::fs::read_to_string(&manifest) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Value::Null),
        Err(e) => return Err(io(&manifest)(e)),
    };
    // A line `"buildid"		"25812320"`.
    let buildid = text.lines().find_map(|line| {
        let rest = line.trim().strip_prefix("\"buildid\"")?;
        rest.trim().trim_matches('"').parse::<i64>().ok()
    });
    Ok(buildid.map_or(Value::Null, |b| json!(b)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::{row, valid_ms};
    use crate::{Branch, Load};

    /// FR-KESSEL-043, rule 01a2428e-d09b-7430-b77a-608726b0d6f1.
    #[test]
    fn a_build_is_loaded_as_the_branch_given() {
        let load = Load {
            assets: env!("CARGO_MANIFEST_DIR").as_ref(),
            branch: Branch::Live,
            valid: "2026-12-04",
            spice: "".as_ref(),
        };
        let version = b"apesVersion=3106.1.2\ncodeChangelist=1078953\ndbVersion=20261107163121\n";
        let (build, row) = row(&load, version).unwrap();
        assert_eq!(build, "live:1078953:20261107163121");
        assert_eq!(row["build"], build);
        assert_eq!(row["branch"], "live");
    }

    #[test]
    fn a_day_is_its_midnight_utc() {
        assert_eq!(valid_ms("1970-01-01").unwrap_or(-1), 0);
        assert_eq!(valid_ms("2026-12-04").unwrap_or(-1), 1_796_342_400_000);
        assert_eq!(valid_ms("2024-02-29").unwrap_or(-1), 1_709_164_800_000);
    }

    #[test]
    fn what_is_not_a_day_is_refused() {
        for day in [
            "2026-13-01",
            "2026-02-30",
            "2025-02-29",
            "26-12-04",
            "2026-12-4",
            "today",
        ] {
            assert!(valid_ms(day).is_err(), "{day}");
        }
    }
}
