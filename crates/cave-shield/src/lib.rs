//! Self-repair for a file at rest: a trailer of check values and recovery blocks, so a file that a failing disk has
//! damaged can find the damaged parts and rebuild them from itself, with no other copy.
//!
//! The file's bytes (the *data*) are cut into blocks. Each block has a CRC, which says whether it is still as written,
//! and the blocks are spread over groups, each with a few *recovery blocks* (Reed-Solomon parity over GF(256)). A group
//! can rebuild as many damaged blocks as it has sound recovery blocks. Neighbouring blocks are in different groups, so
//! a burst of damage (a lost disk sector, a run of garbage) is shared out among them.
//!
//! ```text
//! the data                      L bytes: N blocks of B bytes (the last one may be short; it counts as zero-filled)
//! CRC table                     (N + G*M) x 4 bytes, little endian: the data blocks, then the recovery blocks
//! footer                        36 bytes
//! recovery blocks               G groups x M blocks of B bytes: block j of every group, then block j+1 of every group
//! CRC table, again              the same bytes
//! footer, again                 the same bytes
//! footer, a third time          the same bytes
//!
//! footer:  0  8  magic "CAVEGRD\0"
//!          8  1  layout version (2)
//!          9  1  M, recovery blocks per group
//!         10  2  reserved, zero
//!         12  4  B, the block size
//!         16  8  L, the length of the data
//!         24  4  G, the number of groups
//!         28  4  CRC of one CRC table
//!         32  4  CRC of the footer's first 32 bytes
//! ```
//!
//! Everything the trailer needs twice is kept far apart: the two CRC tables (they are what finds the damage) have all
//! the recovery blocks between them, a footer sits with each, and a group's recovery blocks are spread through the
//! recovery section as its data blocks are through the data. One burst of damage cannot take both copies of anything,
//! nor more than one recovery block of a group per run of G blocks.
//!
//! Layout version 1 (written for a few hours on 2026-12-07) is still read: both CRC tables and both footers at the end,
//! after the recovery blocks, which lay group by group.
//!
//! Block `i` of the data is in group `i % G`. Everything is found from the end of the file, so the data itself is
//! exactly what it was without the trailer: a reader that knows nothing of this reads the data as before.
//!
//! A file cut short (a write or a copy that stopped early) keeps what is left of its trailer, as long as all of the
//! data, the first CRC table and the footer after it are there: the missing end counts as damaged.
//!
//! What it cannot do: bytes inserted or removed (not overwritten) shift every block, and a file cut inside its data
//! has lost that data. Those are for the other copies of a cave (see `cave-oplog`'s recovery).
//!
//! Pure: no file, clock or entropy access.

const MAGIC: &[u8; 8] = b"CAVEGRD\0";
const FOOTER: usize = 36;
/// Layout version this build writes and reads.
pub const SHIELD_VERSION: u8 = 2;
/// Recovery blocks per group: a group rebuilds up to this many damaged blocks.
const PARITY: usize = 8;
/// The most data blocks in one group.
const GROUP: usize = 64;

/// What [`mend`] found.
#[derive(Debug, PartialEq, Eq)]
pub enum Mend {
    /// The bytes have no trailer (or it cannot be read): they are whatever they are.
    None,
    /// Every block of the data is as it was written. `worn` when the trailer itself has damage (write the file again).
    Sound {
        /// The length of the data: `bytes[..data_len]`.
        data_len: usize,
        /// The recovery blocks or a CRC table have damage of their own.
        worn: bool,
    },
    /// Damaged blocks were found and rebuilt: `data` is the data as it was written.
    Mended {
        /// The data, whole again.
        data: Vec<u8>,
        /// How many blocks of it were rebuilt.
        blocks: usize,
    },
    /// More is damaged than the recovery blocks can rebuild. The data is still at `bytes[..data_len]`, as it is.
    Beyond {
        /// The length of the data.
        data_len: usize,
        /// How many of its blocks are damaged.
        bad: usize,
    },
}

// ---- CRC-32 (IEEE 802.3, the one zip and PNG use)

const CRC_TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

/// The CRC-32 of `bytes`.
pub fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in bytes {
        c = CRC_TABLE[((c ^ u32::from(*b)) & 0xff) as usize] ^ (c >> 8);
    }
    !c
}

// ---- GF(256), polynomial x^8 + x^4 + x^3 + x^2 + 1

const fn gf_tables() -> ([u8; 512], [u8; 256]) {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    let mut i = 0;
    while i < 255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11d;
        }
        i += 1;
    }
    while i < 512 {
        exp[i] = exp[i - 255];
        i += 1;
    }
    (exp, log)
}
const GF: ([u8; 512], [u8; 256]) = gf_tables();

fn mul(a: u8, b: u8) -> u8 {
    if a == 0 || b == 0 {
        0
    } else {
        GF.0[GF.1[a as usize] as usize + GF.1[b as usize] as usize]
    }
}

fn inv(a: u8) -> u8 {
    debug_assert!(a != 0);
    GF.0[255 - GF.1[a as usize] as usize]
}

/// The weight of data block `i` (its place in its group) in recovery block `j`: a Cauchy matrix, of which every
/// square part can be inverted, so any `e` sound recovery blocks rebuild any `e` damaged data blocks.
fn weight(j: usize, i: usize) -> u8 {
    inv((j as u8) ^ ((PARITY + i) as u8))
}

/// `into ^= c * from`, byte by byte (`from` may be shorter: the rest of it counts as zero).
fn add_scaled(into: &mut [u8], from: &[u8], c: u8) {
    if c == 0 {
        return;
    }
    let mut row = [0u8; 256];
    for (x, r) in row.iter_mut().enumerate() {
        *r = mul(c, x as u8);
    }
    for (o, f) in into.iter_mut().zip(from) {
        *o ^= row[*f as usize];
    }
}

// ---- the layout

#[derive(Clone, Copy, Debug)]
struct Shape {
    block: usize,
    len: usize,
    groups: usize,
    /// The layout version of the trailer (where its parts are).
    version: u8,
}

impl Shape {
    fn of(len: usize) -> Shape {
        let block = if len <= 4 << 20 { 512 } else { 4096 };
        let n = len.div_ceil(block).max(1);
        Shape {
            block,
            len,
            groups: n.div_ceil(GROUP),
            version: SHIELD_VERSION,
        }
    }
    fn blocks(&self) -> usize {
        self.len.div_ceil(self.block).max(1)
    }
    fn parity_blocks(&self) -> usize {
        self.groups * PARITY
    }
    fn table_len(&self) -> usize {
        (self.blocks() + self.parity_blocks()) * 4
    }
    fn trailer_len(&self) -> usize {
        let footers = if self.version == 1 { 2 } else { 3 };
        self.parity_blocks() * self.block + 2 * self.table_len() + footers * FOOTER
    }
    /// Where the recovery blocks begin in the file.
    fn parity_start(&self) -> usize {
        match self.version {
            1 => self.len,
            _ => self.len + self.table_len() + FOOTER,
        }
    }
    /// Where recovery block `j` of group `g` is in the file.
    fn parity_at(&self, g: usize, j: usize) -> usize {
        let index = match self.version {
            1 => g * PARITY + j,
            _ => j * self.groups + g,
        };
        self.parity_start() + index * self.block
    }
    /// Where the two CRC tables are in the file.
    fn tables_at(&self) -> (usize, usize) {
        let after = self.parity_start() + self.parity_blocks() * self.block;
        match self.version {
            1 => (after, after + self.table_len()),
            _ => (self.len, after),
        }
    }
    /// Where the footers are in a file `total` bytes long: the last one first.
    fn footers_at(&self, total: usize) -> Vec<usize> {
        match self.version {
            1 => vec![total - FOOTER, total - 2 * FOOTER],
            _ => vec![
                total - FOOTER,
                total - 2 * FOOTER,
                self.len + self.table_len(),
            ],
        }
    }
    /// Data block `i` of `data` (the last may be short).
    fn data<'a>(&self, data: &'a [u8], i: usize) -> &'a [u8] {
        let at = (i * self.block).min(data.len());
        &data[at..(at + self.block).min(data.len())]
    }
    /// The data blocks of group `g`, as their numbers in the file.
    fn members(&self, g: usize) -> impl Iterator<Item = usize> + '_ {
        (g..self.blocks()).step_by(self.groups)
    }
    fn footer(&self, table_crc: u32) -> [u8; FOOTER] {
        let mut f = [0u8; FOOTER];
        f[..8].copy_from_slice(MAGIC);
        f[8] = self.version;
        f[9] = PARITY as u8;
        f[12..16].copy_from_slice(&(self.block as u32).to_le_bytes());
        f[16..24].copy_from_slice(&(self.len as u64).to_le_bytes());
        f[24..28].copy_from_slice(&(self.groups as u32).to_le_bytes());
        f[28..32].copy_from_slice(&table_crc.to_le_bytes());
        let c = crc32(&f[..32]);
        f[32..].copy_from_slice(&c.to_le_bytes());
        f
    }
}

/// The recovery blocks of `data`, group by group.
fn parity_of(shape: &Shape, data: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; shape.parity_blocks() * shape.block];
    for g in 0..shape.groups {
        for (place, i) in shape.members(g).enumerate() {
            let block = shape.data(data, i);
            for j in 0..PARITY {
                let at = (g * PARITY + j) * shape.block;
                add_scaled(&mut out[at..at + shape.block], block, weight(j, place));
            }
        }
    }
    out
}

/// The trailer for `data`: append it to the data and the file can mend itself ([`mend`]).
pub fn guard(data: &[u8]) -> Vec<u8> {
    let shape = Shape::of(data.len());
    let parity = parity_of(&shape, data);
    let mut table = Vec::with_capacity(shape.table_len());
    for i in 0..shape.blocks() {
        table.extend_from_slice(&crc32(shape.data(data, i)).to_le_bytes());
    }
    for p in parity.chunks(shape.block) {
        table.extend_from_slice(&crc32(p).to_le_bytes());
    }
    let footer = shape.footer(crc32(&table));
    let mut out = Vec::with_capacity(shape.trailer_len());
    out.extend_from_slice(&table);
    out.extend_from_slice(&footer);
    // block j of every group, then block j + 1 of every group: a group's recovery blocks lie far apart
    for j in 0..PARITY {
        for g in 0..shape.groups {
            let at = (g * PARITY + j) * shape.block;
            out.extend_from_slice(&parity[at..at + shape.block]);
        }
    }
    out.extend_from_slice(&table);
    out.extend_from_slice(&footer);
    out.extend_from_slice(&footer);
    debug_assert_eq!(out.len(), shape.trailer_len());
    out
}

/// Reads one footer: the shape it describes and the CRC its table must have.
fn read_footer(f: &[u8]) -> Option<(Shape, u32)> {
    if f.len() != FOOTER
        || &f[..8] != MAGIC
        || !(1..=SHIELD_VERSION).contains(&f[8])
        || f[9] as usize != PARITY
    {
        return None;
    }
    let u32at = |at: usize| u32::from_le_bytes([f[at], f[at + 1], f[at + 2], f[at + 3]]);
    if u32at(32) != crc32(&f[..32]) {
        return None;
    }
    let len = u64::from_le_bytes(f[16..24].try_into().ok()?);
    let shape = Shape {
        block: u32at(12) as usize,
        len: usize::try_from(len).ok()?,
        groups: u32at(24) as usize,
        version: f[8],
    };
    // only a shape this build would have made for that length: nothing else is trusted to index with
    let want = Shape::of(shape.len);
    (shape.block == want.block && shape.groups == want.groups).then_some((shape, u32at(28)))
}

/// The shape of a guarded file and its CRC table (whichever copy is whole), when its trailer can be read.
fn layout(bytes: &[u8]) -> Option<(Shape, Tables<'_>)> {
    if bytes.len() < 2 * FOOTER {
        return None;
    }
    let fits =
        |found: &(Shape, u32)| found.0.len.checked_add(found.0.trailer_len()) == Some(bytes.len());
    let at_end =
        |back: usize| read_footer(&bytes[bytes.len() - back * FOOTER..][..FOOTER]).filter(fits);
    // the footers at the end; when a burst took both, the one kept apart from them (looked for by its magic, and taken
    // only where a trailer of the shape it describes would have put it)
    let (shape, table_crc) = at_end(1).or_else(|| at_end(2)).or_else(|| {
        (0..bytes.len() - FOOTER).find_map(|at| {
            if bytes[at] != MAGIC[0] || &bytes[at..at + 8] != MAGIC {
                return None;
            }
            read_footer(&bytes[at..at + FOOTER])
                .filter(fits)
                .filter(|(s, _)| s.footers_at(bytes.len()).contains(&at))
        })
    })?;
    let t = shape.table_len();
    let (a, b) = shape.tables_at();
    let (one, two) = (&bytes[a..a + t], &bytes[b..b + t]);
    let table = if crc32(one) == table_crc {
        Tables::Whole(one)
    } else if crc32(two) == table_crc {
        Tables::Whole(two)
    } else {
        Tables::Both(one, two)
    };
    Some((shape, table))
}

/// The CRC table a trailer is read with.
#[derive(Clone, Copy)]
enum Tables<'a> {
    /// A copy that is as it was written.
    Whole(&'a [u8]),
    /// Both copies have damage. They are far apart, so the damage is rarely in the same entry of both: a block is
    /// taken as sound when its CRC is what either copy says. A block wrongly called damaged is only rebuilt to what
    /// it already was.
    Both(&'a [u8], &'a [u8]),
}

impl Tables<'_> {
    fn entry(t: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([t[4 * i], t[4 * i + 1], t[4 * i + 2], t[4 * i + 3]])
    }
    /// Whether `crc` is the CRC block `i` was written with.
    fn agrees(&self, i: usize, crc: u32) -> bool {
        match self {
            Tables::Whole(t) => Self::entry(t, i) == crc,
            Tables::Both(a, b) => Self::entry(a, i) == crc || Self::entry(b, i) == crc,
        }
    }
    /// Whether a rebuilt block `i` can be shown to be wrong. With both tables damaged an entry may be gone from
    /// both: such a block cannot be checked here (what reads the data next checks it: the stream, the database, each
    /// change's hash).
    fn refutes(&self, i: usize, crc: u32) -> bool {
        match self {
            Tables::Whole(_) => !self.agrees(i, crc),
            Tables::Both(a, b) => {
                Self::entry(a, i) == Self::entry(b, i) && Self::entry(a, i) != crc
            }
        }
    }
}

/// The length of the data in a guarded file (`bytes[..n]` is the file as it was before the trailer), if it has one.
pub fn data_len(bytes: &[u8]) -> Option<usize> {
    layout(bytes)
        .map(|(s, _)| s.len)
        .or_else(|| cut_short(bytes).map(|(s, _)| s.len))
}

/// A guarded file whose end is missing (a write or a copy that stopped early): the shape its trailer had, read from
/// the footer kept after the first CRC table. Only when all of the data and that footer are still there.
fn cut_short(bytes: &[u8]) -> Option<(Shape, u32)> {
    if bytes.len() < FOOTER {
        return None;
    }
    (0..=bytes.len() - FOOTER).rev().find_map(|at| {
        if bytes[at] != MAGIC[0] || &bytes[at..at + 8] != MAGIC {
            return None;
        }
        let (shape, table_crc) = read_footer(&bytes[at..at + FOOTER])?;
        let whole = shape.len.checked_add(shape.trailer_len())?;
        (shape.version >= 2 && at == shape.len + shape.table_len() && bytes.len() < whole)
            .then_some((shape, table_crc))
    })
}

/// Solves `a * x = b` over GF(256) for the rows of `b` (each a block), in place. `a` is square and invertible.
fn solve(mut a: Vec<Vec<u8>>, b: &mut [Vec<u8>]) -> bool {
    let n = a.len();
    for col in 0..n {
        let Some(p) = (col..n).find(|r| a[*r][col] != 0) else {
            return false;
        };
        a.swap(col, p);
        b.swap(col, p);
        let k = inv(a[col][col]);
        for v in a[col].iter_mut() {
            *v = mul(*v, k);
        }
        let mut scaled = vec![0u8; b[col].len()];
        add_scaled(&mut scaled, &b[col], k);
        b[col] = scaled;
        for r in 0..n {
            if r != col && a[r][col] != 0 {
                let f = a[r][col];
                let pivot = a[col].clone();
                for (v, p) in a[r].iter_mut().zip(&pivot) {
                    *v ^= mul(f, *p);
                }
                let from = b[col].clone();
                add_scaled(&mut b[r], &from, f);
            }
        }
    }
    true
}

/// Checks a guarded file and rebuilds what is damaged in its data. See [`Mend`].
pub fn mend(bytes: &[u8]) -> Mend {
    let Some((shape, table)) = layout(bytes) else {
        // The end of the file may be missing. What is gone is trailer (recovery blocks, the second CRC table, the last
        // footers): the file is filled out to its length, the missing part counts as damaged, and it is read as any
        // other. Its trailer is worn at the least, so the caller writes it again.
        let Some((shape, table_crc)) = cut_short(bytes) else {
            return Mend::None;
        };
        let mut whole = bytes.to_vec();
        whole.resize(shape.len + shape.trailer_len(), 0);
        let footer = shape.footer(table_crc);
        let end = whole.len();
        whole[end - FOOTER..].copy_from_slice(&footer);
        return match mend(&whole) {
            Mend::Sound { data_len, .. } => Mend::Sound {
                data_len,
                worn: true,
            },
            other => other,
        };
    };
    let data_len = shape.len;
    let data = &bytes[..data_len];
    let n = shape.blocks();
    // (recovery blocks are numbered group by group here, wherever the layout keeps them)
    let parity = |p: usize| {
        let at = shape.parity_at(p / PARITY, p % PARITY);
        &bytes[at..at + shape.block]
    };
    let bad: Vec<usize> = (0..n)
        .filter(|i| !table.agrees(*i, crc32(shape.data(data, *i))))
        .collect();
    let parity_ok: Vec<bool> = (0..shape.parity_blocks())
        .map(|p| table.agrees(n + p, crc32(parity(p))))
        .collect();
    let (a, b) = shape.tables_at();
    let (one, two) = (
        &bytes[a..][..shape.table_len()],
        &bytes[b..][..shape.table_len()],
    );
    let footers = shape.footers_at(bytes.len());
    let footer = |at: usize| &bytes[at..at + FOOTER];
    let worn = parity_ok.iter().any(|ok| !ok)
        || one != two
        || footers
            .iter()
            .any(|at| footer(*at) != footer(footers[0]) || read_footer(footer(*at)).is_none());
    if bad.is_empty() {
        return Mend::Sound { data_len, worn };
    }
    let mut out = data.to_vec();
    for g in 0..shape.groups {
        let members: Vec<usize> = shape.members(g).collect();
        let lost: Vec<usize> = (0..members.len())
            .filter(|place| bad.contains(&members[*place]))
            .collect();
        if lost.is_empty() {
            continue;
        }
        let rows: Vec<usize> = (0..PARITY)
            .filter(|j| parity_ok[g * PARITY + j])
            .take(lost.len())
            .collect();
        if rows.len() < lost.len() {
            return Mend::Beyond {
                data_len,
                bad: bad.len(),
            };
        }
        // each chosen recovery block, less what the sound data blocks put into it, is a sum of the lost ones
        let mut b: Vec<Vec<u8>> = rows
            .iter()
            .map(|j| parity(g * PARITY + j).to_vec())
            .collect();
        for (place, i) in members.iter().enumerate() {
            if !lost.contains(&place) {
                for (r, j) in rows.iter().enumerate() {
                    add_scaled(&mut b[r], shape.data(data, *i), weight(*j, place));
                }
            }
        }
        let a: Vec<Vec<u8>> = rows
            .iter()
            .map(|j| lost.iter().map(|place| weight(*j, *place)).collect())
            .collect();
        if !solve(a, &mut b) {
            return Mend::Beyond {
                data_len,
                bad: bad.len(),
            };
        }
        for (r, place) in lost.iter().enumerate() {
            let i = members[*place];
            let at = i * shape.block;
            let end = (at + shape.block).min(data_len);
            // the rebuilt block must be the one that was written: its CRC says so
            if table.refutes(i, crc32(&b[r][..end - at]))
                || b[r][end - at..].iter().any(|x| *x != 0)
            {
                return Mend::Beyond {
                    data_len,
                    bad: bad.len(),
                };
            }
            out[at..end].copy_from_slice(&b[r][..end - at]);
        }
    }
    Mend::Mended {
        data: out,
        blocks: bad.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 33
        }
        fn below(&mut self, n: usize) -> usize {
            (self.next() as usize) % n.max(1)
        }
    }

    fn file(len: usize, seed: u64) -> (Vec<u8>, Vec<u8>) {
        let mut r = Rng(seed);
        let data: Vec<u8> = (0..len).map(|_| r.next() as u8).collect();
        let mut all = data.clone();
        all.extend_from_slice(&guard(&data));
        (data, all)
    }

    #[test]
    fn the_field_and_the_crc_are_the_standard_ones() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        for a in 1..=255u8 {
            assert_eq!(mul(a, inv(a)), 1);
            assert_eq!(mul(a, 1), a);
        }
        assert_eq!(mul(0x53, 0xca), mul(0xca, 0x53));
        assert_eq!(mul(2, 0x80), 0x1d);
    }

    #[test]
    fn a_whole_file_is_sound_and_its_data_is_untouched() {
        for len in [0, 1, 511, 512, 513, 40_000, 77_123, 300_000] {
            let (data, all) = file(len, 3);
            assert_eq!(
                &all[..len],
                data.as_slice(),
                "the data comes first, as it was"
            );
            assert_eq!(data_len(&all), Some(len));
            assert_eq!(
                mend(&all),
                Mend::Sound {
                    data_len: len,
                    worn: false
                },
                "{len}"
            );
        }
        assert_eq!(mend(b"no trailer here, only a short file"), Mend::None);
        assert_eq!(data_len(&[0u8; 500]), None);
    }

    #[test]
    fn a_lost_sector_a_burst_and_scattered_flips_are_rebuilt() {
        let (data, all) = file(200_000, 5);
        let n = data.len().div_ceil(512);
        let groups = n.div_ceil(GROUP);
        // a 4096-byte sector read back as zeros
        let mut hurt = all.clone();
        hurt[60_000..64_096].fill(0);
        assert!(
            matches!(mend(&hurt), Mend::Mended { data: d, blocks } if d == data && (8..=9).contains(&blocks))
        );
        // a run of garbage as long as the groups can share out: 8 blocks each
        let mut hurt = all.clone();
        let run = groups * PARITY * 512;
        for (k, b) in hurt[10_240..10_240 + run].iter_mut().enumerate() {
            *b ^= 0x5a ^ k as u8;
        }
        assert!(
            matches!(mend(&hurt), Mend::Mended { data: d, blocks } if d == data && blocks == groups * PARITY)
        );
        // one flipped bit in each of eight far-apart blocks, the first and the (short) last among them
        let mut hurt = all.clone();
        for at in [
            0,
            600,
            5000,
            33_333,
            71_000,
            120_001,
            180_000,
            data.len() - 1,
        ] {
            hurt[at] ^= 0x10;
        }
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, blocks: 8 } if d == data));
        // the file's very first bytes (its magic) gone
        let mut hurt = all.clone();
        hurt[..16].fill(0xff);
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, blocks: 1 } if d == data));
    }

    #[test]
    fn more_damage_than_the_recovery_blocks_hold_is_said_not_guessed() {
        let (data, all) = file(200_000, 6);
        let groups = data.len().div_ceil(512).div_ceil(GROUP);
        let mut hurt = all.clone();
        let run = (groups * PARITY + 2) * 512;
        hurt[20_480..20_480 + run].fill(0xab);
        match mend(&hurt) {
            Mend::Beyond { data_len, bad } => {
                assert_eq!(data_len, data.len());
                assert_eq!(bad, groups * PARITY + 2);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn damage_to_the_trailer_itself_is_survived() {
        let (data, all) = file(50_000, 7);
        let len = data.len();
        let shape = Shape::of(len);
        let (table_one, table_two) = shape.tables_at();
        let footers = shape.footers_at(all.len());
        let sound_but_worn = Mend::Sound {
            data_len: len,
            worn: true,
        };
        // a recovery block, either CRC table, any footer: each alone leaves the data sound and says the trailer is worn
        let mut spots = vec![shape.parity_at(0, 0) + 100, table_one + 5, table_two + 5];
        spots.extend(footers.iter().map(|at| at + 3));
        for at in spots {
            let mut hurt = all.clone();
            hurt[at] ^= 0xff;
            assert_eq!(mend(&hurt), sound_but_worn, "at {at}");
        }
        // data damage is still rebuilt with one table, two footers and some recovery blocks gone
        let mut hurt = all.clone();
        hurt[1000] ^= 1;
        hurt[shape.parity_at(1, 2) + 100] ^= 1;
        hurt[table_one + 5] ^= 1;
        hurt[footers[0] + 3] ^= 1;
        hurt[footers[1] + 3] ^= 1;
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, blocks: 1 } if d == data));
        // damage in both tables, in different entries: each block is still vouched for by one of them
        let mut hurt = all.clone();
        hurt[table_one + 5] ^= 1;
        hurt[table_two + 9] ^= 1;
        assert_eq!(mend(&hurt), sound_but_worn);
        hurt[20_000] ^= 0x40;
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, .. } if d == data));
        // the same entry lost from both: that block is rebuilt (to what it was), since nothing vouches for it
        let mut hurt = all.clone();
        hurt[table_one + 4 * 7] ^= 1;
        hurt[table_two + 4 * 7] ^= 2;
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, blocks: 1 } if d == data));
        // every footer gone: no trailer to read
        let mut hurt = all.clone();
        for at in &footers {
            hurt[at + 3] ^= 1;
        }
        assert_eq!(mend(&hurt), Mend::None);
    }

    #[test]
    fn a_file_cut_short_still_has_its_data_and_what_is_left_of_its_trailer() {
        let (data, all) = file(200_000, 13);
        let len = data.len();
        let shape = Shape::of(len);
        let (_, table_two) = shape.tables_at();
        let worn = Mend::Sound {
            data_len: len,
            worn: true,
        };
        // the last byte, the last footers, the second table, half the recovery blocks, all of them
        let half = shape.parity_start() + shape.parity_blocks() * shape.block / 2;
        for keep in [
            all.len() - 1,
            all.len() - 2 * FOOTER,
            table_two + 7,
            half,
            shape.parity_start(),
        ] {
            let cut = &all[..keep];
            assert_eq!(data_len(cut), Some(len), "cut to {keep}");
            assert_eq!(mend(cut), worn, "cut to {keep}");
        }
        // cut after half the recovery blocks, and the data damaged too: what is left still rebuilds it
        let mut hurt = all[..half].to_vec();
        hurt[50_000..52_048].fill(0);
        hurt[7] ^= 1;
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, .. } if d == data));
        // with no recovery blocks left there is nothing to rebuild with: said, not guessed
        let mut hurt = all[..shape.parity_start()].to_vec();
        hurt[50_000] ^= 1;
        assert!(matches!(mend(&hurt), Mend::Beyond { bad: 1, .. }));
        // cut into the first table or the data: the trailer cannot be read (the data that is there is what it is)
        assert_eq!(mend(&all[..len + 100]), Mend::None);
        assert_eq!(mend(&all[..len - 100]), Mend::None);
    }

    #[test]
    fn one_burst_anywhere_in_the_file_is_survived() {
        // whatever a run of damage lands on (the data, a CRC table, a footer, recovery blocks, the very end of the
        // file), the copy of it kept elsewhere is whole: the data is rebuilt or was never touched
        let (data, all) = file(600_000, 9);
        let shape = Shape::of(data.len());
        let burst = shape.groups * shape.block; // one block of every group
        let mut at = 0;
        while at < all.len() {
            let mut hurt = all.clone();
            let end = (at + burst).min(all.len());
            for (k, b) in hurt[at..end].iter_mut().enumerate() {
                *b ^= 0xa5 ^ (k as u8);
            }
            match mend(&hurt) {
                Mend::Mended { data: d, .. } => assert_eq!(d, data, "burst at {at}"),
                Mend::Sound {
                    data_len,
                    worn: true,
                } => {
                    assert_eq!(&hurt[..data_len], data.as_slice(), "burst at {at}")
                }
                other => panic!("burst at {at}: {other:?}"),
            }
            at += burst / 2 + 37;
        }
    }

    /// The trailer as layout version 1 wrote it: recovery blocks group by group, then both tables, then both footers.
    fn guard_v1(data: &[u8]) -> Vec<u8> {
        let shape = Shape {
            version: 1,
            ..Shape::of(data.len())
        };
        let parity = parity_of(&shape, data);
        let mut table = Vec::new();
        for i in 0..shape.blocks() {
            table.extend_from_slice(&crc32(shape.data(data, i)).to_le_bytes());
        }
        for p in parity.chunks(shape.block) {
            table.extend_from_slice(&crc32(p).to_le_bytes());
        }
        let footer = shape.footer(crc32(&table));
        let mut out = parity;
        out.extend_from_slice(&table);
        out.extend_from_slice(&table);
        out.extend_from_slice(&footer);
        out.extend_from_slice(&footer);
        out
    }

    #[test]
    fn a_file_with_the_first_layout_is_still_read_and_mended() {
        let mut r = Rng(21);
        let data: Vec<u8> = (0..150_000).map(|_| r.next() as u8).collect();
        let mut all = data.clone();
        all.extend_from_slice(&guard_v1(&data));
        assert_eq!(data_len(&all), Some(data.len()));
        assert_eq!(
            mend(&all),
            Mend::Sound {
                data_len: data.len(),
                worn: false
            }
        );
        let mut hurt = all.clone();
        hurt[70_000..74_096].fill(0);
        hurt[3] ^= 1;
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, .. } if d == data));
    }

    #[test]
    fn random_damage_is_mended_exactly_or_said_to_be_beyond_never_wrong() {
        let mut rng = Rng(11);
        let (mut mended, mut beyond, mut sound) = (0, 0, 0);
        for case in 0..400 {
            let len = 1 + rng.below(120_000);
            let (data, all) = file(len, case);
            let mut hurt = all.clone();
            for _ in 0..1 + rng.below(4) {
                let at = rng.below(len);
                match rng.below(3) {
                    0 => hurt[at] ^= 1 << rng.below(8),
                    1 => {
                        let n = (1 + rng.below(6000)).min(len - at);
                        hurt[at..at + n].fill(0);
                    }
                    _ => {
                        let n = (1 + rng.below(900)).min(len - at);
                        for b in &mut hurt[at..at + n] {
                            *b = rng.next() as u8;
                        }
                    }
                }
            }
            match mend(&hurt) {
                Mend::Mended { data: d, .. } => {
                    assert_eq!(d, data, "case {case}: what is rebuilt is what was written");
                    mended += 1;
                }
                Mend::Beyond { data_len, .. } => {
                    assert_eq!(data_len, len);
                    beyond += 1;
                }
                Mend::Sound { .. } => {
                    assert_eq!(
                        &hurt[..len],
                        data.as_slice(),
                        "case {case}: sound means unchanged"
                    );
                    sound += 1;
                }
                Mend::None => panic!("case {case}: the trailer was not touched"),
            }
        }
        assert!(
            mended > 250 && beyond > 0,
            "{mended} mended, {beyond} beyond, {sound} unchanged"
        );
    }

    #[test]
    fn the_trailer_costs_about_an_eighth() {
        for len in [77_000usize, 1 << 20, 10 << 20] {
            let extra = guard(&vec![7u8; len]).len();
            assert!(extra * 100 / len <= 18, "{len}: {extra} bytes more");
        }
    }
}
