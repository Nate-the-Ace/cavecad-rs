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
//! recovery blocks               G groups x M blocks of B bytes, group by group
//! CRC table                     (N + G*M) x 4 bytes, little endian: the data blocks, then the recovery blocks
//! CRC table, again              the same bytes (the table is what finds the damage: it must survive some itself)
//! footer                        36 bytes
//! footer, again                 the same bytes
//!
//! footer:  0  8  magic "CAVEGRD\0"
//!          8  1  layout version (1)
//!          9  1  M, recovery blocks per group
//!         10  2  reserved, zero
//!         12  4  B, the block size
//!         16  8  L, the length of the data
//!         24  4  G, the number of groups
//!         28  4  CRC of one CRC table
//!         32  4  CRC of the footer's first 32 bytes
//! ```
//!
//! Block `i` of the data is in group `i % G`. Everything is found from the end of the file, so the data itself is
//! exactly what it was without the trailer: a reader that knows nothing of this reads the data as before.
//!
//! What it cannot do: a file cut short has lost its footer and is read as a file without a trailer; bytes inserted or
//! removed (not overwritten) shift every block. Those are for the other copies of a cave (see `cave-oplog`'s recovery).
//!
//! Pure: no file, clock or entropy access.

const MAGIC: &[u8; 8] = b"CAVEGRD\0";
const FOOTER: usize = 36;
/// Layout version this build writes and reads.
pub const SHIELD_VERSION: u8 = 1;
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
}

impl Shape {
    fn of(len: usize) -> Shape {
        let block = if len <= 4 << 20 { 512 } else { 4096 };
        let n = len.div_ceil(block).max(1);
        Shape {
            block,
            len,
            groups: n.div_ceil(GROUP),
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
        self.parity_blocks() * self.block + 2 * self.table_len() + 2 * FOOTER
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
        f[8] = SHIELD_VERSION;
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
    let mut out = parity;
    out.reserve(2 * table.len() + 2 * FOOTER);
    out.extend_from_slice(&table);
    out.extend_from_slice(&table);
    out.extend_from_slice(&footer);
    out.extend_from_slice(&footer);
    out
}

/// Reads one footer: the shape it describes and the CRC its table must have.
fn read_footer(f: &[u8]) -> Option<(Shape, u32)> {
    if f.len() != FOOTER || &f[..8] != MAGIC || f[8] != SHIELD_VERSION || f[9] as usize != PARITY {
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
    };
    // only a shape this build would have made for that length: nothing else is trusted to index with
    let want = Shape::of(shape.len);
    (shape.block == want.block && shape.groups == want.groups).then_some((shape, u32at(28)))
}

/// The shape of a guarded file and its CRC table (whichever copy is whole), when its trailer can be read.
fn layout(bytes: &[u8]) -> Option<(Shape, Option<&[u8]>)> {
    if bytes.len() < 2 * FOOTER {
        return None;
    }
    let last = &bytes[bytes.len() - FOOTER..];
    let first = &bytes[bytes.len() - 2 * FOOTER..bytes.len() - FOOTER];
    let (shape, table_crc) = read_footer(last).or_else(|| read_footer(first))?;
    if shape.len.checked_add(shape.trailer_len())? != bytes.len() {
        return None;
    }
    let at = shape.len + shape.parity_blocks() * shape.block;
    let t = shape.table_len();
    let (one, two) = (&bytes[at..at + t], &bytes[at + t..at + 2 * t]);
    let table = if crc32(one) == table_crc {
        Some(one)
    } else if crc32(two) == table_crc {
        Some(two)
    } else {
        None
    };
    Some((shape, table))
}

/// The length of the data in a guarded file (`bytes[..n]` is the file as it was before the trailer), if it has one.
pub fn data_len(bytes: &[u8]) -> Option<usize> {
    layout(bytes).map(|(s, _)| s.len)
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
        return Mend::None;
    };
    let data_len = shape.len;
    let Some(table) = table else {
        // both CRC tables are damaged: nothing says which blocks are, so the data is taken as it is
        return Mend::Sound {
            data_len,
            worn: true,
        };
    };
    let data = &bytes[..data_len];
    let n = shape.blocks();
    let crc_at = |i: usize| {
        u32::from_le_bytes([
            table[4 * i],
            table[4 * i + 1],
            table[4 * i + 2],
            table[4 * i + 3],
        ])
    };
    let parity = |p: usize| {
        let at = data_len + p * shape.block;
        &bytes[at..at + shape.block]
    };
    let bad: Vec<usize> = (0..n)
        .filter(|i| crc32(shape.data(data, *i)) != crc_at(*i))
        .collect();
    let parity_ok: Vec<bool> = (0..shape.parity_blocks())
        .map(|p| crc32(parity(p)) == crc_at(n + p))
        .collect();
    let one = &bytes[data_len + shape.parity_blocks() * shape.block..][..shape.table_len()];
    let two = &bytes[data_len + shape.parity_blocks() * shape.block + shape.table_len()..]
        [..shape.table_len()];
    let footers = &bytes[bytes.len() - 2 * FOOTER..];
    let worn =
        parity_ok.iter().any(|ok| !ok) || one != two || footers[..FOOTER] != footers[FOOTER..];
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
            if crc32(&b[r][..end - at]) != crc_at(i) || b[r][end - at..].iter().any(|x| *x != 0) {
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
        let parity_at = len;
        let table_at = len + shape.parity_blocks() * shape.block;
        let sound_but_worn = Mend::Sound {
            data_len: len,
            worn: true,
        };
        // a recovery block, one CRC table, one footer: each alone leaves the data sound and says the trailer is worn
        for at in [
            parity_at + 100,
            table_at + 5,
            table_at + shape.table_len() + 5,
            all.len() - 3,
            all.len() - FOOTER - 3,
        ] {
            let mut hurt = all.clone();
            hurt[at] ^= 0xff;
            assert_eq!(mend(&hurt), sound_but_worn, "at {at}");
        }
        // data damage is still rebuilt with one table, one footer and some recovery blocks gone
        let mut hurt = all.clone();
        hurt[1000] ^= 1;
        hurt[parity_at + 100] ^= 1;
        hurt[table_at + 5] ^= 1;
        hurt[all.len() - 3] ^= 1;
        assert!(matches!(mend(&hurt), Mend::Mended { data: d, blocks: 1 } if d == data));
        // both tables gone: nothing can say what is damaged, so the data is given as it is
        let mut hurt = all.clone();
        hurt[table_at + 5] ^= 1;
        hurt[table_at + shape.table_len() + 9] ^= 1;
        assert_eq!(mend(&hurt), sound_but_worn);
        // both footers gone, or the file cut short: no trailer to read
        let mut hurt = all.clone();
        hurt[all.len() - 3] ^= 1;
        hurt[all.len() - FOOTER - 3] ^= 1;
        assert_eq!(mend(&hurt), Mend::None);
        assert_eq!(mend(&all[..all.len() - 10]), Mend::None);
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
