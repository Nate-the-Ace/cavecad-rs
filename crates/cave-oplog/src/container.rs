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
//! After the database comes a **self-repair trailer** (`cave-shield`): check values and recovery blocks for everything
//! before it, so a file a failing disk has damaged finds the damaged parts and rebuilds them from itself. It is found
//! from the end of the file and the container's own bytes are unchanged, so a reader that knows nothing of it reads the
//! file as before (a deflate stream ends where it says it ends). Only a compressed container gets one. [`unpack`]
//! mends as it reads; [`heal`] gives the mended file to write back.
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

/// True for the bytes of a cave file in either form: the container, or a bare SQLite database. A container whose
/// first bytes are damaged still counts when its self-repair trailer can give them back.
pub fn is_cave_file(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
        || bytes.starts_with(SQLITE_MAGIC)
        || matches!(cave_shield::mend(bytes), cave_shield::Mend::Mended { data, .. } if data.starts_with(MAGIC))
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
    if codec == Codec::Deflate {
        // (a stored body runs to the end of the file for a reader that knows no trailer, so it gets none)
        let trailer = cave_shield::guard(&out);
        out.extend_from_slice(&trailer);
    }
    out
}

/// What the self-repair trailer of a cave file says about it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Health {
    /// The file has no trailer (a bare database, or a file written before there was one).
    Unguarded,
    /// Every part of it is as it was written.
    Sound,
    /// The file reads whole, but damaged parts had to be rebuilt (so many blocks), or the trailer itself is damaged:
    /// write the file again ([`heal`]).
    Mended(usize),
    /// More is damaged than the trailer can rebuild (so many blocks): the file is read as it is.
    Beyond(usize),
}

/// Checks a cave file against its self-repair trailer.
pub fn health(bytes: &[u8]) -> Health {
    use cave_shield::Mend;
    match cave_shield::mend(bytes) {
        Mend::None => Health::Unguarded,
        Mend::Sound { worn: false, .. } => Health::Sound,
        Mend::Sound { worn: true, .. } => Health::Mended(0),
        Mend::Mended { blocks, .. } => Health::Mended(blocks),
        Mend::Beyond { bad, .. } => Health::Beyond(bad),
    }
}

/// The file whole again, to be written back in its place: `Some` when its trailer rebuilt damaged parts, or was itself
/// damaged and is made anew. `None` when there is nothing to do, or nothing that can be done.
pub fn heal(bytes: &[u8]) -> Option<Vec<u8>> {
    use cave_shield::Mend;
    let mut data = match cave_shield::mend(bytes) {
        Mend::Mended { data, .. } => data,
        Mend::Sound {
            data_len,
            worn: true,
        } => bytes[..data_len].to_vec(),
        _ => return None,
    };
    let trailer = cave_shield::guard(&data);
    data.extend_from_slice(&trailer);
    Some(data)
}

/// The SQLite database inside `bytes`: unpacked from a container, or `bytes` themselves when it is bare.
/// A newer container version, an unknown codec, a damaged stream or a wrong length is refused with a reason.
pub fn unpack(bytes: &[u8]) -> Result<Cow<'_, [u8]>, OplogError> {
    // the trailer first: what it can rebuild is rebuilt, and what follows reads the container alone
    match cave_shield::mend(bytes) {
        cave_shield::Mend::None => unpack_container(bytes),
        cave_shield::Mend::Mended { data, .. } => {
            unpack_container(&data).map(|db| Cow::Owned(db.into_owned()))
        }
        cave_shield::Mend::Sound { data_len, .. } | cave_shield::Mend::Beyond { data_len, .. } => {
            unpack_container(&bytes[..data_len])
        }
    }
}

fn unpack_container(bytes: &[u8]) -> Result<Cow<'_, [u8]>, OplogError> {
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

    /// A database that does not compress: its container is many blocks long.
    fn noisy_db() -> Vec<u8> {
        let mut v = SQLITE_MAGIC.to_vec();
        let mut x = 12345u64;
        for _ in 0..60_000 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            v.push((x >> 33) as u8);
        }
        v
    }

    #[test]
    fn a_damaged_file_mends_itself_and_older_readers_still_read_a_guarded_one() {
        let db = noisy_db();
        let good = pack(&db, Codec::Deflate);
        assert_eq!(health(&good), Health::Sound);
        assert_eq!(heal(&good), None);
        // a reader from before the trailer inflates the body and stops where the stream ends
        let body = &good[HEADER..];
        assert_eq!(
            decompress_to_vec_with_limit(body, db.len()).unwrap(),
            db,
            "the trailer after the stream does not disturb it"
        );
        // a lost sector in the compressed stream: without the trailer the file would be gone
        let mut hurt = good.clone();
        let len = cave_shield::data_len(&good).unwrap();
        let at = len / 2;
        hurt[at..(at + 512).min(len)].fill(0);
        assert!(matches!(health(&hurt), Health::Mended(n) if n >= 1));
        assert_eq!(unpack(&hurt).unwrap().as_ref(), db.as_slice());
        assert_eq!(
            heal(&hurt).as_deref(),
            Some(good.as_slice()),
            "healed, it is the file as first written"
        );
        // the magic itself gone
        let mut hurt = good.clone();
        hurt[..8].fill(0);
        assert!(is_cave_file(&hurt));
        assert_eq!(unpack(&hurt).unwrap().as_ref(), db.as_slice());
        // damage to the trailer alone: the cave reads, and healing writes a fresh trailer
        let mut worn = good.clone();
        worn[len + 3] ^= 0xff;
        assert_eq!(health(&worn), Health::Mended(0));
        assert_eq!(unpack(&worn).unwrap().as_ref(), db.as_slice());
        assert_eq!(heal(&worn).as_deref(), Some(good.as_slice()));
        // more than it can rebuild: said so, and refused as a damaged file was before
        let mut gone = good.clone();
        gone[HEADER..len].fill(0x55);
        assert!(matches!(health(&gone), Health::Beyond(_)));
        assert!(unpack(&gone).is_err() && heal(&gone).is_none());
        // a stored container and a bare database have no trailer
        assert_eq!(health(&pack(&db, Codec::Stored)), Health::Unguarded);
        assert_eq!(health(&db), Health::Unguarded);
        assert_eq!(
            unpack(&pack(&db, Codec::Stored)).unwrap().as_ref(),
            db.as_slice()
        );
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
        let stream = cave_shield::data_len(&good).unwrap();
        let mut cut = good.clone();
        cut.truncate(stream - 20);
        assert!(unpack(&cut).is_err(), "stream cut");
        let mut tail = good.clone();
        tail.truncate(good.len() - 20);
        assert_eq!(
            unpack(&tail).unwrap().as_ref(),
            db.as_slice(),
            "only the trailer cut: the cave is all there"
        );
        // a header that lies, in a file written that way (its trailer, if it had one, would agree with it: a damaged
        // header in a guarded file is simply mended)
        let written = good[..stream].to_vec();
        let mut wrong_len = written.clone();
        wrong_len[12] ^= 1;
        assert!(unpack(&wrong_len).is_err(), "length lies");
        let mut huge = written.clone();
        huge[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(
            unpack(&huge).is_err(),
            "too large is refused before any allocation"
        );
        let mut codec = written.clone();
        codec[9] = 9;
        assert!(unpack(&codec).unwrap_err().to_string().contains("codec 9"));
        let mut newer = written;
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
