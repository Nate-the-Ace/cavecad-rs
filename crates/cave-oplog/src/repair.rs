//! Repairing damaged changes one at a time.
//!
//! A recovery ([`crate::recover`] with [`crate::Keep::Readable`]) keeps every change that still checks out and sets the
//! damaged ones aside in the new log's quarantine, each with its row as it was read. This module is what can be tried on
//! one of those rows, in the order of how sure the result is:
//!
//! 1. [`sound_rows_missing_from`]: the same change found whole in another copy of the cave. Exact.
//! 2. [`repair_by_hash`]: the hash is of the content, so for small damage the content can be searched until the hash
//!    matches again. A match is proof: exact.
//! 3. [`accept_as_read`]: the content still reads as a change, but nothing proves it is the one that was written (the
//!    damage may be in the hash, or in the content in a way that still parses). The person decides.
//! 4. Typing it again, which is a new edit and not this module's business.
//!
//! Nothing here changes a log: each function returns rows for the caller to append. Because changes commute (the stamp
//! decides, not the order of arrival), a row repaired later goes in exactly where it belonged.

use crate::error::OplogError;
use crate::row::OpRow;
use crate::store::OpStore;
use crate::txn::QuarantineRow;
use std::collections::BTreeSet;

/// The reason a row whose hash does not match its content is quarantined with (both stores use it).
pub const HASH_MISMATCH: &str = "the hash does not match the content";
/// The `meta` key listing the damaged changes a person has dealt with by hand (typed again, or left out for good), as
/// a JSON array of `"actor:clock"`.
pub const SETTLED_KEY: &str = "repairs_settled";

/// The row a quarantine entry holds (its `raw` is the row as text, hash in hex), or `None` when it cannot be read back.
pub fn quarantined_row(q: &QuarantineRow) -> Option<OpRow> {
    let v: serde_json::Value = serde_json::from_str(&q.raw).ok()?;
    let a = v.as_array()?;
    let num = |i: usize| a.get(i)?.as_str()?.parse::<u64>().ok();
    let text = |i: usize| Some(a.get(i)?.as_str()?.to_string());
    Some(OpRow {
        actor: num(0)?,
        clock: num(1)?,
        txn: num(2)?,
        kind: text(3)?,
        field: text(4)?,
        target_id: text(5)?,
        pv: a.get(6)?.as_u64()? as u32,
        payload: text(7)?,
        op_hash: crate::canon::unhex(a.get(8)?.as_str()?)?,
        recorded_at: None,
    })
}

/// The stamps a person has settled by hand.
pub async fn settled<S: OpStore>(store: &S) -> Result<BTreeSet<(u64, u64)>, OplogError> {
    let text = store.meta(SETTLED_KEY).await?.unwrap_or_default();
    let list: Vec<String> = serde_json::from_str(&text).unwrap_or_default();
    Ok(list
        .iter()
        .filter_map(|s| {
            let (a, c) = s.split_once(':')?;
            Some((a.parse().ok()?, c.parse().ok()?))
        })
        .collect())
}

/// Marks a damaged change as dealt with by hand, so it is no longer listed as open.
pub async fn settle<S: OpStore>(store: &S, key: (u64, u64)) -> Result<(), OplogError> {
    let mut all = settled(store).await?;
    all.insert(key);
    let list: Vec<String> = all.iter().map(|(a, c)| format!("{a}:{c}")).collect();
    store
        .set_meta(
            SETTLED_KEY,
            &serde_json::to_string(&list).unwrap_or_default(),
        )
        .await
}

/// The damaged changes of a log that are still open: set aside for a hash that does not match, not since restored (no
/// row is held under their stamp) and not settled by hand. One per stamp, oldest stamp first.
pub async fn open_parts<S: OpStore>(store: &S) -> Result<Vec<OpRow>, OplogError> {
    let held: BTreeSet<(u64, u64)> = store
        .read_ops(0)
        .await?
        .iter()
        .map(|(_, r)| r.semantic_key())
        .collect();
    let done = settled(store).await?;
    let mut seen = BTreeSet::new();
    let mut out: Vec<OpRow> = store
        .quarantine()
        .await?
        .iter()
        .filter(|q| q.reason == HASH_MISMATCH)
        .filter_map(quarantined_row)
        .filter(|r| {
            let k = r.semantic_key();
            !held.contains(&k) && !done.contains(&k) && seen.insert(k)
        })
        .collect();
    out.sort_by_key(|r| (r.clock, r.actor));
    Ok(out)
}

/// Route 1. The sound rows `other` holds that `ours` does not (by stamp): every change another copy of the cave can
/// give back, the damaged ones and the ones that went missing altogether. Only rows whose own hash matches are taken, so
/// a copy that is itself damaged can still be used. In the order the other copy holds them.
pub async fn sound_rows_missing_from<S: OpStore, T: OpStore>(
    ours: &S,
    other: &T,
) -> Result<Vec<OpRow>, OplogError> {
    let held: BTreeSet<(u64, u64)> = ours
        .read_ops(0)
        .await?
        .iter()
        .map(|(_, r)| r.semantic_key())
        .collect();
    let mut taken = BTreeSet::new();
    Ok(other
        .read_ops(0)
        .await?
        .into_iter()
        .map(|(_, r)| r)
        .filter(|r| !held.contains(&r.semantic_key()))
        .filter(|r| r.compute_hash().ok() == Some(r.op_hash))
        .filter(|r| taken.insert(r.semantic_key()))
        .collect())
}

/// How much work [`repair_by_hash`] may do by default: about the bytes it may hash (a few seconds in a browser).
pub const DEFAULT_WORK: u64 = 400_000_000;

/// Route 2. Searches for the content the row's hash was made from, assuming the damage is small: one flipped bit, one
/// replaced byte, or one character that could not be read as text (the Unicode replacement character). Looks in the
/// payload, the kind, the field name, the object id and the stamp. Returns the row with its content restored, whose hash
/// then matches: that match is the proof, so the result is exact and not a guess. `None` when nothing that small
/// explains the damage (larger damage, or damage in the hash itself), or when `work` (roughly bytes hashed) runs out.
pub fn repair_by_hash(row: &OpRow, work: u64) -> Option<OpRow> {
    let want = row.op_hash;
    let cost = (row.payload.len() + row.field.len() + row.kind.len() + 96) as u64;
    let mut left = work;
    let mut hit = |r: &OpRow| -> Option<bool> {
        left = left.checked_sub(cost)?;
        Some(r.compute_hash().ok() == Some(want))
    };
    if hit(row)? {
        return Some(row.clone()); // nothing is wrong with it
    }
    // the stamp and payload version: one flipped bit
    for bit in 0..64 {
        for which in 0..2 {
            let mut r = row.clone();
            if which == 0 {
                r.actor ^= 1 << bit;
            } else {
                r.clock ^= 1 << bit;
            }
            if hit(&r)? {
                return Some(r);
            }
        }
    }
    for bit in 0..32 {
        let mut r = row.clone();
        r.pv ^= 1 << bit;
        if hit(&r)? {
            return Some(r);
        }
    }
    // the text columns, cheapest first; `put` writes a candidate back into a copy of the row
    type Put = fn(&mut OpRow, String);
    let columns: [(&str, Put); 4] = [
        (&row.kind, |r, s| r.kind = s),
        (&row.field, |r, s| r.field = s),
        (&row.target_id, |r, s| r.target_id = s),
        (&row.payload, |r, s| r.payload = s),
    ];
    // a character that could not be read as text: any ASCII character may have stood there
    for (text, put) in &columns {
        let lost: Vec<usize> = text.match_indices('\u{fffd}').map(|(i, _)| i).collect();
        if lost.len() != 1 {
            continue;
        }
        let (before, after) = (&text[..lost[0]], &text[lost[0] + '\u{fffd}'.len_utf8()..]);
        for c in 0u8..128 {
            let mut r = row.clone();
            put(&mut r, format!("{before}{}{after}", c as char));
            if hit(&r)? {
                return Some(r);
            }
        }
    }
    // one flipped bit, then one replaced byte
    for all_values in [false, true] {
        for (text, put) in &columns {
            let bytes = text.as_bytes();
            for at in 0..bytes.len() {
                let tries: Vec<u8> = if all_values {
                    (0u8..=255).filter(|b| *b != bytes[at]).collect()
                } else {
                    (0..8).map(|bit| bytes[at] ^ (1 << bit)).collect()
                };
                for b in tries {
                    let mut changed = bytes.to_vec();
                    changed[at] = b;
                    let Ok(s) = String::from_utf8(changed) else {
                        continue;
                    };
                    let mut r = row.clone();
                    put(&mut r, s);
                    if hit(&r)? {
                        return Some(r);
                    }
                }
            }
        }
    }
    None
}

/// Route 3. The row as it reads now, with the hash its content gives, when that content is still a change this version
/// understands. Not the proven original: the caller must have a person accept it, and should record that it was. `None`
/// when the content does not read as a change at all.
pub fn accept_as_read(row: &OpRow) -> Option<OpRow> {
    let mut r = row.clone();
    r.op_hash = r.compute_hash().ok()?;
    matches!(
        crate::decode_row(&r, &crate::Upcasters::builtin()),
        crate::Decoded::Known(_)
    )
    .then_some(r)
}
