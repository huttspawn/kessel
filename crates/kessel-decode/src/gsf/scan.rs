//! A GSF ability's base stats, ported from the oracle branch's `kessel/src/schema/gsf_ability.rs`,
//! and their labels, ported from the ability section of its `gsf_stat_dictionary.rs` and
//! `gsf_stat_dictionary.toml`.
//!
//! The scan reads `<id byte> 04 <f32 LE>` records, the id given as the two bytes read as a u16 LE
//! (0x04XX), skipping the opaque tokens whose inner bytes would otherwise read as records: a
//! typed string `01 06 <len> <ascii>`, a rank-text reference `CE 0B <byte> 04 00 00 01 <byte>`, a
//! template GUID `CF 40 <8 bytes>` and a content GUID `CF E0 <6 bytes>`. A record is refused when
//! its f32 bytes start an opaque token at their first or second byte, or its value is not finite,
//! is zero, or lies outside 0.01 to 100,000 in magnitude.

/// The magnitudes a stat's value may take.
const MIN_MAGNITUDE: f32 = 0.01;
const MAX_MAGNITUDE: f32 = 100_000.0;

/// The dictionary's ability stats: id, label, and whether it is verified (else a guess).
const LABELS: [(u16, &str, bool); 10] = [
    (0x0402, "cooldown_seconds", true),
    (0x0403, "scaling_factor", false),
    (0x0421, "range_units", true),
    (0x0410, "chargeup_time_seconds", true),
    (0x0439, "damage_value", true),
    (0x04f8, "engine_power_cost_ratio", true),
    (0x04f7, "shield_power_cost_ratio", true),
    (0x04f9, "weapon_power_cost_ratio", true),
    (0x041a, "charge_time_seconds", false),
    (0x0407, "range_units", true),
];

/// The dictionary's per-ability labels, which win over [`LABELS`] for an ability whose FQN starts
/// with the prefix: prefix, id, label, and whether it is verified.
const OVERRIDES: [(&str, u16, &str, bool); 2] = [
    (
        "abl.spvp.drone.sentry_sniper.railgun",
        0x0403,
        "weapon_cooldown_seconds",
        true,
    ),
    (
        "abl.spvp.drone.sentry_missile.missile",
        0x0403,
        "weapon_cooldown_seconds",
        false,
    ),
];

/// The label the dictionary gives the stat `id` of the ability `fqn` as verified: its override
/// for the ability, the longest prefix first, else its label for the id. None when the dictionary
/// gives it only as a guess, or not at all.
pub(super) fn label(id: u16, fqn: &str) -> Option<&'static str> {
    let mut overrides: Vec<&(&str, u16, &str, bool)> = OVERRIDES
        .iter()
        .filter(|o| o.1 == id && fqn.starts_with(o.0))
        .collect();
    overrides.sort_by_key(|o| std::cmp::Reverse(o.0.len()));
    let (label, verified) = match overrides.first() {
        Some(o) => (o.2, o.3),
        None => LABELS.iter().find(|l| l.0 == id).map(|l| (l.1, l.2))?,
    };
    verified.then_some(label)
}

/// Every stat record of an ability's payload, in the order read: its id and value.
pub(super) fn stats(payload: &[u8]) -> Vec<(u16, f32)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < payload.len() {
        if let Some(consumed) = opaque(payload, i) {
            i += consumed;
        } else if let Some(record) = record(payload, i) {
            out.push(record);
            i += 6;
        } else {
            i += 1;
        }
    }
    out
}

/// The length of the opaque token at `i`, if one starts there.
fn opaque(payload: &[u8], i: usize) -> Option<usize> {
    let rest = payload.get(i..)?;
    match (rest.first()?, rest.get(1)) {
        (0x01, Some(0x06)) => {
            let end = 3 + usize::from(*rest.get(2)?);
            let text = rest.get(3..end)?;
            text.iter().all(|b| (32..127).contains(b)).then_some(end)
        }
        (0xCE, Some(0x0B))
            if rest.len() >= 8
                && rest[3] == 0x04
                && rest[4] == 0
                && rest[5] == 0
                && rest[6] == 1 =>
        {
            Some(8)
        }
        (0xCF, Some(0x40)) if rest.len() >= 10 => Some(10),
        (0xCF, Some(0xE0)) if rest.len() >= 8 => Some(8),
        _ => None,
    }
}

/// Whether an opaque token starts at `rest[at]`.
fn starts_opaque(rest: &[u8], at: usize) -> bool {
    matches!(
        (rest.get(at), rest.get(at + 1)),
        (Some(0xCE), Some(0x0B)) | (Some(0xCF), Some(0x40 | 0xE0))
    )
}

/// The record `<id byte> 04 <f32 LE>` at `i`, if one is there.
fn record(payload: &[u8], i: usize) -> Option<(u16, f32)> {
    let rest = payload.get(i..i + 6)?;
    if rest[1] != 0x04 || starts_opaque(payload.get(i..)?, 2) || starts_opaque(payload.get(i..)?, 3)
    {
        return None;
    }
    let value = f32::from_le_bytes([rest[2], rest[3], rest[4], rest[5]]);
    let magnitude = value.abs();
    if !value.is_finite() || value == 0.0 || !(MIN_MAGNITUDE..=MAX_MAGNITUDE).contains(&magnitude) {
        return None;
    }
    Some((u16::from_le_bytes([rest[0], rest[1]]), value))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn rec(id: u16, value: f32) -> Vec<u8> {
        let mut b = id.to_le_bytes().to_vec();
        b.extend_from_slice(&value.to_le_bytes());
        b
    }

    #[test]
    fn a_cooldown_record_between_noise() {
        let mut payload = vec![0xAA; 35];
        payload.extend(rec(0x0402, 30.0));
        payload.extend([0xCB, 0x51, 0x3F, 0xE5, 0x41]);
        assert!(stats(&payload).contains(&(0x0402, 30.0)));
    }

    #[test]
    fn zero_tiny_huge_and_non_finite_values_are_refused() {
        let mut payload = rec(0x0400, -0.006_387_935);
        payload.extend(rec(0x0402, 0.0));
        payload.extend(rec(0x0402, f32::INFINITY));
        payload.extend(rec(0x0402, f32::NAN));
        payload.extend(rec(0x0400, -536_576.1));
        assert_eq!(stats(&payload), [] as [(u16, f32); 0]);
    }

    #[test]
    fn a_high_byte_other_than_04_is_no_record() {
        let mut payload = rec(0x0502, 30.0);
        payload.extend(rec(0x0402, 30.0));
        assert_eq!(stats(&payload), [(0x0402, 30.0)]);
    }

    #[test]
    fn records_come_in_payload_order_and_keep_negative_values() {
        let mut payload = rec(0x0402, -1.0);
        payload.extend([0xAA, 0xAA]);
        payload.extend(rec(0x0421, 30.0));
        assert_eq!(stats(&payload), [(0x0402, -1.0), (0x0421, 30.0)]);
    }

    #[test]
    fn opaque_tokens_are_skipped_whole() {
        let mut payload = vec![0xCE, 0x0B, 0xBA, 0x04, 0x00, 0x00, 0x01, 0x05];
        payload.extend([0x01, 0x06, 0x0F]);
        payload.extend(b"spvp_barrelroll");
        payload.extend([0xCF, 0x40]);
        payload.extend([0xAA; 8]);
        payload.extend([0xCF, 0xE0]);
        payload.extend([0xBB; 6]);
        payload.extend(rec(0x0402, 30.0));
        assert_eq!(stats(&payload), [(0x0402, 30.0)]);
    }

    #[test]
    fn a_record_whose_value_starts_a_token_is_refused() {
        assert_eq!(
            stats(&[0x09, 0x04, 0x04, 0xCE, 0x0B, 0xC6, 0xAA, 0xBB]),
            [] as [(u16, f32); 0]
        );
        assert_eq!(
            stats(&[0x35, 0x04, 0xCF, 0xE0, 0x00, 0xC2, 0xAA, 0xBB]),
            [] as [(u16, f32); 0]
        );
    }

    #[test]
    fn labels_are_given_only_where_the_dictionary_verified_them() {
        assert_eq!(
            label(0x0402, "abl.spvp.engine.koiogran"),
            Some("cooldown_seconds")
        );
        assert_eq!(label(0x0403, "abl.spvp.engine.koiogran"), None);
        assert_eq!(
            label(0x0403, "abl.spvp.drone.sentry_sniper.railgun"),
            Some("weapon_cooldown_seconds")
        );
        assert_eq!(label(0x0403, "abl.spvp.drone.sentry_missile.missile"), None);
        assert_eq!(label(0x041a, "abl.spvp.drone.sentry_sniper.railgun"), None);
        assert_eq!(label(0x0499, "abl.spvp.engine.koiogran"), None);
    }
}
