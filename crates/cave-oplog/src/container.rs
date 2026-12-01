//! The `.cavecad` container: the SQLite database, compressed at rest.
//!
//! ```text
//! offset  size  what
//!      0     8  magic  "CAVECAD\0"
//!      8     1  container version (1)
//!      9     1  codec: 0 = stored (the SQLite bytes follow as they are), 1 = deflate (raw, RFC 1951)
//!     10     2  reserved, zero
//!     12     4  length of the SQLite database once unpacked (little endian)
//!     16        the database (stored or deflated)
//! ```
//!
//! A bare SQLite database (no container) is still a valid cave file, which is what a native build keeps while
//! it edits. Compression is in the core (pure Rust, no file or entropy access), so the browser and the desktop
//! app write the very same bytes.

use crate::error::OplogError;
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::decompress_to_vec_with_limit;
use std::borrow::Cow;

const MAGIC: &[u8; 8] = b"CAVECAD\0";
const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";
const HEADER: usize = 16;
/// Container layout version this build writes and reads.
pub const CONTAINER_VERSION: u8 = 1;
/// The largest database a container may unpack to (a guard against a damaged or hostile length).
pub const MAX_UNPACKED: usize = 1 << 31;
const LEVEL: u8 = 6;

/// How the database inside a container is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Codec {
    /// As it is.
    Stored,
    /// Deflate.
    Deflate,
}

/// True for the bytes of a cave file in either form: the container, or a bare SQLite database.
pub fn is_cave_file(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC) || bytes.starts_with(SQLITE_MAGIC)
}

/// True for a container (as opposed to a bare SQLite database).
pub fn is_container(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

/// Puts a SQLite database into a container with `codec`.
pub fn pack(sqlite: &[u8], codec: Codec) -> Vec<u8> {
    let (id, body) = match codec {
        Codec::Stored => (0u8, Cow::Borrowed(sqlite)),
        Codec::Deflate => (1u8, Cow::Owned(compress_to_vec(sqlite, LEVEL))),
    };
    let mut out = Vec::with_capacity(HEADER + body.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&[CONTAINER_VERSION, id, 0, 0]);
    out.extend_from_slice(&(sqlite.len() as u32).to_le_bytes());
    out.extend_from_slice(&body);
    out
}

/// The SQLite database inside `bytes`: unpacked from a container, or `bytes` themselves when it is bare.
/// A newer container version, an unknown codec, a damaged stream or a wrong length is refused with a reason.
pub fn unpack(bytes: &[u8]) -> Result<Cow<'_, [u8]>, OplogError> {
    if !is_container(bytes) {
        return if bytes.starts_with(SQLITE_MAGIC) {
            Ok(Cow::Borrowed(bytes))
        } else {
            Err(OplogError::Decode("not a CaveCAD file".into()))
        };
    }
    if bytes.len() < HEADER {
        return Err(OplogError::Decode("the file is cut short".into()));
    }
    let version = bytes[8];
    if version > CONTAINER_VERSION {
        return Err(OplogError::NewerFormat {
            found: u32::from(version),
            supported: u32::from(CONTAINER_VERSION),
        });
    }
    let want = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
    if want > MAX_UNPACKED {
        return Err(OplogError::Decode("the file claims to be too large".into()));
    }
    let body = &bytes[HEADER..];
    let out = match bytes[9] {
        0 => Cow::Borrowed(body),
        1 => Cow::Owned(
            decompress_to_vec_with_limit(body, want)
                .map_err(|e| OplogError::Decode(format!("the file is damaged ({:?})", e.status)))?,
        ),
        other => {
            return Err(OplogError::Decode(format!(
                "the file uses a way of packing (codec {other}) this version does not know"
            )));
        }
    };
    if out.len() != want || !out.starts_with(SQLITE_MAGIC) {
        return Err(OplogError::Decode(
            "the file is damaged (wrong size or content)".into(),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_db() -> Vec<u8> {
        let mut v = SQLITE_MAGIC.to_vec();
        for i in 0..50_000u32 {
            v.push((i % 7) as u8); // repetitive, like database pages
        }
        v
    }

    #[test]
    fn both_codecs_round_trip_and_deflate_is_smaller() {
        let db = fake_db();
        for codec in [Codec::Stored, Codec::Deflate] {
            let packed = pack(&db, codec);
            assert!(is_container(&packed) && is_cave_file(&packed));
            assert_eq!(unpack(&packed).unwrap().as_ref(), db.as_slice());
        }
        assert!(pack(&db, Codec::Deflate).len() < db.len() / 4);
    }

    #[test]
    fn a_bare_database_is_still_a_cave_file() {
        let db = fake_db();
        assert!(is_cave_file(&db) && !is_container(&db));
        assert!(matches!(unpack(&db).unwrap(), Cow::Borrowed(_)));
        assert!(unpack(b"hello").is_err() && !is_cave_file(b"hello"));
    }

    #[test]
    fn damaged_and_hostile_files_are_refused_with_a_reason() {
        let db = fake_db();
        let good = pack(&db, Codec::Deflate);
        assert!(unpack(&good[..10]).is_err(), "cut short");
        let mut cut = good.clone();
        cut.truncate(good.len() - 20);
        assert!(unpack(&cut).is_err(), "stream cut");
        let mut wrong_len = good.clone();
        wrong_len[12] ^= 1;
        assert!(unpack(&wrong_len).is_err(), "length lies");
        let mut huge = good.clone();
        huge[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            unpack(&huge).is_err(),
            "too large is refused before any allocation"
        );
        let mut codec = good.clone();
        codec[9] = 9;
        assert!(unpack(&codec).unwrap_err().to_string().contains("codec 9"));
        let mut newer = good;
        newer[8] = 2;
        assert!(matches!(
            unpack(&newer),
            Err(OplogError::NewerFormat {
                found: 2,
                supported: 1
            })
        ));
    }
}
