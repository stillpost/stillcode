//! Stillcode: a scannable circular code in the shape of the Stillpost mark.
//!
//! A ring that opens to the right, a dot at its centre, tracks of dots
//! between, and three lines leaving through the gap. It carries short texts
//! (an address, a pairing link, a safety code) the way a QR code does, but is
//! its own symbology: not readable by a phone's stock QR reader, readable by
//! anything that implements this crate or `SPEC.md`.
//!
//! Zero dependencies, no unsafe, no I/O. The crate draws nothing itself:
//! [`layout`] and [`encode`] give a renderer the cells, and [`decode`] reads
//! a greyscale frame.
//!
//! ```
//! let v = stillcode::Version::fitting(20).unwrap(); // v1 when compiled in
//! let rows = stillcode::encode_for(v, stillcode::KIND_ADDRESS, b"kwee26@stillpost.dev").unwrap();
//! assert_eq!(rows.len(), v.tracks());
//! ```
//!
//! Geometry (units of the symbol radius R, the centre at the origin, angles
//! measured clockwise from +x as drawn on screen, y down):
//!
//! * a thick **locator ring** at r = 0.93, open over +-30 degrees around +x:
//!   the opening is the orientation mark, the ring is what a camera finds;
//! * a **centre dot** at r < 0.10;
//! * ten concentric **data tracks** between r = 0.22 and 0.78, cells spaced
//!   0.062 apart along the arc over the remaining 300 degrees. A cell is a
//!   large dot (1) or a tiny dot (0);
//! * three decorative **waves** leave through the opening; the decoder
//!   ignores them.
//!
//! 52 codeword bytes = 38 data + 14 Reed-Solomon parity over GF(256)
//! (corrects 7 wrong bytes). The first two data bytes are a header (`kind`,
//! `len`), leaving up to 36 payload bytes. Bits are XOR-masked with a fixed
//! stream and laid out in cell order, so a smudge hits few bytes.
//!
//! Decoding needs only a greyscale frame, no calibration, and tolerates
//! rotation, scale, uneven light, inverted polarity and a mirrored image.
//!
//! **Versions.** The above is layout v1. Layout v2 keeps the ring, the
//! centre dot and the opening, and packs sixteen tracks at a pitch of 0.040
//! (997 cells): 124 codeword bytes = 84 data + 40 parity (corrects 20 wrong
//! bytes), up to 82 payload bytes. Each version masks with its own stream, so
//! a code of one version never decodes as the other. The Cargo features `v1`
//! and `v2` (both on by default) select which versions are compiled in; a
//! reader built without a version does not read it. The root-level
//! [`encode`], [`layout`] and constants are v1; [`encode_for`] and
//! [`layout_for`] take a [`Version`].

#![allow(clippy::needless_range_loop, clippy::too_many_arguments)]

use std::f64::consts::PI;

pub const TRACKS: usize = 10;
pub const GAP_HALF_DEG: f64 = 30.0;
pub const RING_R: f64 = 0.93;
pub const RING_W: f64 = 0.095;
pub const DOT_R: f64 = 0.10;
pub const CELL_ON_R: f64 = 0.027;
pub const CELL_OFF_R: f64 = 0.010;
#[cfg(feature = "v1")]
const TRACK_R0: f64 = 0.22;
#[cfg(feature = "v1")]
const TRACK_STEP: f64 = 0.062;
#[cfg(feature = "v1")]
const ARC_PITCH: f64 = 0.062;
#[cfg(feature = "v1")]
const SAMPLE_R: f64 = 0.02;

pub const ECC: usize = 14;
pub const CODEWORD: usize = 52;
pub const DATA_BYTES: usize = CODEWORD - ECC; // 38
pub const MAX_PAYLOAD: usize = DATA_BYTES - 2; // 36

#[cfg(not(any(feature = "v1", feature = "v2")))]
compile_error!("stillcode: enable at least one of the features `v1` and `v2`");

/// A Stillcode layout version. A variant exists only when its feature is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Version {
    /// Ten tracks, 416 cells, up to 36 payload bytes.
    #[cfg(feature = "v1")]
    V1,
    /// Sixteen tracks, 997 cells, up to 82 payload bytes.
    #[cfg(feature = "v2")]
    V2,
}

/// The numbers that differ between versions (units of R).
struct Spec {
    tracks: usize,
    r0: f64,
    step: f64,
    pitch: f64,
    cell_on_r: f64,
    cell_off_r: f64,
    sample_r: f64,
    ecc: usize,
    codeword: usize,
    seed: u32,
}

#[cfg(feature = "v1")]
const SPEC_V1: Spec = Spec {
    tracks: TRACKS,
    r0: TRACK_R0,
    step: TRACK_STEP,
    pitch: ARC_PITCH,
    cell_on_r: CELL_ON_R,
    cell_off_r: CELL_OFF_R,
    sample_r: SAMPLE_R,
    ecc: ECC,
    codeword: CODEWORD,
    seed: 0x5EA1_C0DE,
};

#[cfg(feature = "v2")]
const SPEC_V2: Spec = Spec {
    tracks: 16,
    r0: 0.18,
    step: 0.040,
    pitch: 0.040,
    cell_on_r: 0.0175,
    cell_off_r: 0.0065,
    sample_r: 0.013,
    ecc: 40,
    codeword: 124,
    seed: 0x2C0D_E5EA,
};

/// Every version compiled in, in the order a reader tries them.
pub const VERSIONS: &[Version] = &[
    #[cfg(feature = "v1")]
    Version::V1,
    #[cfg(feature = "v2")]
    Version::V2,
];

impl Version {
    fn spec(self) -> &'static Spec {
        match self {
            #[cfg(feature = "v1")]
            Version::V1 => &SPEC_V1,
            #[cfg(feature = "v2")]
            Version::V2 => &SPEC_V2,
        }
    }
    /// Number of data tracks.
    pub fn tracks(self) -> usize {
        self.spec().tracks
    }
    /// Codeword length in bytes, data and parity.
    pub fn codeword(self) -> usize {
        self.spec().codeword
    }
    /// Reed-Solomon parity bytes (corrects half as many wrong bytes).
    pub fn ecc(self) -> usize {
        self.spec().ecc
    }
    /// The most payload bytes a code of this version holds.
    pub fn max_payload(self) -> usize {
        self.spec().codeword - self.spec().ecc - 2
    }
    /// Dot radii for a 1 cell and a 0 cell, in units of R.
    pub fn cell_radii(self) -> (f64, f64) {
        (self.spec().cell_on_r, self.spec().cell_off_r)
    }
    /// The smallest compiled-in version that holds `len` payload bytes.
    pub fn fitting(len: usize) -> Option<Version> {
        VERSIONS.iter().copied().find(|v| len <= v.max_payload())
    }
}
/// Cells follow bit order. A smudge is local, so keeping neighbours together
/// confines it to few codeword bytes, which is what Reed-Solomon corrects.
const STRIDE: usize = 1;

/// Kinds of payload. The codec carries any; the apps define the meaning.
pub mod render;

pub const KIND_ADDRESS: u8 = 1; // UTF-8 "name@host"
pub const KIND_PAIR: u8 = 2; // UTF-8 pairing link
pub const KIND_FINGERPRINT: u8 = 3; // up to 36 raw bytes (identity chips)
pub const KIND_VERIFY: u8 = 4; // 60 decimal digits packed into 25 bytes
pub const KIND_PAIR_PACKED: u8 = 5; // pairing: 20 code bytes, then the host (up to 16 bytes)
pub const KIND_PAMP_PAIR: u8 = 6; // PAMP pairing: 32 commitment, 32 PSK, host (1..16 bytes); v2
pub const KIND_PAMP_ADDRESS: u8 = 7; // PAMP address hint: UTF-8 "handle@host"

/// One concentric track: its radius and the angle (degrees, clockwise from
/// +x) of each cell centre.
pub struct Track {
    pub r: f64,
    pub angles: Vec<f64>,
}

/// The v1 layout.
#[cfg(feature = "v1")]
pub fn layout() -> Vec<Track> {
    layout_for(Version::V1)
}

/// The layout of `v`: one [`Track`] per data track, innermost first.
pub fn layout_for(v: Version) -> Vec<Track> {
    layout_of(v.spec())
}

fn layout_of(sp: &Spec) -> Vec<Track> {
    let span = 360.0 - 2.0 * GAP_HALF_DEG;
    (0..sp.tracks)
        .map(|k| {
            let r = sp.r0 + sp.step * k as f64;
            let n = ((span.to_radians() * r) / sp.pitch).floor() as usize;
            let angles = (0..n)
                .map(|i| GAP_HALF_DEG + (i as f64 + 0.5) * span / n as f64)
                .collect();
            Track { r, angles }
        })
        .collect()
}

fn total_cells(sp: &Spec) -> usize {
    layout_of(sp).iter().map(|t| t.angles.len()).sum()
}

// ---- GF(256), polynomial 0x11d ----------------------------------------

struct Gf {
    exp: [u8; 512],
    log: [u8; 256],
}

fn gf() -> Gf {
    let mut exp = [0u8; 512];
    let mut log = [0u8; 256];
    let mut x: u16 = 1;
    for i in 0..255 {
        exp[i] = x as u8;
        log[x as usize] = i as u8;
        x <<= 1;
        if x & 0x100 != 0 {
            x ^= 0x11d;
        }
    }
    for i in 255..512 {
        exp[i] = exp[i - 255];
    }
    Gf { exp, log }
}

impl Gf {
    fn mul(&self, a: u8, b: u8) -> u8 {
        if a == 0 || b == 0 {
            0
        } else {
            self.exp[self.log[a as usize] as usize + self.log[b as usize] as usize]
        }
    }
    fn div(&self, a: u8, b: u8) -> u8 {
        if a == 0 {
            0
        } else {
            self.exp[(self.log[a as usize] as usize + 255 - self.log[b as usize] as usize) % 255]
        }
    }
    fn pow_alpha(&self, e: usize) -> u8 {
        self.exp[e % 255]
    }
}

/// Systematic RS encode: data followed by `ECC` parity bytes.
fn rs_encode(data: &[u8], ecc: usize) -> Vec<u8> {
    let g = gf();
    // generator polynomial, highest degree first
    let mut genpoly = vec![1u8];
    for i in 0..ecc {
        let root = g.pow_alpha(i);
        let mut next = vec![0u8; genpoly.len() + 1];
        for (j, &c) in genpoly.iter().enumerate() {
            next[j] ^= c;
            next[j + 1] ^= g.mul(c, root);
        }
        genpoly = next;
    }
    let mut out = data.to_vec();
    out.extend(std::iter::repeat(0).take(ecc));
    for i in 0..data.len() {
        let coef = out[i];
        if coef != 0 {
            for j in 1..genpoly.len() {
                out[i + j] ^= g.mul(genpoly[j], coef);
            }
        }
    }
    out[..data.len()].copy_from_slice(data);
    out
}

/// Corrects up to ecc/2 wrong bytes in place. Returns false when it cannot.
fn rs_decode(cw: &mut [u8], ecc: usize) -> bool {
    let g = gf();
    let n = cw.len();
    // c[idx] has degree n-1-idx
    let syn: Vec<u8> = (0..ecc)
        .map(|j| {
            let mut s = 0u8;
            for (idx, &c) in cw.iter().enumerate() {
                let deg = n - 1 - idx;
                s ^= g.mul(c, g.pow_alpha(j * deg));
            }
            s
        })
        .collect();
    if syn.iter().all(|&s| s == 0) {
        return true;
    }
    // Berlekamp-Massey, low-order coefficient first
    let mut c = vec![1u8];
    let mut b = vec![1u8];
    let mut l = 0usize;
    let mut m = 1usize;
    let mut bb = 1u8;
    for nn in 0..ecc {
        let mut d = syn[nn];
        for i in 1..=l {
            if i < c.len() {
                d ^= g.mul(c[i], syn[nn - i]);
            }
        }
        if d == 0 {
            m += 1;
        } else {
            let t = c.clone();
            let coef = g.div(d, bb);
            if c.len() < b.len() + m {
                c.resize(b.len() + m, 0);
            }
            for (i, &bv) in b.iter().enumerate() {
                c[i + m] ^= g.mul(coef, bv);
            }
            if 2 * l <= nn {
                l = nn + 1 - l;
                b = t;
                bb = d;
                m = 1;
            } else {
                m += 1;
            }
        }
    }
    while c.len() > 1 && *c.last().unwrap() == 0 {
        c.pop();
    }
    let errs = c.len() - 1;
    if errs == 0 || errs * 2 > ecc {
        return false;
    }
    // Chien: error at degree k when Lambda(alpha^-k) == 0
    let mut locs = Vec::new();
    for k in 0..n {
        let x = g.pow_alpha(255 - (k % 255));
        let mut acc = 0u8;
        let mut xp = 1u8;
        for &coef in &c {
            acc ^= g.mul(coef, xp);
            xp = g.mul(xp, x);
        }
        if acc == 0 {
            locs.push(k);
        }
    }
    if locs.len() != errs {
        return false;
    }
    // Omega(x) = S(x) * Lambda(x) mod x^ecc
    let mut omega = vec![0u8; ecc];
    for (i, &si) in syn.iter().enumerate() {
        for (j, &cj) in c.iter().enumerate() {
            if i + j < ecc {
                omega[i + j] ^= g.mul(si, cj);
            }
        }
    }
    for &k in &locs {
        let xinv = g.pow_alpha(255 - (k % 255));
        let x = g.pow_alpha(k);
        let mut om = 0u8;
        let mut xp = 1u8;
        for &coef in &omega {
            om ^= g.mul(coef, xp);
            xp = g.mul(xp, xinv);
        }
        // formal derivative: odd-degree terms only
        let mut der = 0u8;
        let mut xp2 = 1u8; // xinv^(i-1) for odd i
        for i in (1..c.len()).step_by(2) {
            der ^= g.mul(c[i], xp2);
            xp2 = g.mul(xp2, g.mul(xinv, xinv));
        }
        if der == 0 {
            return false;
        }
        let e = g.mul(x, g.div(om, der));
        cw[n - 1 - k] ^= e;
    }
    // verify
    let mut again = true;
    for j in 0..ecc {
        let mut s = 0u8;
        for (idx, &cv) in cw.iter().enumerate() {
            s ^= g.mul(cv, g.pow_alpha(j * (n - 1 - idx)));
        }
        if s != 0 {
            again = false;
        }
    }
    again
}

// ---- bits <-> cells -----------------------------------------------------

fn mask_stream(n: usize, seed: u32) -> Vec<u8> {
    let mut x: u32 = seed;
    (0..n)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            (x >> 8) as u8
        })
        .collect()
}

/// Encodes `payload` into v1 cell bits, one `Vec<bool>` per track (cell
/// order as in [`layout`]). Errors when the payload is too long.
#[cfg(feature = "v1")]
pub fn encode(kind: u8, payload: &[u8]) -> Result<Vec<Vec<bool>>, String> {
    encode_for(Version::V1, kind, payload)
}

/// Encodes `payload` into cell bits of version `v`, one `Vec<bool>` per
/// track (cell order as in [`layout_for`]). Errors when it is too long.
pub fn encode_for(v: Version, kind: u8, payload: &[u8]) -> Result<Vec<Vec<bool>>, String> {
    let sp = v.spec();
    let max = v.max_payload();
    if payload.len() > max {
        return Err(format!(
            "stillcode: payload is {} bytes, the most a {v:?} Stillcode holds is {max}",
            payload.len()
        ));
    }
    let mut data = vec![0u8; sp.codeword - sp.ecc];
    data[0] = kind;
    data[1] = payload.len() as u8;
    data[2..2 + payload.len()].copy_from_slice(payload);
    let mut cw = rs_encode(&data, sp.ecc);
    for (b, m) in cw.iter_mut().zip(mask_stream(sp.codeword, sp.seed)) {
        *b ^= m;
    }
    let total = total_cells(sp);
    let mut cells = vec![false; total];
    for i in 0..sp.codeword * 8 {
        let bit = (cw[i / 8] >> (7 - i % 8)) & 1 == 1;
        cells[(i * STRIDE) % total] = bit;
    }
    let mut out = Vec::new();
    let mut at = 0;
    for t in layout_of(sp) {
        out.push(cells[at..at + t.angles.len()].to_vec());
        at += t.angles.len();
    }
    Ok(out)
}

/// Reads the payload out of sampled cells (one `Vec<bool>` per track, as
/// [`encode_for`] returns them). The version follows from the cell count.
/// For a renderer or reader that does its own sampling and only wants the
/// error correction and framing.
pub fn decode_cells(rows: &[Vec<bool>]) -> Option<Decoded> {
    let flat: Vec<bool> = rows.iter().flatten().copied().collect();
    VERSIONS.iter().find_map(|&v| {
        cells_to_payload(&flat, v).map(|(kind, payload)| Decoded {
            kind,
            payload,
            version: v,
        })
    })
}

fn cells_to_payload(cells: &[bool], v: Version) -> Option<(u8, Vec<u8>)> {
    let sp = v.spec();
    let total = total_cells(sp);
    if cells.len() != total || total < sp.codeword * 8 {
        return None;
    }
    let mut cw = vec![0u8; sp.codeword];
    for i in 0..sp.codeword * 8 {
        if cells[(i * STRIDE) % total] {
            cw[i / 8] |= 1 << (7 - i % 8);
        }
    }
    for (b, m) in cw.iter_mut().zip(mask_stream(sp.codeword, sp.seed)) {
        *b ^= m;
    }
    if !rs_decode(&mut cw, sp.ecc) {
        return None;
    }
    let len = cw[1] as usize;
    if len > v.max_payload() {
        return None;
    }
    Some((cw[0], cw[2..2 + len].to_vec()))
}

// ---- reading a frame ----------------------------------------------------

pub struct Decoded {
    pub kind: u8,
    pub payload: Vec<u8>,
    /// The layout version the code was read as.
    pub version: Version,
}

struct Img<'a> {
    w: usize,
    h: usize,
    px: &'a [u8],
}

impl Img<'_> {
    fn at(&self, x: f64, y: f64) -> f64 {
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let get = |xx: f64, yy: f64| {
            let xi = (xx.max(0.0) as usize).min(self.w - 1);
            let yi = (yy.max(0.0) as usize).min(self.h - 1);
            self.px[yi * self.w + xi] as f64
        };
        let a = get(x0, y0) * (1.0 - fx) + get(x0 + 1.0, y0) * fx;
        let b = get(x0, y0 + 1.0) * (1.0 - fx) + get(x0 + 1.0, y0 + 1.0) * fx;
        a * (1.0 - fy) + b * fy
    }
}

fn otsu(hist: &[u32; 256]) -> f64 {
    let total: u64 = hist.iter().map(|&v| v as u64).sum();
    let sum: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, &v)| i as f64 * v as f64)
        .sum();
    let (mut wb, mut sb, mut best, mut thr) = (0u64, 0.0f64, 0.0f64, 127.0f64);
    for t in 0..256 {
        wb += hist[t] as u64;
        if wb == 0 {
            continue;
        }
        let wf = total - wb;
        if wf == 0 {
            break;
        }
        sb += t as f64 * hist[t] as f64;
        let (mb, mf) = (sb / wb as f64, (sum - sb) / wf as f64);
        let var = wb as f64 * wf as f64 * (mb - mf) * (mb - mf);
        if var > best {
            best = var;
            thr = t as f64 + 0.5;
        }
    }
    thr
}

/// Where a Stillcode's ring is in a frame, found without reading the cells,
/// so a scanner can aim, zoom and focus on a code it cannot yet decode.
#[derive(Debug, Clone, Copy)]
pub struct Located {
    pub cx: f64,
    pub cy: f64,
    /// radius of the ring's centre line, in pixels
    pub r: f64,
    /// 0..1: how clearly the cells can be made out (1 = it reads)
    pub conf: f64,
}

/// Finds the ring of a Stillcode in a greyscale frame (row-major, w*h bytes),
/// whether or not the code inside can be read. Cheap; frames up to ~1000 px.
pub fn locate(w: usize, h: usize, gray: &[u8]) -> Option<Located> {
    if w < 40 || h < 40 || gray.len() != w * h {
        return None;
    }
    let try_px = |px: &[u8]| -> Option<Located> {
        let img = Img { w, h, px };
        let mut hist = [0u32; 256];
        for &p in px {
            hist[p as usize] += 1;
        }
        let thr = otsu(&hist);
        for fg_dark in [true, false] {
            let found = scan_rings(&img, thr, fg_dark, |cx, cy, t| {
                ring_gap(&img, thr, fg_dark, cx, cy, t)?;
                let (read, conf) = read_at_conf(&img, thr, fg_dark, cx, cy, t);
                Some(Located {
                    cx,
                    cy,
                    r: (t[0][0] * t[1][1] - t[0][1] * t[1][0]).abs().sqrt(),
                    conf: if read.is_some() { 1.0 } else { conf },
                })
            });
            if found.is_some() {
                return found;
            }
        }
        None
    };
    if let Some(l) = try_px(gray) {
        return Some(l);
    }
    // out of focus or washed out: normalise contrast and sharpen
    variants(w, h, gray).find_map(|v| try_px(&v))
}

/// Reads a Stillcode out of a greyscale frame (row-major, w*h bytes).
pub fn decode(w: usize, h: usize, gray: &[u8]) -> Option<Decoded> {
    if w < 40 || h < 40 || gray.len() != w * h {
        return None;
    }
    // Work at a bounded size: a 4K frame is not needed to read a code.
    let (img_w, img_h, owned);
    let px: &[u8] = if w.max(h) > 960 {
        let k = w.max(h) as f64 / 960.0;
        img_w = (w as f64 / k) as usize;
        img_h = (h as f64 / k) as usize;
        let src = Img { w, h, px: gray };
        owned = (0..img_h)
            .flat_map(|y| (0..img_w).map(move |x| (x, y)))
            .map(|(x, y)| src.at((x as f64 + 0.5) * k, (y as f64 + 0.5) * k).round() as u8)
            .collect::<Vec<u8>>();
        &owned
    } else {
        img_w = w;
        img_h = h;
        gray
    };
    let img = Img {
        w: img_w,
        h: img_h,
        px,
    };
    let mut hist = [0u32; 256];
    for &p in px {
        hist[p as usize] += 1;
    }
    let thr = otsu(&hist);
    for fg_dark in [true, false] {
        if let Some(d) = try_polarity(&img, thr, fg_dark) {
            return Some(d);
        }
    }
    // Out of focus, shaken, washed out by glare: normalise the local contrast
    // and sharpen at a few strengths, then try again. Cheap next to the first
    // pass, and only runs when it failed.
    for var in variants(img_w, img_h, px) {
        let simg = Img {
            w: img_w,
            h: img_h,
            px: &var,
        };
        let mut h2 = [0u32; 256];
        for &p in &var {
            h2[p as usize] += 1;
        }
        let t2 = otsu(&h2);
        for fg_dark in [true, false] {
            if let Some(d) = try_polarity(&simg, t2, fg_dark) {
                return Some(d);
            }
        }
    }
    None
}

/// Washed-out or glary frames: subtract the local mean (a big box blur) and
/// stretch what is left so its spread fills the range. Ink and paper that sit a
/// few levels apart become a full-contrast image again.
fn local_norm(w: usize, h: usize, px: &[u8], radius: usize) -> Vec<u8> {
    let mean = unsharp(w, h, px, radius, -1.0); // img - (img - blur) = blur
    let diff: Vec<f32> = px
        .iter()
        .zip(&mean)
        .map(|(&a, &b)| a as f32 - b as f32)
        .collect();
    let n = diff.len() as f32;
    let var = diff.iter().map(|d| d * d).sum::<f32>() / n;
    let g = 80.0 / var.sqrt().max(2.0);
    diff.iter()
        .map(|d| (128.0 + d * g).clamp(0.0, 255.0) as u8)
        .collect()
}

/// Stretch the 1st..99th percentile of the brightness to the full range: a
/// flat, low-contrast frame (fog, glare, a dim screen) regains its spread.
fn stretch(px: &[u8]) -> Vec<u8> {
    let mut hist = [0u32; 256];
    for &p in px {
        hist[p as usize] += 1;
    }
    let n = px.len() as u32;
    let pct = |frac: u32| {
        let (mut acc, mut v) = (0u32, 0usize);
        while v < 255 {
            acc += hist[v];
            if acc * 100 >= n * frac {
                break;
            }
            v += 1;
        }
        v as f32
    };
    let (lo, hi) = (pct(1), pct(99));
    let g = 255.0 / (hi - lo).max(8.0);
    px.iter()
        .map(|&p| ((p as f32 - lo) * g).clamp(0.0, 255.0) as u8)
        .collect()
}

#[derive(Clone, Copy)]
enum Fix {
    /// local contrast normalisation (radius from the frame size)
    Norm,
    /// percentile stretch
    Stretch,
    /// a slight blur: calms the halos and grain of an over-sharpened or noisy frame
    Soften,
    /// plain, so only the sharpening below applies
    Plain,
}

/// The frame variants tried, in order, when the plain read fails: a contrast
/// fix (or none) and then an unsharp mask of the given radius (0 = none).
fn variants(w: usize, h: usize, px: &[u8]) -> impl Iterator<Item = Vec<u8>> + '_ {
    let r = (w.max(h) / 10).max(8);
    let steps: [(Fix, usize); 10] = [
        (Fix::Norm, 0),
        (Fix::Norm, 2),
        (Fix::Stretch, 0),
        (Fix::Soften, 0),
        (Fix::Norm, 4),
        (Fix::Stretch, 3),
        (Fix::Plain, 2),
        (Fix::Plain, 4),
        (Fix::Plain, 7),
        (Fix::Soften, 3),
    ];
    steps.into_iter().map(move |(fix, sharp)| {
        let base = match fix {
            Fix::Norm => local_norm(w, h, px, r),
            Fix::Stretch => stretch(px),
            Fix::Soften => unsharp(w, h, px, 1, -1.0),
            Fix::Plain => px.to_vec(),
        };
        if sharp > 0 {
            unsharp(w, h, &base, sharp, 2.5)
        } else {
            base
        }
    })
}

/// `img + amount * (img - boxblur(img, radius))`, clamped; the box blur is
/// separable and runs on running sums.
fn unsharp(w: usize, h: usize, px: &[u8], radius: usize, amount: f64) -> Vec<u8> {
    let blur_pass = |src: &[f32], horizontal: bool| -> Vec<f32> {
        let mut out = vec![0f32; w * h];
        let (len, lines) = if horizontal { (w, h) } else { (h, w) };
        let idx = |line: usize, i: usize| {
            if horizontal {
                line * w + i
            } else {
                i * w + line
            }
        };
        let r = radius as isize;
        for line in 0..lines {
            for i in 0..len as isize {
                let (a, b) = ((i - r).max(0), (i + r).min(len as isize - 1));
                let mut sum = 0f32;
                for j in a..=b {
                    sum += src[idx(line, j as usize)];
                }
                out[idx(line, i as usize)] = sum / (b - a + 1) as f32;
            }
        }
        out
    };
    let f: Vec<f32> = px.iter().map(|&v| v as f32).collect();
    let blurred = blur_pass(&blur_pass(&f, true), false);
    f.iter()
        .zip(&blurred)
        .map(|(&o, &b)| (o as f64 + amount * (o - b) as f64).clamp(0.0, 255.0) as u8)
        .collect()
}

fn try_polarity(img: &Img, thr: f64, fg_dark: bool) -> Option<Decoded> {
    scan_rings(img, thr, fg_dark, |cx, cy, t| {
        read_at(img, thr, fg_dark, cx, cy, t)
    })
}

/// Finds ring-shaped blobs (circle first, then ellipse) and offers each to
/// `visit` as (centre x, centre y, map from the unit circle to the ring);
/// the first `Some` wins.
fn scan_rings<T>(
    img: &Img,
    thr: f64,
    fg_dark: bool,
    mut visit: impl FnMut(f64, f64, [[f64; 2]; 2]) -> Option<T>,
) -> Option<T> {
    let (w, h) = (img.w, img.h);
    let fg = |p: u8| {
        if fg_dark {
            (p as f64) < thr
        } else {
            (p as f64) >= thr
        }
    };
    let mut label = vec![0u32; w * h];
    let mut next = 1u32;
    let mut stack: Vec<usize> = Vec::new();
    let mut cands: Vec<(usize, Vec<(u32, u32)>)> = Vec::new();
    for start in 0..w * h {
        if label[start] != 0 || !fg(img.px[start]) {
            continue;
        }
        let mut pts: Vec<(u32, u32)> = Vec::new();
        let (mut x0, mut x1, mut y0, mut y1) = (w, 0usize, h, 0usize);
        label[start] = next;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            pts.push((x as u32, y as u32));
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            for dy in -1i32..=1 {
                for dx in -1i32..=1 {
                    let (nx, ny) = (x as i32 + dx, y as i32 + dy);
                    if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
                        continue;
                    }
                    let j = ny as usize * w + nx as usize;
                    if label[j] == 0 && fg(img.px[j]) {
                        label[j] = next;
                        stack.push(j);
                    }
                }
            }
        }
        next += 1;
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        let aspect = bw as f64 / bh as f64;
        let fill = pts.len() as f64 / (bw * bh) as f64;
        if pts.len() >= 150
            && bw >= 30
            && (0.6..=1.7).contains(&aspect)
            && (0.04..=0.55).contains(&fill)
        {
            cands.push((pts.len(), pts));
        }
    }
    // the biggest candidates first: the locator ring is the largest arc
    cands.sort_by_key(|c| std::cmp::Reverse(c.0));
    for (_, pts) in cands.into_iter().take(6) {
        if let Some((cx, cy, r)) = fit_circle(&pts) {
            let dev: f64 = pts
                .iter()
                .map(|&(x, y)| {
                    (((x as f64 - cx).powi(2) + (y as f64 - cy).powi(2)).sqrt() - r).abs()
                })
                .sum::<f64>()
                / pts.len() as f64;
            if r >= 18.0 && r <= (w.max(h) as f64) && dev <= 0.075 * r {
                if let Some(d) = visit(cx, cy, [[r, 0.0], [0.0, r]]) {
                    return Some(d);
                }
            }
        }
        // a tilted view: the ring is an ellipse. Undo the squeeze (an affine
        // map; enough for a hand-held phone) and read through it.
        if let Some((cx, cy, t)) = fit_ellipse(&pts) {
            if let Some(d) = visit(cx, cy, t) {
                return Some(d);
            }
        }
    }
    None
}

/// Fits the ring as an ellipse. Returns its centre and the 2x2 map from the
/// unit circle to the ring's centre line (so a circle gives `r * identity`).
fn fit_ellipse(pts: &[(u32, u32)]) -> Option<(f64, f64, [[f64; 2]; 2])> {
    let step = (pts.len() / 4000).max(1);
    let sel: Vec<(f64, f64)> = pts
        .iter()
        .step_by(step)
        .map(|&(x, y)| (x as f64, y as f64))
        .collect();
    let n = sel.len() as f64;
    let (mx, my) = (
        sel.iter().map(|p| p.0).sum::<f64>() / n,
        sel.iter().map(|p| p.1).sum::<f64>() / n,
    );
    let scale = (sel
        .iter()
        .map(|p| (p.0 - mx).powi(2) + (p.1 - my).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    if scale < 8.0 {
        return None;
    }
    // a x^2 + b xy + c y^2 + d x + e y = 1 on centred, scaled points
    let mut m = [[0.0f64; 5]; 5];
    let mut rhs = [0.0f64; 5];
    for &(px, py) in &sel {
        let (x, y) = ((px - mx) / scale, (py - my) / scale);
        let f = [x * x, x * y, y * y, x, y];
        for i in 0..5 {
            rhs[i] += f[i];
            for j in 0..5 {
                m[i][j] += f[i] * f[j];
            }
        }
    }
    let sol = solve_n(&mut m, &mut rhs)?;
    let (a, b, c, d, e) = (sol[0], sol[1], sol[2], sol[3], sol[4]);
    let det = 4.0 * a * c - b * b;
    if det <= 1e-9 {
        return None;
    }
    // centre: [2a b; b 2c] x0 = -[d e]
    let (x0, y0) = ((-2.0 * c * d + b * e) / det, (b * d - 2.0 * a * e) / det);
    let mm = 1.0 + a * x0 * x0 + b * x0 * y0 + c * y0 * y0;
    if mm <= 1e-9 {
        return None;
    }
    // shape matrix of (p - x0)^T M (p - x0) = 1
    let (p, q, r) = (a / mm, b / (2.0 * mm), c / mm);
    let tr = (p + r) / 2.0;
    let df = ((p - r) / 2.0).powi(2) + q * q;
    let root = df.sqrt();
    let (l1, l2) = (tr + root, tr - root);
    if l2 <= 1e-9 {
        return None;
    }
    let ratio = (l1 / l2).sqrt();
    if ratio > 2.2 {
        return None;
    }
    // eigenvectors of [p q; q r]
    let th = 0.5 * (2.0 * q).atan2(p - r);
    let (ct, st) = (th.cos(), th.sin());
    let (k1, k2) = (1.0 / l1.sqrt(), 1.0 / l2.sqrt());
    // T = V diag(k1, k2) V^T, symmetric, maps the unit circle onto the ellipse
    let t = [
        [k1 * ct * ct + k2 * st * st, (k1 - k2) * ct * st],
        [(k1 - k2) * ct * st, k1 * st * st + k2 * ct * ct],
    ];
    let (cx, cy) = (mx + x0 * scale, my + y0 * scale);
    let t = [
        [t[0][0] * scale, t[0][1] * scale],
        [t[1][0] * scale, t[1][1] * scale],
    ];
    // sanity: points should sit near the unit circle in the mapped space
    let det_t = t[0][0] * t[1][1] - t[0][1] * t[1][0];
    if det_t.abs() < 1e-6 {
        return None;
    }
    let inv = [
        [t[1][1] / det_t, -t[0][1] / det_t],
        [-t[1][0] / det_t, t[0][0] / det_t],
    ];
    let dev: f64 = sel
        .iter()
        .map(|&(x, y)| {
            let (dx, dy) = (x - cx, y - cy);
            let (u, v) = (
                inv[0][0] * dx + inv[0][1] * dy,
                inv[1][0] * dx + inv[1][1] * dy,
            );
            ((u * u + v * v).sqrt() - 1.0).abs()
        })
        .sum::<f64>()
        / n;
    let rad = (det_t.abs()).sqrt();
    if dev > 0.075 || rad < 18.0 || rad > w_max_guard() {
        return None;
    }
    Some((cx, cy, t))
}

fn w_max_guard() -> f64 {
    4000.0
}

fn solve_n<const N: usize>(a: &mut [[f64; N]; N], b: &mut [f64; N]) -> Option<[f64; N]> {
    for i in 0..N {
        let p = (i..N).max_by(|&x, &y| a[x][i].abs().partial_cmp(&a[y][i].abs()).unwrap())?;
        if a[p][i].abs() < 1e-12 {
            return None;
        }
        a.swap(i, p);
        b.swap(i, p);
        for j in i + 1..N {
            let f = a[j][i] / a[i][i];
            for k in i..N {
                a[j][k] -= f * a[i][k];
            }
            b[j] -= f * b[i];
        }
    }
    let mut x = [0.0; N];
    for i in (0..N).rev() {
        let mut s = b[i];
        for j in i + 1..N {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Some(x)
}

/// Least-squares circle through a point set (Kasa fit).
fn fit_circle(pts: &[(u32, u32)]) -> Option<(f64, f64, f64)> {
    let step = (pts.len() / 4000).max(1);
    let n = pts.iter().step_by(step).count() as f64;
    let (mut sx, mut sy, mut sxx, mut syy, mut sxy, mut sxz, mut syz, mut sz) =
        (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for &(x, y) in pts.iter().step_by(step) {
        let (x, y) = (x as f64, y as f64);
        let z = x * x + y * y;
        sx += x;
        sy += y;
        sxx += x * x;
        syy += y * y;
        sxy += x * y;
        sxz += x * z;
        syz += y * z;
        sz += z;
    }
    // solve [sxx sxy sx; sxy syy sy; sx sy n] [A B C]^T = -[sxz syz sz]
    let m = [[sxx, sxy, sx], [sxy, syy, sy], [sx, sy, n]];
    let rhs = [-sxz, -syz, -sz];
    let sol = solve3(m, rhs)?;
    let (cx, cy) = (-sol[0] / 2.0, -sol[1] / 2.0);
    let r2 = cx * cx + cy * cy - sol[2];
    if r2 <= 0.0 {
        return None;
    }
    Some((cx, cy, r2.sqrt()))
}

fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    for i in 0..3 {
        let p = (i..3).max_by(|&x, &y| a[x][i].abs().partial_cmp(&a[y][i].abs()).unwrap())?;
        if a[p][i].abs() < 1e-9 {
            return None;
        }
        a.swap(i, p);
        b.swap(i, p);
        for j in i + 1..3 {
            let f = a[j][i] / a[i][i];
            for k in i..3 {
                a[j][k] -= f * a[i][k];
            }
            b[j] -= f * b[i];
        }
    }
    let mut x = [0.0; 3];
    for i in (0..3).rev() {
        let mut s = b[i];
        for j in i + 1..3 {
            s -= a[i][j] * x[j];
        }
        x[i] = s / a[i][i];
    }
    Some(x)
}

/// Reads the cells with the symbol centred at (cx, cy); `t` maps the unit
/// circle onto the ring's centre line (an ellipse when the view is tilted).
/// Walks the ring's centre line and returns the angle (unit-circle space) of
/// the opening, or None when what is there is not a Stillcode ring.
fn ring_gap(img: &Img, thr: f64, fg_dark: bool, cx: f64, cy: f64, t: [[f64; 2]; 2]) -> Option<f64> {
    let map = |a: f64| {
        let (ux, uy) = (a.cos(), a.sin());
        (
            cx + t[0][0] * ux + t[0][1] * uy,
            cy + t[1][0] * ux + t[1][1] * uy,
        )
    };
    let is_fg = |lum: f64| if fg_dark { lum < thr } else { lum >= thr };
    // the longest foreground run is the ring, so the opening is the middle of
    // what is left (the waves that cross it are short runs and do not matter)
    const STEPS: usize = 720;
    let on: Vec<bool> = (0..STEPS)
        .map(|i| {
            let (x, y) = map(2.0 * PI * i as f64 / STEPS as f64);
            is_fg(img.at(x, y))
        })
        .collect();
    let (mut best_len, mut best_start) = (0usize, 0usize);
    let mut i = 0;
    while i < 2 * STEPS {
        if on[i % STEPS] {
            let st = i;
            while i < 2 * STEPS && on[i % STEPS] && i - st < STEPS {
                i += 1;
            }
            if i - st > best_len {
                best_len = i - st;
                best_start = st;
            }
        } else {
            i += 1;
        }
    }
    let ring_deg = best_len as f64 * 360.0 / STEPS as f64;
    if !(250.0..=320.0).contains(&ring_deg) {
        return None;
    }
    let mid = (best_start as f64 + best_len as f64 / 2.0) * 2.0 * PI / STEPS as f64;
    Some(mid + PI)
}

fn read_at(
    img: &Img,
    thr: f64,
    fg_dark: bool,
    cx: f64,
    cy: f64,
    t: [[f64; 2]; 2],
) -> Option<Decoded> {
    read_at_conf(img, thr, fg_dark, cx, cy, t).0
}

/// Brightness ("ink-ness") of every cell, sampled through the map `t` from a
/// symbol centred at (cx, cy), with the opening at `gap` and the cell order
/// running in direction `dir`.
#[allow(clippy::too_many_arguments)]
fn sample_scores(
    img: &Img,
    fg_dark: bool,
    cx: f64,
    cy: f64,
    t: [[f64; 2]; 2],
    gap: f64,
    dir: f64,
    tracks: &[Track],
    sample_r: f64,
    g: [f64; 3],
) -> Vec<f64> {
    let map = |rho: f64, a: f64, ox: f64, oy: f64| {
        let (ux, uy) = (rho * a.cos() + ox, rho * a.sin() + oy);
        // lens distortion: radial scaling that grows (or shrinks) with distance
        let k = 1.0 + g[2] * (ux * ux + uy * uy);
        let (ux, uy) = (ux * k, uy * k);
        // a projective map: g[0], g[1] are the perspective part (0, 0 = affine)
        let w = (1.0 + g[0] * ux + g[1] * uy).max(0.3);
        (
            cx + (t[0][0] * ux + t[0][1] * uy) / w,
            cy + (t[1][0] * ux + t[1][1] * uy) / w,
        )
    };
    let d = sample_r / RING_R;
    let pts = [(0.0, 0.0), (d, 0.0), (-d, 0.0), (0.0, d), (0.0, -d)];
    let mut score = Vec::with_capacity(tracks.iter().map(|t| t.angles.len()).sum());
    for tr in tracks {
        for &ang in &tr.angles {
            let a = gap + dir * ang.to_radians();
            let rho = tr.r / RING_R;
            let mut s = 0.0;
            for (ox, oy) in pts {
                let (sx, sy) = map(rho, a, ox, oy);
                let lum = img.at(sx, sy);
                s += if fg_dark { 255.0 - lum } else { lum };
            }
            score.push(s / 5.0);
        }
    }
    score
}

/// Splits scores into on/off at their own Otsu threshold.
fn split_cells(score: &[f64]) -> (f64, Vec<bool>) {
    let mut hist = [0u32; 256];
    for &s in score {
        hist[(s.round() as usize).min(255)] += 1;
    }
    let split = otsu(&hist);
    (split, score.iter().map(|&s| s >= split).collect())
}

/// How decisively the cells fall on either side of the split: higher when
/// the sampling grid sits on the cells, lower when it is off them.
fn clarity(score: &[f64]) -> f64 {
    let (split, _) = split_cells(score);
    score.iter().map(|&s| (s - split).abs()).sum::<f64>() / score.len() as f64
}

/// A tilted phone view is a perspective, which the ring's ellipse only
/// approximates, so the sampling grid can sit a little off the cells while
/// every cell still looks crisp. Nudge the centre, the rotation and the
/// shape to maximise how decisive the cells are, and let the error-correcting
/// code judge each improvement.
#[allow(clippy::too_many_arguments)]
fn refine(
    img: &Img,
    fg_dark: bool,
    cx: f64,
    cy: f64,
    t: [[f64; 2]; 2],
    gap: f64,
    dir: f64,
    tracks: &[Track],
    v: Version,
) -> Option<(u8, Vec<u8>)> {
    let r = (t[0][0] * t[1][1] - t[0][1] * t[1][0]).abs().sqrt();
    // dx, dy (in ring radii), rotation (rad), a 2x2 tweak of the map, the two
    // perspective terms, then one lens-distortion term
    let p = [0.0f64; 10];
    let eval = |p: &[f64; 10]| {
        let tt = [
            [
                t[0][0] * (1.0 + p[3]) + t[0][1] * p[5],
                t[0][0] * p[4] + t[0][1] * (1.0 + p[6]),
            ],
            [
                t[1][0] * (1.0 + p[3]) + t[1][1] * p[5],
                t[1][0] * p[4] + t[1][1] * (1.0 + p[6]),
            ],
        ];
        sample_scores(
            img,
            fg_dark,
            cx + p[0] * r,
            cy + p[1] * r,
            tt,
            gap + p[2],
            dir,
            tracks,
            v.spec().sample_r,
            [p[7], p[8], p[9]],
        )
    };
    // The opening's direction, measured from a perspective-skewed ring, can
    // be many degrees out: also scan the rotation coarsely and search from
    // the best of those as well as from the measured one.
    let mut scan = (f64::MIN, 0.0f64);
    for k in -12..=12 {
        let mut q = p;
        q[2] = (k as f64 * 2.0).to_radians();
        let f = clarity(&eval(&q));
        if f > scan.0 {
            scan = (f, q[2]);
        }
    }
    let mut starts = vec![0.0f64];
    if scan.1.abs() > 1.0f64.to_radians() {
        starts.push(scan.1);
    }
    for rot in starts {
        let mut p = [0.0f64; 10];
        p[2] = rot;
        let mut score = eval(&p);
        let mut best = clarity(&score);
        let (_, cells) = split_cells(&score);
        if let Some(hit) = cells_to_payload(&cells, v) {
            return Some(hit);
        }
        let mut steps = [0.04f64; 10];
        steps[2] = 0.02;
        for _round in 0..6 {
            for i in 0..10 {
                for sgn in [1.0, -1.0] {
                    let mut q = p;
                    q[i] += sgn * steps[i];
                    let sc = eval(&q);
                    let f = clarity(&sc);
                    if f > best + 1e-9 {
                        best = f;
                        p = q;
                        score = sc;
                        let (_, cells) = split_cells(&score);
                        if let Some(hit) = cells_to_payload(&cells, v) {
                            return Some(hit);
                        }
                        break;
                    }
                }
            }
            for st in &mut steps {
                *st *= 0.7;
            }
        }
    }
    None
}

/// Like `read_at`, and also how clearly the cells could be made out (0..1):
/// the share whose brightness sits clearly on one side of the on/off split.
/// A scanner shows it as progress while a code is blurry or washed out.
fn read_at_conf(
    img: &Img,
    thr: f64,
    fg_dark: bool,
    cx: f64,
    cy: f64,
    t: [[f64; 2]; 2],
) -> (Option<Decoded>, f64) {
    let Some(gap_angle) = ring_gap(img, thr, fg_dark, cx, cy, t) else {
        return (None, 0.0);
    };
    let mut conf = 0.0f64;
    for &v in VERSIONS {
        let tracks = layout_for(v);
        for mirrored in [false, true] {
            let dir = if mirrored { -1.0 } else { 1.0 };
            let score = sample_scores(
                img,
                fg_dark,
                cx,
                cy,
                t,
                gap_angle,
                dir,
                &tracks,
                v.spec().sample_r,
                [0.0, 0.0, 0.0],
            );
            let (split, _) = split_cells(&score);
            let mut cells: Vec<bool> = score.iter().map(|&s| s >= split).collect();
            if let Some((kind, payload)) = cells_to_payload(&cells, v) {
                return (
                    Some(Decoded {
                        kind,
                        payload,
                        version: v,
                    }),
                    1.0,
                );
            }
            // Soft retry: the cells whose brightness sits closest to the split
            // are the likeliest misreads. Flip the weakest one, then pairs, and
            // let the error-correcting code (which accepts only a valid
            // codeword) judge.
            let mut weak: Vec<usize> = (0..score.len()).collect();
            weak.sort_by(|&a, &b| {
                (score[a] - split)
                    .abs()
                    .partial_cmp(&(score[b] - split).abs())
                    .unwrap()
            });
            let mut hit = None;
            'soft: for (n, &i) in weak.iter().take(20).enumerate() {
                cells[i] = !cells[i];
                if let Some(r) = cells_to_payload(&cells, v) {
                    hit = Some(r);
                    break 'soft;
                }
                for &j in weak.iter().take(n.min(10)) {
                    cells[j] = !cells[j];
                    if let Some(r) = cells_to_payload(&cells, v) {
                        hit = Some(r);
                        break 'soft;
                    }
                    cells[j] = !cells[j];
                }
                cells[i] = !cells[i];
            }
            if let Some((kind, payload)) = hit {
                return (
                    Some(Decoded {
                        kind,
                        payload,
                        version: v,
                    }),
                    1.0,
                );
            }
            // crisp but not reading: the grid may sit slightly off the cells
            if let Some((kind, payload)) =
                refine(img, fg_dark, cx, cy, t, gap_angle, dir, &tracks, v)
            {
                return (
                    Some(Decoded {
                        kind,
                        payload,
                        version: v,
                    }),
                    1.0,
                );
            }
            let (mut on, mut off, mut n_on, mut n_off) = (0.0, 0.0, 0.0, 0.0);
            for (&s, &c) in score.iter().zip(&cells) {
                if c {
                    on += s;
                    n_on += 1.0;
                } else {
                    off += s;
                    n_off += 1.0;
                }
            }
            if n_on > 0.0 && n_off > 0.0 {
                let sep = on / n_on - off / n_off;
                let clear = score
                    .iter()
                    .filter(|&&s| (s - split).abs() > 0.3 * sep)
                    .count() as f64
                    / score.len() as f64;
                // a code with real contrast and mostly decisive cells; the floor
                // keeps noise on a plain ring from looking like progress
                let c = ((clear - 0.5) / 0.4).clamp(0.0, 0.95) * (sep / 40.0).clamp(0.0, 1.0);
                conf = conf.max(c);
            }
        }
    }
    (None, conf)
}

// ---- tests ---------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// Draws a Stillcode to a greyscale image (dark ink on light paper), with
    /// the transform a camera would apply. `rot` degrees, scale in pixels per
    /// R, optional mirror/invert and a little noise.
    fn render(
        v: Version,
        payload: &[u8],
        size: usize,
        rot_deg: f64,
        scale: f64,
        mirror: bool,
        invert: bool,
        noise: f64,
        seed: u32,
    ) -> Vec<u8> {
        render_kind(
            v,
            KIND_ADDRESS,
            payload,
            size,
            rot_deg,
            scale,
            mirror,
            invert,
            noise,
            seed,
        )
    }

    fn render_kind(
        v: Version,
        kind: u8,
        payload: &[u8],
        size: usize,
        rot_deg: f64,
        scale: f64,
        mirror: bool,
        invert: bool,
        noise: f64,
        seed: u32,
    ) -> Vec<u8> {
        let cells = encode_for(v, kind, payload).unwrap();
        let tracks = layout_for(v);
        let (on_r, off_r) = v.cell_radii();
        let ss = 2usize;
        let big = size * ss;
        let mut acc = vec![255.0f32; big * big];
        let (cx, cy) = (big as f64 / 2.0, big as f64 / 2.0);
        let k = scale * ss as f64;
        let rot = rot_deg.to_radians();
        let dot = |x: f64, y: f64, r: f64, acc: &mut Vec<f32>| {
            // x,y in R units relative to the symbol centre, code frame
            let px = x;
            let py = if mirror { -y } else { y };
            let (c, s) = (rot.cos(), rot.sin());
            let (rx, ry) = (px * c - py * s, px * s + py * c);
            let (ix, iy) = (cx + rx * k, cy + ry * k);
            let rr = r * k;
            let (x0, x1) = (
                (ix - rr - 1.0).max(0.0) as usize,
                ((ix + rr + 1.0) as usize).min(big - 1),
            );
            let (y0, y1) = (
                (iy - rr - 1.0).max(0.0) as usize,
                ((iy + rr + 1.0) as usize).min(big - 1),
            );
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    let d =
                        ((xx as f64 + 0.5 - ix).powi(2) + (yy as f64 + 0.5 - iy).powi(2)).sqrt();
                    if d <= rr {
                        acc[yy * big + xx] = 30.0;
                    }
                }
            }
        };
        // centre dot
        dot(0.0, 0.0, DOT_R, &mut acc);
        // ring: many small discs along the arc
        let mut a = GAP_HALF_DEG;
        while a <= 360.0 - GAP_HALF_DEG {
            let rad = a.to_radians();
            dot(
                RING_R * rad.cos(),
                RING_R * rad.sin(),
                RING_W / 2.0,
                &mut acc,
            );
            a += 0.4;
        }
        // cells
        for (t, row) in tracks.iter().zip(&cells) {
            for (&ang, &on) in t.angles.iter().zip(row) {
                let rad = ang.to_radians();
                dot(
                    t.r * rad.cos(),
                    t.r * rad.sin(),
                    if on { on_r } else { off_r },
                    &mut acc,
                );
            }
        }
        // the three waves leaving through the opening
        for (yy, amp) in [(-0.2, 0.06), (0.0, 0.03), (0.2, 0.0)] {
            let mut x = 0.58;
            while x < 1.3 {
                dot(x, yy + amp * ((x - 0.58) * 14.0).sin(), 0.022, &mut acc);
                x += 0.01;
            }
        }
        // downsample, noise, polarity
        let mut st = seed.max(1);
        let mut rnd = move || {
            st ^= st << 13;
            st ^= st >> 17;
            st ^= st << 5;
            (st as f64 / u32::MAX as f64) - 0.5
        };
        let mut out = vec![0u8; size * size];
        for y in 0..size {
            for x in 0..size {
                let mut s = 0.0;
                for dy in 0..ss {
                    for dx in 0..ss {
                        s += acc[(y * ss + dy) * big + x * ss + dx];
                    }
                }
                let mut v = (s / (ss * ss) as f32) as f64 + noise * rnd() * 255.0;
                // paper is a little greyer than white, like a photo
                v = 40.0 + v * 0.8;
                if invert {
                    v = 255.0 - v;
                }
                out[y * size + x] = v.clamp(0.0, 255.0) as u8;
            }
        }
        out
    }

    #[cfg(feature = "v1")]
    #[test]
    fn capacity_is_what_the_docs_say() {
        let t = layout();
        assert_eq!(t.len(), TRACKS);
        assert_eq!(total_cells(&SPEC_V1), 416);
        assert_eq!(DATA_BYTES, 38);
        assert_eq!(MAX_PAYLOAD, 36);
        assert_eq!(Version::V1.max_payload(), MAX_PAYLOAD);
    }

    #[cfg(feature = "v2")]
    #[test]
    fn v2_capacity_is_what_the_docs_say() {
        let v = Version::V2;
        assert_eq!(layout_for(v).len(), 16);
        assert_eq!(total_cells(&SPEC_V2), 997);
        assert!(total_cells(&SPEC_V2) >= v.codeword() * 8);
        assert_eq!((v.codeword(), v.ecc(), v.max_payload()), (124, 40, 82));
        // the innermost v2 track clears the centre dot, the outermost the ring
        let t = layout_for(v);
        assert!(t[0].r - SPEC_V2.cell_on_r > DOT_R);
        assert!(t[15].r + SPEC_V2.cell_on_r < RING_R - RING_W / 2.0);
    }

    #[test]
    fn reed_solomon_corrects_half_the_parity_and_refuses_more() {
        for &v in VERSIONS {
            let (n, ecc) = (v.codeword(), v.ecc());
            let data: Vec<u8> = (0..(n - ecc) as u32).map(|i| (i * 7 + 3) as u8).collect();
            let cw = rs_encode(&data, ecc);
            for pattern in 0..40u32 {
                let mut bad = cw.clone();
                let errs = 1 + (pattern as usize % (ecc / 2));
                let mut hit = std::collections::BTreeSet::new();
                for e in 0..errs {
                    let mut idx = (pattern as usize * 13 + e * 17 + 5) % n;
                    while !hit.insert(idx) {
                        idx = (idx + 1) % n;
                    }
                    bad[idx] ^= 1 + (pattern as u8 * 3 + e as u8) % 250;
                }
                assert!(
                    rs_decode(&mut bad, ecc),
                    "{v:?} pattern {pattern} with {errs} errors"
                );
                assert_eq!(bad, cw, "{v:?} pattern {pattern}");
            }
            // beyond t it may fail or miscorrect; it must not panic
            let mut worse = cw.clone();
            for e in 0..ecc / 2 + 3 {
                worse[(e * 5) % n] ^= 0x55;
            }
            let _ = rs_decode(&mut worse, ecc);
        }
    }

    #[test]
    fn the_cells_round_trip_without_a_camera() {
        let msg = b"kwee26@stillpost.dev";
        for &v in VERSIONS {
            let rows = encode_for(v, KIND_ADDRESS, msg).unwrap();
            let got = decode_cells(&rows).unwrap();
            assert_eq!(got.version, v);
            assert_eq!((got.kind, got.payload.as_slice()), (KIND_ADDRESS, &msg[..]));
        }
    }

    #[test]
    fn too_long_a_payload_is_refused() {
        for &v in VERSIONS {
            let m = v.max_payload();
            assert!(encode_for(v, KIND_ADDRESS, &vec![b'a'; m + 1]).is_err());
            assert!(encode_for(v, KIND_ADDRESS, &vec![b'a'; m]).is_ok());
        }
    }

    #[cfg(all(feature = "v1", feature = "v2"))]
    #[test]
    fn fitting_picks_the_smallest_version() {
        assert_eq!(Version::fitting(36), Some(Version::V1));
        assert_eq!(Version::fitting(37), Some(Version::V2));
        assert_eq!(Version::fitting(82), Some(Version::V2));
        assert_eq!(Version::fitting(83), None);
    }

    /// The cells of one version never form a codeword of the other: the
    /// cell counts differ, and each version has its own mask.
    #[cfg(all(feature = "v1", feature = "v2"))]
    #[test]
    fn versions_do_not_cross_read() {
        for i in 0..64u8 {
            let msg: Vec<u8> = (0..20).map(|j| j ^ i.wrapping_mul(31)).collect();
            let r1: Vec<bool> = encode_for(Version::V1, 1, &msg).unwrap().concat();
            let r2: Vec<bool> = encode_for(Version::V2, 1, &msg).unwrap().concat();
            assert!(cells_to_payload(&r1, Version::V2).is_none());
            assert!(cells_to_payload(&r2, Version::V1).is_none());
            // the same cell count, the wrong mask: v1 bits unmasked as v2 cannot
            // be a valid v2 codeword either (and the reverse with v2's bits)
            let mut as_v2 = vec![false; total_cells(&SPEC_V2)];
            as_v2[..r1.len()].copy_from_slice(&r1);
            assert!(cells_to_payload(&as_v2, Version::V2).is_none());
            assert!(cells_to_payload(&r2[..r1.len()], Version::V1).is_none());
        }
    }

    #[test]
    fn a_clean_frame_reads() {
        let msg = b"kwee26@stillpost.dev";
        for &v in VERSIONS {
            let img = render(v, msg, 420, 0.0, 170.0, false, false, 0.0, 1);
            let got = decode(420, 420, &img).expect("clean frame");
            assert_eq!(got.version, v);
            assert_eq!((got.kind, got.payload.as_slice()), (KIND_ADDRESS, &msg[..]));
        }
    }

    #[cfg(feature = "v1")]
    #[test]
    fn it_reads_rotated_scaled_noisy_inverted_and_mirrored_frames() {
        let msg = b"someone.longer@relay.example.org";
        for (i, &(rot, scale, mirror, invert, noise)) in [
            (37.0, 150.0, false, false, 0.04),
            (180.0, 120.0, false, false, 0.05),
            (-95.0, 110.0, false, false, 0.06),
            (12.0, 140.0, true, false, 0.04),
            (250.0, 130.0, false, true, 0.04),
            (301.0, 100.0, true, true, 0.05),
        ]
        .iter()
        .enumerate()
        {
            let size = (scale * 2.6) as usize;
            let img = render(
                Version::V1,
                msg,
                size,
                rot,
                scale,
                mirror,
                invert,
                noise,
                7 + i as u32,
            );
            let got = decode(size, size, &img).unwrap_or_else(|| {
                panic!("case {i}: rot {rot} scale {scale} mirror {mirror} invert {invert}")
            });
            assert_eq!(got.payload, msg, "case {i}");
        }
    }

    /// The PAMP large pairing payload at its longest: 32 + 32 + 16 bytes.
    #[cfg(feature = "v2")]
    #[test]
    fn v2_reads_a_full_pamp_pairing_payload_in_hard_frames() {
        let mut msg = Vec::new();
        msg.extend((0..32u8).map(|i| i.wrapping_mul(37) ^ 0xa5));
        msg.extend((0..32u8).map(|i| i.wrapping_mul(91) ^ 0x3c));
        msg.extend_from_slice(b"relay.example.io");
        assert_eq!(msg.len(), 80);
        for (i, &(rot, scale, mirror, invert, noise)) in [
            (37.0, 170.0, false, false, 0.03),
            (180.0, 150.0, false, false, 0.04),
            (-95.0, 140.0, true, false, 0.04),
            (250.0, 160.0, false, true, 0.03),
            (301.0, 130.0, true, true, 0.04),
        ]
        .iter()
        .enumerate()
        {
            let size = (scale * 2.6) as usize;
            let cells = encode_for(Version::V2, KIND_PAMP_PAIR, &msg).unwrap();
            assert_eq!(decode_cells(&cells).unwrap().payload, msg);
            let img = render_kind(
                Version::V2,
                KIND_PAMP_PAIR,
                &msg,
                size,
                rot,
                scale,
                mirror,
                invert,
                noise,
                11 + i as u32,
            );
            let got = decode(size, size, &img).unwrap_or_else(|| {
                panic!("v2 case {i}: rot {rot} scale {scale} mirror {mirror} invert {invert}")
            });
            assert_eq!(
                (got.version, got.kind),
                (Version::V2, KIND_PAMP_PAIR),
                "case {i}"
            );
            assert_eq!(got.payload, msg, "case {i}");
        }
    }

    #[test]
    fn it_does_not_read_something_that_is_not_a_seal_code() {
        // a photo-like gradient with a ring but wrong cells must fail cleanly
        let size = 400;
        let mut img = vec![200u8; size * size];
        for y in 0..size {
            for x in 0..size {
                let d = (((x as f64 - 200.0).powi(2) + (y as f64 - 200.0).powi(2)).sqrt() - 150.0)
                    .abs();
                if d < 8.0 {
                    img[y * size + x] = 30;
                }
            }
        }
        assert!(decode(size, size, &img).is_none());
        assert!(decode(size, size, &vec![128u8; size * size]).is_none());
    }
    #[cfg(feature = "v1")]
    #[test]
    fn it_survives_a_smudge_and_a_small_frame() {
        let msg = b"kwee26@stillpost.dev";
        // small: 62 px per R means the whole code is about 130 px wide
        let size = 170;
        let mut img = render(Version::V1, msg, size, 20.0, 62.0, false, false, 0.03, 3);
        // a glare/smudge patch wipes out a block of cells (a few codeword bytes)
        for y in 72..84 {
            for x in 62..88 {
                img[y * size + x] = 215;
            }
        }
        let got = decode(size, size, &img).expect("small smudged frame");
        assert_eq!(got.payload, msg);
    }

    /// v2 needs about 1.5 times v1's pixels per cell; 64 px per R (a code
    /// about 130 px wide) must still read with noise and a mirror.
    #[cfg(feature = "v2")]
    #[test]
    fn v2_reads_a_small_frame() {
        let msg: Vec<u8> = (0..80u8).map(|i| i.wrapping_mul(53) ^ 0x5a).collect();
        let size = 170;
        for seed in 0..4u32 {
            let rot = 17.0 + seed as f64 * 83.0;
            let img = render(
                Version::V2,
                &msg,
                size,
                rot,
                64.0,
                seed % 2 == 1,
                false,
                0.04,
                200 + seed,
            );
            let got = decode(size, size, &img).expect("small v2 frame");
            assert_eq!(got.payload, msg, "seed {seed}");
        }
    }

    /// Cell patterns every implementation must reproduce (see `SPEC.md`).
    fn check_vectors(v: Version, text: &str) {
        let mut seen = 0;
        for line in text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        {
            let mut f = line.split_whitespace();
            let kind: u8 = f.next().unwrap().parse().unwrap();
            let payload = f.next().unwrap();
            let expect: Vec<&str> = f.collect();
            let bytes: Vec<u8> = (0..payload.len() / 2)
                .map(|i| u8::from_str_radix(&payload[i * 2..i * 2 + 2], 16).unwrap())
                .collect();
            let rows = encode_for(v, kind, &bytes).unwrap();
            let got: Vec<String> = rows
                .iter()
                .map(|r| r.iter().map(|&b| if b { '1' } else { '0' }).collect())
                .collect();
            assert_eq!(got, expect, "{v:?} vector for kind {kind}");
            let back = decode_cells(&rows).unwrap();
            assert_eq!((back.version, back.kind, back.payload), (v, kind, bytes));
            seen += 1;
        }
        assert!(seen >= 3);
    }

    #[cfg(feature = "v1")]
    #[test]
    fn the_published_vectors_hold() {
        check_vectors(Version::V1, include_str!("../vectors/v1.txt"));
    }

    #[cfg(feature = "v2")]
    #[test]
    fn the_published_v2_vectors_hold() {
        check_vectors(Version::V2, include_str!("../vectors/v2.txt"));
    }
}
