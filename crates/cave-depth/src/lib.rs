//! Depth in station clips (spec Part G). A clip recorded by a phone that senses depth keeps, beside it, how far away every
//! part of the picture was: `images/<photo id>.depth`. The file holds deflate-compressed 16-bit millimetre frames with
//! their times, the depth camera's lens values, the source (`lidar`: measured; `estimated`: ARCore's guess from the
//! phone's movement) and the clip's SHA-256. This crate writes and reads it, looks up depth at a clip pixel, turns a pick
//! into a point in the camera's 3D frame, and measures distances with an uncertainty. Pure: no file, clock or entropy.

use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::decompress_to_vec;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::VecDeque;

pub mod cards;

/// The file's first bytes.
pub const MAGIC: &[u8; 8] = b"CCDEPTH1";
/// The format version this crate writes and reads.
pub const VERSION: u32 = 1;

/// Where the depth came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// Measured by LiDAR (iPhone, iPad).
    Lidar,
    /// Estimated by ARCore from the phone's movement (Android): wider uncertainty, said everywhere.
    Estimated,
}

/// The depth camera's intrinsics, in depth pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Lens {
    /// Focal length, x (pixels).
    pub fx: f64,
    /// Focal length, y (pixels).
    pub fy: f64,
    /// Principal point, x (pixels).
    pub cx: f64,
    /// Principal point, y (pixels).
    pub cy: f64,
}

/// The file's header.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Header {
    /// The format version ([`VERSION`]).
    pub version: u32,
    /// Measured or estimated.
    pub source: Source,
    /// Depth frame width (pixels).
    pub width: u32,
    /// Depth frame height (pixels).
    pub height: u32,
    /// The clip's picture width the depth covers (pixels).
    pub video_width: u32,
    /// The clip's picture height the depth covers (pixels).
    pub video_height: u32,
    /// The depth camera's lens.
    pub lens: Lens,
    /// SHA-256 of the clip this depth was recorded with.
    pub clip_sha: String,
    /// The capture frame is north-aligned (ARKit `.gravityAndHeading`: x east, y up, z south); false on Android.
    #[serde(default)]
    pub north_aligned: bool,
    /// The camera's position in the capture frame when recording started.
    #[serde(default)]
    pub start_camera: [f64; 3],
    /// Station cards seen while recording, capture frame ([`cards::CardSeen`], the form Capture's shots used).
    #[serde(default)]
    pub cards: Vec<cards::CardSeen>,
    /// When each card was first accepted (steady), seconds into the clip: `(card id, t)`.
    #[serde(default)]
    pub card_times: Vec<(u32, f64)>,
    /// Each frame carries the camera's pose (camera to capture frame, 3×4 row-major, f32) after its time.
    #[serde(default)]
    pub posed: bool,
    /// How the clip's picture is turned for showing, clockwise degrees (0, 90, 180 or 270): the depth frames and
    /// `video_width` × `video_height` are the camera sensor's own (landscape) way up, while a clip recorded with the
    /// phone upright plays turned 90°. Picks are in the clip as shown, and are turned back before the lookup.
    #[serde(default)]
    pub video_rotation: u32,
}

/// Why a depth file could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DepthError {
    /// It does not start with [`MAGIC`].
    BadMagic,
    /// The header is not this format's JSON (or another version).
    BadHeader(String),
    /// The file ends early.
    Truncated,
    /// A frame does not inflate to `width × height` readings, or there is no such frame.
    BadFrame,
    /// It belongs to another clip.
    WrongClip,
}

impl std::fmt::Display for DepthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DepthError::BadMagic => f.write_str("not a CaveCAD depth file"),
            DepthError::BadHeader(e) => write!(f, "the depth file's header cannot be read ({e})"),
            DepthError::Truncated => f.write_str("the depth file is cut short"),
            DepthError::BadFrame => f.write_str("a depth frame is damaged"),
            DepthError::WrongClip => f.write_str("the depth file belongs to another clip"),
        }
    }
}

impl std::error::Error for DepthError {}

/// Writes a depth file: `frames` are (seconds from the clip's start, millimetres row by row from the top left, 0 for
/// no reading), in any order.
pub fn write(header: &Header, frames: &[(f64, Vec<u16>)]) -> Vec<u8> {
    let h = Header {
        posed: false,
        ..header.clone()
    };
    write_frames(&h, frames.iter().map(|(t, mm)| (*t, None, mm.as_slice())))
}

/// Writes a depth file whose frames carry the camera's pose (camera to capture frame, 3×4 row-major).
pub fn write_posed(header: &Header, frames: &[(f64, [f32; 12], Vec<u16>)]) -> Vec<u8> {
    let h = Header {
        posed: true,
        ..header.clone()
    };
    write_frames(
        &h,
        frames
            .iter()
            .map(|(t, p, mm)| (*t, Some(*p), mm.as_slice())),
    )
}

fn write_frames<'a>(
    header: &Header,
    frames: impl ExactSizeIterator<Item = (f64, Option<[f32; 12]>, &'a [u16])>,
) -> Vec<u8> {
    let mut out = MAGIC.to_vec();
    let h = serde_json::to_vec(header).unwrap_or_default();
    out.extend((h.len() as u32).to_le_bytes());
    out.extend(h);
    out.extend((frames.len() as u32).to_le_bytes());
    for (t, pose, mm) in frames {
        let raw: Vec<u8> = mm.iter().flat_map(|v| v.to_le_bytes()).collect();
        let z = compress_to_vec(&raw, 6);
        out.extend(t.to_le_bytes());
        if let Some(p) = pose {
            for v in p {
                out.extend(v.to_le_bytes());
            }
        }
        out.extend((z.len() as u32).to_le_bytes());
        out.extend(z);
    }
    out
}

/// How many decoded frames a [`DepthFile`] keeps, most recently asked for first (about 100 kB each at 256×192, so
/// about 2.4 MB a clip): the Depth colour asks for the same frame on every screen refresh while a clip plays (depth
/// comes 10 times a second, the screen 60), and measuring asks again for the frame on screen.
pub const FRAMES_KEPT: usize = 24;

/// A read depth file: its header and its frames (kept compressed until asked for), in time order. It keeps the last
/// [`FRAMES_KEPT`] decoded frames, so asking again is cheap; nothing it keeps is ever written anywhere.
#[derive(Clone, Debug)]
pub struct DepthFile {
    /// The header.
    pub header: Header,
    frames: Vec<Frame>,
    /// Decoded frames, least recently asked for first.
    decoded: RefCell<VecDeque<(usize, Vec<u16>)>>,
    /// The points each frame keeps for a cloud, by how it was thinned, least recently used first.
    kept: RefCell<VecDeque<Kept>>,
}

/// How many ways of thinning (stride, share kept, seed) a [`DepthFile`] keeps each frame's points for: the 3D view asks
/// for one share far off and all of them close up.
pub const THINNINGS_KEPT: usize = 2;

/// The depth pixels a cloud keeps from each frame for one way of thinning: (pixel index, millimetres), filled in as
/// frames are first asked for. A few bytes a point (about 0.6 MB for a 30 s clip at 15 %), device memory only.
#[derive(Clone, Debug)]
struct Kept {
    stride: usize,
    keep: u64,
    seed: u64,
    frames: Vec<Option<Vec<(u32, u16)>>>,
}

#[derive(Clone, Debug)]
struct Frame {
    t: f64,
    pose: Option<[f64; 12]>,
    z: Vec<u8>,
}

struct Cursor<'a> {
    b: &'a [u8],
    at: usize,
}

impl Cursor<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DepthError> {
        let end = self.at.checked_add(n).ok_or(DepthError::Truncated)?;
        let s = self.b.get(self.at..end).ok_or(DepthError::Truncated)?;
        self.at = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, DepthError> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| DepthError::Truncated)?,
        ))
    }
    fn f64(&mut self) -> Result<f64, DepthError> {
        Ok(f64::from_le_bytes(
            self.take(8)?
                .try_into()
                .map_err(|_| DepthError::Truncated)?,
        ))
    }
    fn f32(&mut self) -> Result<f32, DepthError> {
        Ok(f32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| DepthError::Truncated)?,
        ))
    }
}

/// Reads a depth file. `clip_sha`: when given, a file for another clip is refused.
pub fn read(bytes: &[u8], clip_sha: Option<&str>) -> Result<DepthFile, DepthError> {
    let mut c = Cursor { b: bytes, at: 0 };
    if bytes.len() < 8 || &bytes[..8] != MAGIC {
        return Err(DepthError::BadMagic);
    }
    c.take(8)?;
    let n = c.u32()? as usize;
    let header: Header =
        serde_json::from_slice(c.take(n)?).map_err(|e| DepthError::BadHeader(e.to_string()))?;
    if header.version != VERSION
        || header.width == 0
        || header.height == 0
        || header.video_width == 0
        || header.video_height == 0
    {
        return Err(DepthError::BadHeader("unsupported version or size".into()));
    }
    if clip_sha.is_some_and(|s| s != header.clip_sha) {
        return Err(DepthError::WrongClip);
    }
    let count = c.u32()? as usize;
    let mut frames = Vec::with_capacity(count.min(10_000));
    for _ in 0..count {
        let t = c.f64()?;
        let pose = if header.posed {
            let mut p = [0.0f64; 12];
            for v in &mut p {
                *v = c.f32()? as f64;
            }
            Some(p)
        } else {
            None
        };
        let len = c.u32()? as usize;
        frames.push(Frame {
            t,
            pose,
            z: c.take(len)?.to_vec(),
        });
    }
    frames.sort_by(|a, b| a.t.total_cmp(&b.t));
    Ok(DepthFile {
        header,
        frames,
        decoded: RefCell::default(),
        kept: RefCell::default(),
    })
}

/// Whether point `index` survives thinning to about `keep` (0 to 1) of the points, decided by a seeded hash
/// (splitmix64): the same seed always keeps the same points, so a thinned cloud never flickers between redraws.
pub fn thin_keep(index: u64, seed: u64, keep: f64) -> bool {
    if keep >= 1.0 {
        return true;
    }
    let mut z = index ^ seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z as f64) < keep.max(0.0) * u64::MAX as f64
}

/// One standard deviation of a depth reading `d` metres away: LiDAR 3 cm + 1% of the distance (about ±5 cm at 2 m);
/// estimated 6 cm + 18% (about ±0.6 m at 3 m).
pub fn sigma(source: Source, d: f64) -> f64 {
    match source {
        Source::Lidar => 0.03 + 0.01 * d,
        Source::Estimated => 0.06 + 0.18 * d,
    }
}

/// What a tap (or two) measured, in metres.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Measure {
    /// Measured or estimated.
    pub source: Source,
    /// The time of the depth frame used.
    pub frame_time: f64,
    /// The first point's distance from the camera.
    pub a: f64,
    /// Its uncertainty (one standard deviation).
    pub a_sigma: f64,
    /// The second point's distance from the camera.
    pub b: Option<f64>,
    /// Its uncertainty.
    pub b_sigma: Option<f64>,
    /// The distance between the two points.
    pub between: Option<f64>,
    /// Its uncertainty: √(σa² + σb²).
    pub between_sigma: Option<f64>,
}

impl DepthFile {
    /// How many frames.
    pub fn len(&self) -> usize {
        self.frames.len()
    }

    /// True with no frames.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// The time (seconds from the clip's start) of frame `i`.
    pub fn time_of(&self, i: usize) -> f64 {
        self.frames.get(i).map_or(f64::NAN, |f| f.t)
    }

    /// The frame nearest in time to `t`, or `None` with no frames.
    pub fn frame_at(&self, t: f64) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }
        let i = self.frames.partition_point(|f| f.t < t);
        if i == 0 {
            return Some(0);
        }
        if i == self.frames.len() {
            return Some(i - 1);
        }
        Some(
            if (self.frames[i].t - t).abs() < (t - self.frames[i - 1].t).abs() {
                i
            } else {
                i - 1
            },
        )
    }

    /// Frame `i`'s readings, millimetres row by row (0: no reading). The last [`FRAMES_KEPT`] asked for are kept
    /// decoded; a damaged frame is never kept, so it is refused every time.
    pub fn frame(&self, i: usize) -> Result<Vec<u16>, DepthError> {
        {
            let mut d = self.decoded.borrow_mut();
            if let Some(k) = d.iter().position(|(j, _)| *j == i)
                && let Some(hit) = d.remove(k)
            {
                let out = hit.1.clone();
                d.push_back(hit);
                return Ok(out);
            }
        }
        let mm = self.inflate(i)?;
        let mut d = self.decoded.borrow_mut();
        while d.len() >= FRAMES_KEPT {
            d.pop_front();
        }
        d.push_back((i, mm.clone()));
        Ok(mm)
    }

    /// Frame `i` decoded from its compressed bytes.
    fn inflate(&self, i: usize) -> Result<Vec<u16>, DepthError> {
        let z = &self.frames.get(i).ok_or(DepthError::BadFrame)?.z;
        let raw = decompress_to_vec(z).map_err(|_| DepthError::BadFrame)?;
        let n = (self.header.width * self.header.height) as usize;
        if raw.len() != n * 2 {
            return Err(DepthError::BadFrame);
        }
        Ok(raw
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| u16::from_le_bytes(*b))
            .collect())
    }

    /// The clip's picture size as shown (turned by `video_rotation`).
    pub fn shown_size(&self) -> (u32, u32) {
        let h = &self.header;
        match h.video_rotation % 360 {
            90 | 270 => (h.video_height, h.video_width),
            _ => (h.video_width, h.video_height),
        }
    }

    /// The depth pixel under clip pixel (x, y) of the clip as shown.
    fn depth_px(&self, x: f64, y: f64) -> (f64, f64) {
        let h = &self.header;
        let (vw, vh) = (h.video_width as f64, h.video_height as f64);
        // turned back to the sensor's way up: showing turns (u, v) clockwise by the rotation
        let (x, y) = match h.video_rotation % 360 {
            90 => (y, vh - x),
            180 => (vw - x, vh - y),
            270 => (vw - y, x),
            _ => (x, y),
        };
        // the clip is the centre of the depth's picture: the same where their shapes agree (iPhone 4:3), the middle band
        // of a 4:3 depth image for a 16:9 clip (Android: Camera2 crops other outputs from the same sensor picture)
        let (dw, dh) = (h.width as f64, h.height as f64);
        let s = (dw / vw).min(dh / vh);
        (x * s + (dw - vw * s) / 2.0, y * s + (dh - vh * s) / 2.0)
    }

    /// The median of the valid readings in the 3×3 around depth pixel (u, v) of `mm`, in metres.
    fn median_at(&self, mm: &[u16], u: f64, v: f64) -> Option<f64> {
        let (w, h) = (self.header.width as i64, self.header.height as i64);
        let (cu, cv) = (u.floor() as i64, v.floor() as i64);
        let mut vals: Vec<u16> = Vec::with_capacity(9);
        for dv in -1..=1 {
            for du in -1..=1 {
                let (x, y) = (cu + du, cv + dv);
                if x >= 0 && y >= 0 && x < w && y < h {
                    let r = mm[(y * w + x) as usize];
                    if r > 0 {
                        vals.push(r);
                    }
                }
            }
        }
        if vals.is_empty() {
            return None;
        }
        vals.sort_unstable();
        Some(vals[vals.len() / 2] as f64 / 1000.0)
    }

    /// The depth (metres along the camera's axis) at clip pixel (x, y) in frame `i`: the median of the valid readings
    /// around it; `None` where nothing was read.
    pub fn depth_at(&self, i: usize, x: f64, y: f64) -> Result<Option<f64>, DepthError> {
        let mm = self.frame(i)?;
        let (u, v) = self.depth_px(x, y);
        Ok(self.median_at(&mm, u, v))
    }

    /// The point under clip pixel (x, y) in frame `i`, in the camera's frame (metres; x right, y down, z ahead).
    pub fn point_at(&self, i: usize, x: f64, y: f64) -> Result<Option<[f64; 3]>, DepthError> {
        let mm = self.frame(i)?;
        Ok(self.point_in(&mm, x, y))
    }

    fn point_in(&self, mm: &[u16], x: f64, y: f64) -> Option<[f64; 3]> {
        let (u, v) = self.depth_px(x, y);
        self.point_px(mm, u, v)
    }

    /// The point at depth pixel (u, v) of `mm`, in the camera's frame (as [`Self::point_at`]).
    fn point_px(&self, mm: &[u16], u: f64, v: f64) -> Option<[f64; 3]> {
        let z = self.median_at(mm, u, v)?;
        let l = self.header.lens;
        // the pick's centre in depth pixels: the pixel's middle is at +0.5
        let (pu, pv) = (u.floor() + 0.5, v.floor() + 0.5);
        Some([
            (pu - 0.5 - l.cx) / l.fx * z,
            (pv - 0.5 - l.cy) / l.fy * z,
            z,
        ])
    }

    /// Frame `i`'s camera pose (camera to capture frame, 3×4 row-major), when the file is posed.
    pub fn pose(&self, i: usize) -> Option<[f64; 12]> {
        self.frames.get(i).and_then(|f| f.pose)
    }

    /// The camera's position in the capture frame at frame `i`.
    pub fn position(&self, i: usize) -> Option<[f64; 3]> {
        self.pose(i).map(|p| [p[3], p[7], p[11]])
    }

    /// Where the camera looks at frame `i` (unit, capture frame): its −z axis.
    pub fn forward(&self, i: usize) -> Option<[f64; 3]> {
        self.pose(i).map(|p| [-p[2], -p[6], -p[10]])
    }

    /// The camera's path: `(t, position)` for every posed frame, in time order.
    pub fn path(&self) -> Vec<(f64, [f64; 3])> {
        (0..self.frames.len())
            .filter_map(|i| self.position(i).map(|p| (self.frames[i].t, p)))
            .collect()
    }

    /// Depth points in the capture frame, each with its distance from the camera that saw it, from every `every`-th
    /// posed frame up to `upto` seconds, every `stride`-th depth pixel each way, thinned to about `keep` of them
    /// ([`thin_keep`], seeded by `seed`: the same clip always keeps the same points). A pixel (u, v) at depth z is
    /// (u − cx)/fx·z right, (v − cy)/fy·z down, z ahead in the camera; ARKit and ARCore cameras have y up and look down
    /// −z, so that is (x, −y, −z) before the pose. Each frame's kept pixels are worked out once per way of thinning
    /// (the last [`THINNINGS_KEPT`] are kept), so a cloud asked for again as a clip plays costs only its arithmetic.
    pub fn cloud(
        &self,
        upto: f64,
        every: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Result<Vec<([f64; 3], f64)>, DepthError> {
        self.cloud_between(f64::NEG_INFINITY, upto, every, stride, keep, seed)
    }

    /// [`DepthFile::cloud`] from the frames at `from` seconds and later only (a clip's trim span: the depth outside it
    /// stays in the file, unseen, and comes back when the span is widened).
    pub fn cloud_between(
        &self,
        from: f64,
        upto: f64,
        every: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Result<Vec<([f64; 3], f64)>, DepthError> {
        let w = self.header.width as usize;
        let l = self.header.lens;
        let mut sets = self.kept.borrow_mut();
        let k = match sets
            .iter()
            .position(|s| s.stride == stride && s.keep == keep.to_bits() && s.seed == seed)
        {
            Some(k) => k,
            None => {
                while sets.len() >= THINNINGS_KEPT {
                    sets.pop_front();
                }
                sets.push_back(Kept {
                    stride,
                    keep: keep.to_bits(),
                    seed,
                    frames: vec![None; self.frames.len()],
                });
                sets.len() - 1
            }
        };
        if let Some(set) = sets.remove(k) {
            sets.push_back(set);
        }
        let Some(set) = sets.back_mut() else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for i in (0..self.frames.len()).step_by(every.max(1)) {
            let t = self.frames[i].t;
            let Some(p) = self.frames[i].pose.filter(|_| t >= from && t <= upto) else {
                continue;
            };
            if set.frames[i].is_none() {
                set.frames[i] = Some(self.kept_pixels(i, stride, keep, seed)?);
            }
            for &(px, d) in set.frames[i].as_deref().unwrap_or_default() {
                let (u, v) = (px as usize % w, px as usize / w);
                let z = d as f64 / 1000.0;
                let c = [
                    (u as f64 - l.cx) / l.fx * z,
                    -((v as f64 - l.cy) / l.fy * z),
                    -z,
                ];
                out.push((
                    [
                        p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3],
                        p[4] * c[0] + p[5] * c[1] + p[6] * c[2] + p[7],
                        p[8] * c[0] + p[9] * c[1] + p[10] * c[2] + p[11],
                    ],
                    (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(),
                ));
            }
        }
        Ok(out)
    }

    /// The depth pixels of frame `i` a cloud keeps: every `stride`-th each way, with a reading, surviving thinning;
    /// (pixel index, millimetres) row by row.
    fn kept_pixels(
        &self,
        i: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Result<Vec<(u32, u16)>, DepthError> {
        let (w, h) = (self.header.width as usize, self.header.height as usize);
        let mm = self.inflate(i)?; // not kept: a cloud reads every frame once and would push out the frames on screen
        let mut out = Vec::new();
        for v in (0..h).step_by(stride.max(1)) {
            for u in (0..w).step_by(stride.max(1)) {
                let d = mm[v * w + u];
                if d != 0 && thin_keep(((i as u64) << 32) | (v * w + u) as u64, seed, keep) {
                    out.push(((v * w + u) as u32, d));
                }
            }
        }
        Ok(out)
    }

    /// The camera's turn at `t` seconds (camera to capture frame, 3×3 row-major): the posed frames either side of `t`
    /// blended (held at the first and last); `None` when the file is not posed.
    pub fn turn_at(&self, t: f64) -> Option<[f64; 9]> {
        let rot = |i: usize| {
            self.pose(i)
                .map(|p| [p[0], p[1], p[2], p[4], p[5], p[6], p[8], p[9], p[10]])
        };
        let n = self.frames.len();
        if n == 0 {
            return None;
        }
        let i = self.frames.partition_point(|f| f.t <= t);
        if i == 0 {
            return rot(0);
        }
        if i == n {
            return rot(n - 1);
        }
        let (t0, t1) = (self.frames[i - 1].t, self.frames[i].t);
        let k = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
        Some(quat_to_rot(nlerp(
            rot_to_quat(&rot(i - 1)?),
            rot_to_quat(&rot(i)?),
            k,
        )))
    }

    /// Where frame `i`'s depth image sits on the picture at `t` seconds, as an affine map of depth pixels
    /// `[a, b, c, d, e, f]` (x' = a·x + c·y + e, y' = b·x + d·y + f: a canvas `transform`). Depth comes 10 times a
    /// second and the picture 30 to 60, so a frame's tint is shown for a tenth of a second while the camera turns; this
    /// moves it by that turn (rotation only, fitted at the image centre), so the tint follows a pan instead of trailing
    /// it and jumping. The identity when the file is not posed or the turn looks away from the frame.
    pub fn warp_at(&self, i: usize, t: f64) -> [f64; 6] {
        const SAME: [f64; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let (Some(p), Some(rt)) = (self.pose(i), self.turn_at(t)) else {
            return SAME;
        };
        let ri = [p[0], p[1], p[2], p[4], p[5], p[6], p[8], p[9], p[10]];
        let l = self.header.lens;
        // a depth pixel's ray in frame i's camera (ARKit/ARCore: x right, y up, looking down −z), into the capture frame,
        // into the camera at t, and back onto its pixels
        let to = |u: f64, v: f64| -> Option<(f64, f64)> {
            let c = [(u - l.cx) / l.fx, -(v - l.cy) / l.fy, -1.0];
            let w = [
                ri[0] * c[0] + ri[1] * c[1] + ri[2] * c[2],
                ri[3] * c[0] + ri[4] * c[1] + ri[5] * c[2],
                ri[6] * c[0] + ri[7] * c[1] + ri[8] * c[2],
            ];
            let d = [
                rt[0] * w[0] + rt[3] * w[1] + rt[6] * w[2],
                rt[1] * w[0] + rt[4] * w[1] + rt[7] * w[2],
                rt[2] * w[0] + rt[5] * w[1] + rt[8] * w[2],
            ];
            (d[2] < -1e-6).then(|| (l.cx + l.fx * d[0] / -d[2], l.cy - l.fy * d[1] / -d[2]))
        };
        let (mx, my) = (
            self.header.width as f64 / 2.0,
            self.header.height as f64 / 2.0,
        );
        let s = mx.max(1.0) / 2.0;
        let (Some(o), Some(x), Some(y)) = (to(mx, my), to(mx + s, my), to(mx, my + s)) else {
            return SAME;
        };
        let (a, b) = ((x.0 - o.0) / s, (x.1 - o.1) / s);
        let (c, d) = ((y.0 - o.0) / s, (y.1 - o.1) / s);
        [a, b, c, d, o.0 - a * mx - c * my, o.1 - b * mx - d * my]
    }

    /// Measures at `t` seconds: the first pick's distance from the camera, and with a second pick, the distance between
    /// them. `None` when the first pick (or the second, when given) has no reading.
    pub fn measure(
        &self,
        t: f64,
        a: (f64, f64),
        b: Option<(f64, f64)>,
    ) -> Result<Option<Measure>, DepthError> {
        let Some(i) = self.frame_at(t) else {
            return Ok(None);
        };
        let mm = self.frame(i)?;
        let src = self.header.source;
        let norm = |p: [f64; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        // a pick is on the picture at t, where the tint is shown moved by the camera's turn ([`Self::warp_at`]): undo that
        // move to find the depth pixel under it in frame i
        let [wa, wb, wc, wd, we, wf] = self.warp_at(i, t);
        let det = wa * wd - wb * wc;
        let under = |x: f64, y: f64| -> Option<[f64; 3]> {
            let (u, v) = self.depth_px(x, y);
            let (u, v) = if det.abs() > 1e-9 {
                let (du, dv) = (u - we, v - wf);
                ((wd * du - wc * dv) / det, (wa * dv - wb * du) / det)
            } else {
                (u, v)
            };
            self.point_px(&mm, u, v)
        };
        let Some(pa) = under(a.0, a.1) else {
            return Ok(None);
        };
        let da = norm(pa);
        let mut m = Measure {
            source: src,
            frame_time: self.time_of(i),
            a: da,
            a_sigma: sigma(src, da),
            b: None,
            b_sigma: None,
            between: None,
            between_sigma: None,
        };
        if let Some(b) = b {
            let Some(pb) = under(b.0, b.1) else {
                return Ok(None);
            };
            let db = norm(pb);
            m.b = Some(db);
            m.b_sigma = Some(sigma(src, db));
            m.between = Some(norm([pa[0] - pb[0], pa[1] - pb[1], pa[2] - pb[2]]));
            m.between_sigma = Some(sigma(src, da).hypot(sigma(src, db)));
        }
        Ok(Some(m))
    }
}

/// A rotation (3×3 row-major) as a unit quaternion (w, x, y, z).
fn rot_to_quat(m: &[f64; 9]) -> [f64; 4] {
    let tr = m[0] + m[4] + m[8];
    let q = if tr > 0.0 {
        let s = (tr + 1.0).sqrt() * 2.0;
        [
            s / 4.0,
            (m[7] - m[5]) / s,
            (m[2] - m[6]) / s,
            (m[3] - m[1]) / s,
        ]
    } else if m[0] > m[4] && m[0] > m[8] {
        let s = (1.0 + m[0] - m[4] - m[8]).sqrt() * 2.0;
        [
            (m[7] - m[5]) / s,
            s / 4.0,
            (m[1] + m[3]) / s,
            (m[2] + m[6]) / s,
        ]
    } else if m[4] > m[8] {
        let s = (1.0 + m[4] - m[0] - m[8]).sqrt() * 2.0;
        [
            (m[2] - m[6]) / s,
            (m[1] + m[3]) / s,
            s / 4.0,
            (m[5] + m[7]) / s,
        ]
    } else {
        let s = (1.0 + m[8] - m[0] - m[4]).sqrt() * 2.0;
        [
            (m[3] - m[1]) / s,
            (m[2] + m[6]) / s,
            (m[5] + m[7]) / s,
            s / 4.0,
        ]
    };
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    q.map(|v| v / n)
}

/// Blends two unit quaternions by `k` (0 the first, 1 the second) the short way round, normalised.
fn nlerp(a: [f64; 4], b: [f64; 4], k: f64) -> [f64; 4] {
    let dot: f64 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    let b = if dot < 0.0 { b.map(|v| -v) } else { b };
    let q = [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * k);
    let n = q.iter().map(|v| v * v).sum::<f64>().sqrt().max(1e-12);
    q.map(|v| v / n)
}

/// A unit quaternion (w, x, y, z) as a rotation (3×3 row-major).
fn quat_to_rot(q: [f64; 4]) -> [f64; 9] {
    let [w, x, y, z] = q;
    [
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y - w * z),
        2.0 * (x * z + w * y),
        2.0 * (x * y + w * z),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z - w * x),
        2.0 * (x * z - w * y),
        2.0 * (y * z + w * x),
        1.0 - 2.0 * (x * x + y * y),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "abababababababababababababababababababababababababababababababab";

    fn header(source: Source) -> Header {
        Header {
            version: VERSION,
            source,
            width: 256,
            height: 192,
            video_width: 960,
            video_height: 720,
            lens: Lens {
                fx: 200.0,
                fy: 200.0,
                cx: 128.0,
                cy: 96.0,
            },
            clip_sha: SHA.into(),
            north_aligned: false,
            start_camera: [0.0, 0.0, 0.0],
            cards: Vec::new(),
            card_times: Vec::new(),
            posed: false,
            video_rotation: 0,
        }
    }

    /// The header JSON (with cards) exactly as the code wrote it while `cards` were `cave_capture::CardSeen`, captured
    /// before the move into [`cards`]: it must read and write back byte for byte.
    #[test]
    fn cards_json_is_unchanged_by_the_move() {
        const OLD: &str = r#"{"version":1,"source":"lidar","width":256,"height":192,"video_width":960,"video_height":720,"lens":{"fx":200.0,"fy":200.0,"cx":128.0,"cy":96.0},"clip_sha":"ab","north_aligned":true,"start_camera":[0.5,1.2,-0.3],"cards":[{"id":2,"word":"CURRENT","point":[0.1,-1.4,-1.0],"corners":[],"sightings":9,"spread_m":0.004},{"id":12,"word":"FORWARD","point":[2.345678901234567,0.0,-3.1],"corners":[[1.0,2.0,3.0],[0.1,0.2,0.3],[-1.5,1e-7,4.0],[7.0,8.0,9.25]],"sightings":31,"spread_m":0.0125}],"card_times":[[2,0.8],[12,1.25]],"posed":true,"video_rotation":90}"#;
        let h: Header = serde_json::from_str(OLD).unwrap();
        assert_eq!(
            h.cards[1],
            cards::CardSeen {
                id: cards::CARD_FORWARD,
                word: "FORWARD".into(),
                point: [2.345678901234567, 0.0, -3.1],
                corners: vec![
                    [1.0, 2.0, 3.0],
                    [0.1, 0.2, 0.3],
                    [-1.5, 1e-7, 4.0],
                    [7.0, 8.0, 9.25]
                ],
                sightings: 31,
                spread_m: 0.0125,
            }
        );
        assert_eq!(serde_json::to_string(&h).unwrap(), OLD);
    }

    /// The bytes as the phone recorders put them together by hand (DepthRecorder.swift): JSONSerialization's header
    /// with the cards in Capture's `CardSeenRecord.json` form, then per frame the time, 12 f32 of pose and the length.
    #[test]
    fn a_file_as_the_phone_recorders_write_it() {
        let header = r#"{"version":1,"source":"lidar","width":256,"height":192,"video_width":960,"video_height":720,
            "lens":{"fx":200,"fy":200,"cx":128,"cy":96},"clip_sha":"abababababababababababababababababababababababababababababababab",
            "north_aligned":true,"start_camera":[0.5,1.2,-0.3],
            "cards":[{"id":2,"word":"CURRENT","point":[0.1,-1.4,-1.0],"corners":[],"sightings":9,"spread_m":0.004}],
            "card_times":[[2,0.8]],"posed":true,"video_rotation":90}"#;
        let mut b = MAGIC.to_vec();
        b.extend((header.len() as u32).to_le_bytes());
        b.extend(header.as_bytes());
        b.extend(1u32.to_le_bytes());
        b.extend(0.25f64.to_le_bytes());
        for v in [
            1.0f32, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 1.2, 0.0, 0.0, 1.0, -0.3,
        ] {
            b.extend(v.to_le_bytes());
        }
        let raw: Vec<u8> = wall(1500).iter().flat_map(|v| v.to_le_bytes()).collect();
        let z = compress_to_vec(&raw, 6);
        b.extend((z.len() as u32).to_le_bytes());
        b.extend(z);
        let f = read(&b, Some(SHA)).unwrap();
        let h = &f.header;
        assert!(h.posed && h.north_aligned && h.video_rotation == 90);
        assert_eq!(
            (h.cards.len(), h.cards[0].id, h.card_times.clone()),
            (1, 2, vec![(2, 0.8)])
        );
        assert_eq!(
            f.position(0),
            Some([0.5, 1.2000000476837158, -0.30000001192092896])
        );
        assert_eq!(f.depth_at(0, 360.0, 480.0).unwrap(), Some(1.5));
    }

    #[test]
    fn a_wide_clip_is_the_middle_of_a_four_by_three_depth_picture() {
        // Android: ARCore's 160x120 depth (4:3) under a 1280x720 clip (16:9), a wall 2 m ahead
        let h = Header {
            source: Source::Estimated,
            width: 160,
            height: 120,
            video_width: 1280,
            video_height: 720,
            lens: Lens {
                fx: 100.0,
                fy: 100.0,
                cx: 80.0,
                cy: 60.0,
            },
            ..header(Source::Estimated)
        };
        let f = read(&write(&h, &[(0.0, vec![2000u16; 160 * 120])]), None).unwrap();
        let p = f.point_at(0, 640.0, 360.0).unwrap().unwrap();
        assert!(
            p[0].abs() < 1e-9 && p[1].abs() < 1e-9,
            "the centres agree: {p:?}"
        );
        let p = f.point_at(0, 1040.0, 360.0).unwrap().unwrap();
        assert!(
            (p[0] - 1.0).abs() < 1e-9,
            "the clip's width is the depth's width: {p:?}"
        );
        let p = f.point_at(0, 640.0, 0.0).unwrap().unwrap();
        assert!(
            (p[1] + 0.9).abs() < 1e-9,
            "the clip's top edge is 15 depth rows down: {p:?}"
        );
    }

    #[test]
    fn a_clip_shown_turned_is_picked_as_shown() {
        // the same pick as `depth_at_a_clip_pixel_and_its_point_in_3d` (sensor 855, 360: 1 m right at 2 m), on a
        // clip shown turned: upright (90), upside down (180) and the other way (270)
        for (rot, at, size) in [
            (90, (360.0, 855.0), (720, 960)),
            (180, (105.0, 360.0), (960, 720)),
            (270, (360.0, 105.0), (720, 960)),
        ] {
            let h = Header {
                video_rotation: rot,
                ..header(Source::Lidar)
            };
            let f = read(&write(&h, &[(0.0, wall(2000))]), None).unwrap();
            assert_eq!(f.shown_size(), size, "{rot}");
            let p = f.point_at(0, at.0, at.1).unwrap().unwrap();
            assert!(
                (p[0] - 1.0).abs() < 1e-9 && p[1].abs() < 1e-9 && (p[2] - 2.0).abs() < 1e-9,
                "{rot}: {p:?}"
            );
        }
        let old: Header = serde_json::from_str(
            &serde_json::to_string(&header(Source::Lidar))
                .unwrap()
                .replace(",\"video_rotation\":0", ""),
        )
        .unwrap();
        assert_eq!(
            old.video_rotation, 0,
            "a file without it is shown as recorded"
        );
    }

    /// A flat wall `mm` millimetres straight ahead, with a hole in the top-left corner.
    fn wall(mm: u16) -> Vec<u16> {
        let mut f = vec![mm; 256 * 192];
        f[0] = 0;
        f
    }

    #[test]
    fn a_file_reads_back_as_written_and_is_checked() {
        let bytes = write(
            &header(Source::Lidar),
            &[(0.5, wall(2000)), (0.0, wall(1000))],
        );
        let f = read(&bytes, Some(SHA)).unwrap();
        assert_eq!(f.header, header(Source::Lidar));
        assert_eq!(f.len(), 2);
        assert_eq!(
            (f.time_of(0), f.time_of(1)),
            (0.0, 0.5),
            "frames in time order"
        );
        assert_eq!(f.frame(1).unwrap(), wall(2000));
        assert_eq!(
            read(&bytes, Some(&"cd".repeat(32))).unwrap_err(),
            DepthError::WrongClip
        );
        assert_eq!(
            read(b"NOTDEPTH....", None).unwrap_err(),
            DepthError::BadMagic
        );
        assert_eq!(
            read(&bytes[..bytes.len() - 3], None).unwrap_err(),
            DepthError::Truncated
        );
        let short = write(&header(Source::Lidar), &[(0.0, vec![1u16; 10])]);
        assert_eq!(
            read(&short, None).unwrap().frame(0).unwrap_err(),
            DepthError::BadFrame
        );
    }

    #[test]
    fn the_nearest_frame_in_time() {
        let f = read(
            &write(
                &header(Source::Lidar),
                &[(0.0, wall(1000)), (0.1, wall(1100)), (0.2, wall(1200))],
            ),
            None,
        )
        .unwrap();
        assert_eq!(
            (
                f.frame_at(0.04),
                f.frame_at(0.06),
                f.frame_at(9.0),
                f.frame_at(-1.0)
            ),
            (Some(0), Some(1), Some(2), Some(0))
        );
    }

    #[test]
    fn depth_at_a_clip_pixel_and_its_point_in_3d() {
        let f = read(&write(&header(Source::Lidar), &[(0.0, wall(2000))]), None).unwrap();
        assert_eq!(
            f.depth_at(0, 480.0, 360.0).unwrap(),
            Some(2.0),
            "the centre of the picture"
        );
        let p = f.point_at(0, 480.0 + 375.0, 360.0).unwrap().unwrap();
        assert!(
            (p[0] - 1.0).abs() < 1e-9 && p[1].abs() < 1e-9 && (p[2] - 2.0).abs() < 1e-9,
            "100 depth px right at 2 m is 1 m right"
        );
        assert_eq!(
            f.depth_at(0, 0.0, 0.0).unwrap(),
            Some(2.0),
            "the median of the readings around a hole"
        );
    }

    #[test]
    fn holes_give_no_reading() {
        let f = read(
            &write(&header(Source::Lidar), &[(0.0, vec![0u16; 256 * 192])]),
            None,
        )
        .unwrap();
        assert_eq!(f.depth_at(0, 480.0, 360.0).unwrap(), None);
        assert!(f.measure(0.0, (480.0, 360.0), None).unwrap().is_none());
    }

    #[test]
    fn measuring_a_wall_from_two_metres() {
        let f = read(&write(&header(Source::Lidar), &[(0.0, wall(2000))]), None).unwrap();
        let one = f.measure(0.0, (480.0, 360.0), None).unwrap().unwrap();
        assert!(
            (one.a - 2.0).abs() < 1e-9
                && (one.a_sigma - 0.05).abs() < 1e-9
                && one.between.is_none()
        );
        let two = f
            .measure(0.0, (480.0 - 375.0, 360.0), Some((480.0 + 375.0, 360.0)))
            .unwrap()
            .unwrap();
        assert!(
            (two.between.unwrap() - 2.0).abs() < 1e-9,
            "wall to wall across the picture"
        );
        let sa = sigma(Source::Lidar, two.a);
        let sb = sigma(Source::Lidar, two.b.unwrap());
        assert!((two.between_sigma.unwrap() - sa.hypot(sb)).abs() < 1e-12);
        assert_eq!(two.source, Source::Lidar);
    }

    /// A camera pose (3×4 row-major) turned `deg` about its own up axis (positive: to the left, seen from above).
    fn yawed(deg: f64) -> [f32; 12] {
        let (s, c) = deg.to_radians().sin_cos();
        [c, 0.0, s, 0.0, 0.0, 1.0, 0.0, 0.0, -s, 0.0, c, 0.0].map(|v| v as f32)
    }

    #[test]
    fn the_tint_follows_the_camera_turn_between_depth_frames() {
        let posed = Header {
            posed: true,
            ..header(Source::Lidar)
        };
        let f = read(
            &write_posed(
                &posed,
                &[(0.0, yawed(0.0), wall(2000)), (0.1, yawed(6.0), wall(2000))],
            ),
            None,
        )
        .unwrap();
        let close = |a: [f64; 6], b: [f64; 6]| a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 0.05);
        // at its own time a frame sits where it is
        assert!(close(f.warp_at(0, 0.0), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        // halfway to the next frame the camera has turned 3° left, so the scene (and the tint) moves right by about
        // fx·tan 3° = 10.5 depth pixels, and not up or down
        let w = f.warp_at(0, 0.05);
        let shift = 200.0 * 3f64.to_radians().tan();
        let centre = (
            w[0] * 128.0 + w[2] * 96.0 + w[4],
            w[1] * 128.0 + w[3] * 96.0 + w[5],
        );
        assert!((centre.0 - (128.0 + shift)).abs() < 0.3, "{centre:?}");
        assert!((centre.1 - 96.0).abs() < 0.3, "{centre:?}");
        // the next frame shown early is moved back the other way
        let back = f.warp_at(1, 0.05);
        let c1 = (
            back[0] * 128.0 + back[2] * 96.0 + back[4],
            back[1] * 128.0 + back[3] * 96.0 + back[5],
        );
        assert!((c1.0 - (128.0 - shift)).abs() < 0.3, "{c1:?}");
        // held past the ends, never extrapolated
        assert!(close(f.warp_at(1, 5.0), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        // a pick on the picture reads the depth under the moved tint: a wall 2 m away on the left half only, picked just
        // right of where its edge was in frame 0; by t = 0.05 the tint (and the wall in the picture) moved right 10.5
        // depth pixels, so the pick lands on the wall
        let half: Vec<u16> = (0..256 * 192)
            .map(|k| if k % 256 < 128 { 2000 } else { 0 })
            .collect();
        let edge = read(
            &write_posed(
                &posed,
                &[(0.0, yawed(0.0), half.clone()), (0.1, yawed(6.0), half)],
            ),
            None,
        )
        .unwrap();
        // depth pixel 133 (5 right of the edge) is clip pixel 133 · 960/256
        let pick = (133.5 * 960.0 / 256.0, 96.0 * 720.0 / 192.0);
        assert_eq!(
            edge.measure(0.0, pick, None).unwrap(),
            None,
            "at frame 0's own time it is off the wall"
        );
        let m = edge
            .measure(0.04, pick, None)
            .unwrap()
            .expect("moved with the turn, it is on the wall");
        assert!((m.a - 2.0).abs() < 0.05, "{}", m.a);
        // a file without poses is drawn as it is
        let plain = read(
            &write(
                &header(Source::Lidar),
                &[(0.0, wall(2000)), (0.1, wall(2000))],
            ),
            None,
        )
        .unwrap();
        assert_eq!(plain.warp_at(0, 0.05), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn quaternions_round_trip_and_blend_the_short_way() {
        for deg in [0.0, 30.0, 179.0, -120.0] {
            let p = yawed(deg).map(f64::from);
            let m = [p[0], p[1], p[2], p[4], p[5], p[6], p[8], p[9], p[10]];
            let back = quat_to_rot(rot_to_quat(&m));
            assert!(
                m.iter().zip(&back).all(|(a, b)| (a - b).abs() < 1e-6),
                "{deg}"
            );
        }
        let q = |d: f64| {
            let p = yawed(d).map(f64::from);
            rot_to_quat(&[p[0], p[1], p[2], p[4], p[5], p[6], p[8], p[9], p[10]])
        };
        let mid = quat_to_rot(nlerp(q(170.0), q(-170.0), 0.5));
        assert!(
            (mid[0] + 1.0).abs() < 1e-6,
            "halfway from 170° to −170° is 180°, not 0°"
        );
    }

    #[test]
    fn a_posed_file_gives_points_and_a_path_in_the_capture_frame() {
        let h = Header {
            posed: true,
            ..header(Source::Lidar)
        };
        // the camera 1 m up at (2, 1, 0), looking down -z (ARKit's camera axes are the capture frame's here)
        let pose: [f32; 12] = [1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let f = read(
            &write_posed(&h, &[(0.0, pose, wall(2000)), (1.0, pose, wall(3000))]),
            None,
        )
        .unwrap();
        assert_eq!(f.position(0), Some([2.0, 1.0, 0.0]));
        assert_eq!(f.forward(0), Some([0.0, 0.0, -1.0]));
        let pts = f.cloud(f64::INFINITY, 1, 32, 1.0, 7).unwrap();
        // the centre pixel of each frame sits straight ahead, 2 m and 3 m from the camera
        assert!(pts.iter().any(|(p, d)| (p[0] - 2.0).abs() < 1e-6
            && (p[1] - 1.0).abs() < 1e-6
            && (p[2] + 2.0).abs() < 1e-6
            && (d - 2.0).abs() < 1e-6));
        assert!(pts.iter().any(|(p, _)| (p[2] + 3.0).abs() < 1e-6));
        let early = f.cloud(0.5, 1, 32, 1.0, 7).unwrap();
        assert!(
            early.iter().all(|(p, _)| (p[2] + 2.0).abs() < 1e-6),
            "only frames up to 0.5 s"
        );
        assert_eq!(f.path().len(), 2);
        let plain = read(&write(&header(Source::Lidar), &[(0.0, wall(2000))]), None).unwrap();
        assert!(
            plain.pose(0).is_none() && plain.cloud(9.0, 1, 64, 1.0, 7).unwrap().is_empty(),
            "no pose: no points"
        );
    }

    #[test]
    fn thinning_is_seeded_and_keeps_about_the_share_asked() {
        let kept = |seed: u64, keep: f64| {
            (0..20_000u64)
                .filter(|&i| thin_keep(i, seed, keep))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kept(42, 0.15),
            kept(42, 0.15),
            "the same seed keeps the same points"
        );
        assert_ne!(kept(42, 0.15), kept(43, 0.15), "another clip keeps others");
        let n = kept(42, 0.15).len() as f64 / 20_000.0;
        assert!((n - 0.15).abs() < 0.01, "about 15 % kept (got {n})");
        assert_eq!(kept(42, 1.0).len(), 20_000, "in full when zoomed close");
        assert!(kept(42, 0.0).is_empty());
    }

    #[test]
    fn decoded_frames_are_kept_a_bounded_few_and_read_the_same() {
        let frames: Vec<(f64, Vec<u16>)> = (0..40u16)
            .map(|i| (i as f64 * 0.1, wall(1000 + i * 10)))
            .collect();
        let f = read(&write(&header(Source::Lidar), &frames), None).unwrap();
        let fresh = |i| f.inflate(i).unwrap();
        assert_eq!(f.frame(3).unwrap(), fresh(3));
        assert_eq!(f.frame(3).unwrap(), fresh(3), "asked again: the kept copy");
        for i in 0..40 {
            assert_eq!(f.frame(i).unwrap(), fresh(i));
        }
        let kept: Vec<usize> = f.decoded.borrow().iter().map(|e| e.0).collect();
        assert_eq!(
            kept,
            (40 - FRAMES_KEPT..40).collect::<Vec<_>>(),
            "the last few, bounded"
        );
        // asking for a kept frame makes it the most recent: it outlives the next new one
        f.frame(40 - FRAMES_KEPT).unwrap();
        f.frame(0).unwrap();
        let kept: Vec<usize> = f.decoded.borrow().iter().map(|e| e.0).collect();
        assert!(kept.contains(&(40 - FRAMES_KEPT)) && !kept.contains(&(41 - FRAMES_KEPT)));
        assert_eq!(kept.len(), FRAMES_KEPT);
        assert_eq!(f.frame(99), Err(DepthError::BadFrame), "no such frame");
        // measuring reads the kept frame as it would a fresh one
        let again = read(&write(&header(Source::Lidar), &frames), None).unwrap();
        assert_eq!(
            f.measure(0.0, (105.0, 360.0), Some((855.0, 360.0)))
                .unwrap(),
            again
                .measure(0.0, (105.0, 360.0), Some((855.0, 360.0)))
                .unwrap()
        );
    }

    /// The cloud as it was worked out before each frame's points were kept: every frame decoded on every call.
    fn cloud_uncached(
        f: &DepthFile,
        upto: f64,
        every: usize,
        stride: usize,
        keep: f64,
        seed: u64,
    ) -> Vec<([f64; 3], f64)> {
        let (w, h) = (f.header.width as usize, f.header.height as usize);
        let l = f.header.lens;
        let mut out = Vec::new();
        for i in (0..f.len()).step_by(every.max(1)) {
            let Some(p) = f.pose(i).filter(|_| f.time_of(i) <= upto) else {
                continue;
            };
            let mm = f.inflate(i).unwrap();
            for v in (0..h).step_by(stride.max(1)) {
                for u in (0..w).step_by(stride.max(1)) {
                    let d = mm[v * w + u];
                    if d == 0 || !thin_keep(((i as u64) << 32) | (v * w + u) as u64, seed, keep) {
                        continue;
                    }
                    let z = d as f64 / 1000.0;
                    let c = [
                        (u as f64 - l.cx) / l.fx * z,
                        -((v as f64 - l.cy) / l.fy * z),
                        -z,
                    ];
                    out.push((
                        [
                            p[0] * c[0] + p[1] * c[1] + p[2] * c[2] + p[3],
                            p[4] * c[0] + p[5] * c[1] + p[6] * c[2] + p[7],
                            p[8] * c[0] + p[9] * c[1] + p[10] * c[2] + p[11],
                        ],
                        (c[0] * c[0] + c[1] * c[1] + c[2] * c[2]).sqrt(),
                    ));
                }
            }
        }
        out
    }

    #[test]
    fn a_cloud_from_kept_points_is_the_cloud_worked_out_afresh() {
        let h = Header {
            posed: true,
            ..header(Source::Lidar)
        };
        // a turning camera over an uneven wall with holes, 3 frames a second for 4 s
        let frames: Vec<(f64, [f32; 12], Vec<u16>)> = (0..12u32)
            .map(|i| {
                let (s, c) = (i as f32 * 0.1).sin_cos();
                let pose = [
                    c,
                    0.0,
                    s,
                    0.5,
                    0.0,
                    1.0,
                    0.0,
                    1.2,
                    -s,
                    0.0,
                    c,
                    i as f32 * 0.05,
                ];
                let mm = (0..256u32 * 192)
                    .map(|k| {
                        if (k * 7 + i) % 53 == 0 {
                            0
                        } else {
                            (1500 + (k % 256) * 3 + (k / 256) * 2 + i * 11) as u16
                        }
                    })
                    .collect();
                (i as f64 / 3.0, pose, mm)
            })
            .collect();
        let f = read(&write_posed(&h, &frames), None).unwrap();
        // as a clip plays: growing `upto`, the same thinning, then the 3D view zooming in and out
        let mut asks = Vec::new();
        for k in 0..=17 {
            asks.push((k as f64 * 0.25, 2, 4, 0.15, 9));
        }
        asks.extend([
            (f64::INFINITY, 2, 4, 0.15, 9),
            (f64::INFINITY, 2, 4, 1.0, 9),
            (f64::INFINITY, 1, 4, 1.0, 9),
            (2.0, 3, 8, 0.5, 9),
            (f64::INFINITY, 2, 4, 0.15, 9),
            (f64::INFINITY, 2, 4, 0.15, 10),
            (1.0, 1, 1, 1.0, 9),
            (f64::INFINITY, 2, 4, 0.15, 9),
        ]);
        for (upto, every, stride, keep, seed) in asks {
            assert_eq!(
                f.cloud(upto, every, stride, keep, seed).unwrap(),
                cloud_uncached(&f, upto, every, stride, keep, seed),
                "upto {upto}, every {every}, stride {stride}, keep {keep}, seed {seed}"
            );
            assert!(f.kept.borrow().len() <= THINNINGS_KEPT, "bounded");
        }
        assert!(!f.cloud(f64::INFINITY, 2, 4, 0.15, 9).unwrap().is_empty());
    }

    #[test]
    fn a_damaged_frame_is_refused_every_time_and_never_kept() {
        let mut b = write(&header(Source::Lidar), &[(0.0, wall(2000))]);
        let n = b.len();
        b[n - 20] ^= 0xff;
        b[n - 10] ^= 0xff;
        let f = read(&b, None).unwrap();
        assert_eq!(f.frame(0), Err(DepthError::BadFrame));
        assert_eq!(f.frame(0), Err(DepthError::BadFrame));
        assert!(f.decoded.borrow().is_empty());
        let posed = Header {
            posed: true,
            ..header(Source::Lidar)
        };
        let mut b = write_posed(&posed, &[(0.0, [0.0; 12], wall(2000))]);
        let n = b.len();
        b[n - 20] ^= 0xff;
        b[n - 10] ^= 0xff;
        let f = read(&b, None).unwrap();
        assert_eq!(f.cloud(9.0, 1, 4, 1.0, 1), Err(DepthError::BadFrame));
        assert_eq!(f.cloud(9.0, 1, 4, 1.0, 1), Err(DepthError::BadFrame));
    }

    #[test]
    fn estimated_depth_has_a_wider_uncertainty() {
        assert!((sigma(Source::Lidar, 2.0) - 0.05).abs() < 1e-12);
        assert!((sigma(Source::Estimated, 3.0) - 0.6).abs() < 1e-12);
        let f = read(
            &write(&header(Source::Estimated), &[(0.0, wall(3000))]),
            None,
        )
        .unwrap();
        let m = f.measure(0.0, (480.0, 360.0), None).unwrap().unwrap();
        assert_eq!(m.source, Source::Estimated);
        assert!((m.a_sigma - 0.6).abs() < 1e-9);
    }

    #[test]
    fn a_cloud_between_keeps_to_its_times() {
        let h = Header {
            posed: true,
            ..header(Source::Lidar)
        };
        let pose: [f32; 12] = [1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let f = read(
            &write_posed(&h, &[(0.0, pose, wall(2000)), (1.0, pose, wall(3000))]),
            None,
        )
        .unwrap();
        let late = f.cloud_between(0.5, f64::INFINITY, 1, 32, 1.0, 7).unwrap();
        assert!(!late.is_empty());
        assert!(
            late.iter().all(|(p, _)| (p[2] + 3.0).abs() < 1e-6),
            "only the frame at 1 s: depth before the trim stays in the file, unseen"
        );
        assert_eq!(
            f.cloud(f64::INFINITY, 1, 32, 1.0, 7).unwrap().len(),
            f.cloud_between(f64::NEG_INFINITY, f64::INFINITY, 1, 32, 1.0, 7)
                .unwrap()
                .len()
        );
    }
}
