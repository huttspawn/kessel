//! The names of fields, classes, enums and associations, by id (FR-KESSEL-037). A name proves
//! nothing by being here: it is a record's only when its hash is the one the build's client.gom
//! holds for the id.

use std::collections::HashMap;

use crate::Error;

/// The names by id, 16 lowercase hexadecimal digits.
const NAMES: &str = include_str!("../data/names.json");

/// Each name kessel-decode carries, by its id as 16 lowercase hexadecimal digits.
///
/// # Errors
/// [`Error`] when `data/names.json` is not an object of texts.
pub fn names() -> Result<HashMap<&'static str, &'static str>, Error> {
    serde_json::from_str(NAMES).map_err(|e| Error::Layout(format!("names.json: {e}")))
}
