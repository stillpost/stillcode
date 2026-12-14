//! A terminal renderer: the symbol drawn as text, half-blocks first.
//!
//! The crate itself "draws nothing" by design — [`encode`] gives a
//! renderer the cells. This module is that renderer, for terminals: it
//! rasterizes the geometry of `SPEC.md` (the locator ring with its
//! opening, the centre dot, the cells, the three decorative waves) into
//! a square bitmap and prints it two pixel rows per character, which
//! matches a terminal cell's 1:2 shape, so the code looks round.
//!
//! - [`Raster::half_blocks`] uses the Unicode half-blocks `▀ ▄ █`, one
//!   character per two pixel rows.
//! - [`Raster::ascii`] uses only ASCII (`#`, `'`, `.`, space) on the
//!   same grid, for terminals and logs that are not Unicode-clean.
//!
//! The bitmap is honest input for the decoder too: it is the geometry
//! the reader expects, so a rasterized code feeds straight back into
//! [`crate::decode`] and comes out with the payload it was drawn from.

use crate::{encode_for, layout_for, Track, Version};

/// How far the canvas reaches, in symbol radii: the waves leave through
/// the opening and run out to 1.3, so the canvas is 1.35 half-width to
/// keep them whole.
const EXTENT: f64 = 1.35;

/// A rasterized symbol: one bit per pixel, `true` = ink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raster {
    px: Vec<Vec<bool>>,
}

impl Raster {
    /// The bitmap's side in pixels.
    pub fn size(&self) -> usize {
        self.px.len()
    }

    /// One row of the bitmap.
    pub fn row(&self, y: usize) -> &[bool] {
        &self.px[y]
    }

    /// The symbol as Unicode half-blocks, two pixel rows per character
    /// line. A terminal cell is about twice as tall as it is wide, so
    /// the drawing comes out round.
    pub fn half_blocks(&self) -> String {
        let mut out = String::new();
        let n = self.px.len();
        let mut y = 0;
        while y + 1 < n {
            for x in 0..n {
                let top = self.px[y][x];
                let bottom = self.px[y + 1][x];
                out.push(match (top, bottom) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                });
            }
            out.push('\n');
            y += 2;
        }
        // An odd tail row renders as half of a character line.
        if y < n {
            for x in 0..n {
                out.push(if self.px[y][x] { '▀' } else { ' ' });
            }
            out.push('\n');
        }
        out
    }

    /// The same grid in plain ASCII: `#` where both rows are ink, `'`
    /// top only, `.` bottom only, space elsewhere. For terminals and
    /// logs that are not Unicode-clean.
    pub fn ascii(&self) -> String {
        let mut out = String::new();
        let n = self.px.len();
        let mut y = 0;
        while y + 1 < n {
            for x in 0..n {
                let top = self.px[y][x];
                let bottom = self.px[y + 1][x];
                out.push(match (top, bottom) {
                    (true, true) => '#',
                    (true, false) => '\'',
                    (false, true) => '.',
                    (false, false) => ' ',
                });
            }
            out.push('\n');
            y += 2;
        }
        if y < n {
            for x in 0..n {
                out.push(if self.px[y][x] { '\'' } else { ' ' });
            }
            out.push('\n');
        }
        out
    }

    /// The bitmap as a greyscale frame for [`crate::decode`]: ink 0,
    /// paper 255. A drawn code reads back with its own payload.
    pub fn gray(&self) -> Vec<u8> {
        self.px
            .iter()
            .flat_map(|row| row.iter().map(|&ink| if ink { 0 } else { 255 }))
            .collect()
    }
}

/// Rasterizes a code at `px_per_r` pixels per symbol radius. Every part
/// of `SPEC.md`'s geometry is drawn: the locator ring (annulus, open
/// ±30° around +x, round caps), the centre dot, each cell as a dot of
/// its on/off radius, and the three waves leaving through the opening.
pub fn render_for(v: Version, kind: u8, payload: &[u8], px_per_r: usize) -> Result<Raster, String> {
    let rows = encode_for(v, kind, payload)?;
    Ok(rasterize(v, &rows, px_per_r))
}

/// The v1 layout at `px_per_r` (needs the `v1` feature).
#[cfg(feature = "v1")]
pub fn render(kind: u8, payload: &[u8], px_per_r: usize) -> Result<Raster, String> {
    render_for(Version::V1, kind, payload, px_per_r)
}

/// Rasterizes already-encoded cell rows (one bool string per track,
/// innermost first, as [`crate::encode_for`] returns them).
pub fn rasterize(v: Version, rows: &[Vec<bool>], px_per_r: usize) -> Raster {
    let tracks: Vec<Track> = layout_for(v);
    let side = (2.0 * EXTENT * px_per_r as f64).round() as usize;
    let half = side as f64 / 2.0;
    // Pixel (i, j): x right, y down, as SPEC.md draws.
    let xy = |i: usize, j: usize| -> (f64, f64) {
        (
            (i as f64 + 0.5 - half) / px_per_r as f64,
            (j as f64 + 0.5 - half) / px_per_r as f64,
        )
    };
    let (on_r, off_r) = v.cell_radii();
    let mut px = vec![vec![false; side]; side];
    for j in 0..side {
        for i in 0..side {
            let (x, y) = xy(i, j);
            let d = (x * x + y * y).sqrt();
            let mut ink = false;
            // Centre dot.
            if d <= crate::DOT_R {
                ink = true;
            }
            // Locator ring: annulus around RING_R, open over +-30 deg
            // around +x, with round caps at the arc ends.
            if (d - crate::RING_R).abs() <= crate::RING_W / 2.0 {
                let a = y.atan2(x).to_degrees();
                let a = if a < 0.0 { a + 360.0 } else { a };
                let gap = crate::GAP_HALF_DEG;
                if (gap..=360.0 - gap).contains(&a) {
                    ink = true;
                } else {
                    // Round caps: circles at the two arc endpoints.
                    for cap_a in [gap, 360.0 - gap] {
                        let rad = cap_a.to_radians();
                        let (cx, cy) = (crate::RING_R * rad.cos(), crate::RING_R * rad.sin());
                        let dc = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
                        if dc <= crate::RING_W / 2.0 {
                            ink = true;
                        }
                    }
                }
            }
            // Cells: one dot per cell, the radius saying the bit.
            if !ink {
                for (k, track) in tracks.iter().enumerate() {
                    if d < track.r - on_r {
                        continue; // inside this track's ring: no cell here
                    }
                    if d > track.r + on_r {
                        if k + 1 < tracks.len() && d < tracks[k + 1].r - on_r {
                            break; // between tracks: no cell
                        }
                        continue;
                    }
                    let a = y.atan2(x).to_degrees();
                    let a = if a < 0.0 { a + 360.0 } else { a };
                    let span = 360.0 - 2.0 * crate::GAP_HALF_DEG;
                    let n = track.angles.len();
                    // Nearest cell centre's angle.
                    let idx = ((a - crate::GAP_HALF_DEG) / (span / n as f64)).floor();
                    let centre = crate::GAP_HALF_DEG + (idx + 0.5) * span / n as f64;
                    let rad = centre.to_radians();
                    let (cx, cy) = (track.r * rad.cos(), track.r * rad.sin());
                    let dc = ((x - cx) * (x - cx) + (y - cy) * (y - cy)).sqrt();
                    let on = rows[k].get(idx as usize).copied().unwrap_or(false);
                    if dc <= if on { on_r } else { off_r } {
                        ink = true;
                    }
                    break; // at most one track can hold this pixel
                }
            }
            // Three waves leaving through the opening, as SPEC.md draws
            // them: sines of the given amplitudes from x = 0.58 out.
            if !ink && x >= 0.58 {
                for (yy, amp) in [(-0.2, 0.06), (0.0, 0.03), (0.2, 0.0)] {
                    let wy = yy + amp * ((x - 0.58) * 14.0).sin();
                    if (y - wy).abs() <= 0.022 * 1.4 {
                        ink = true;
                    }
                }
            }
            px[j][i] = ink;
        }
    }
    Raster { px }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode, encode, Version};

    fn show(v: Version, kind: u8, payload: &[u8]) -> Raster {
        let rows = encode_for(v, kind, payload).unwrap();
        rasterize(v, &rows, 22)
    }

    /// A raster big enough for the decoder's cell sampling (the clean
    /// frames it is tested against run at ~170 px/R).
    fn scannable(v: Version, kind: u8, payload: &[u8]) -> Raster {
        let rows = encode_for(v, kind, payload).unwrap();
        rasterize(v, &rows, 150)
    }

    #[test]
    fn a_drawn_code_reads_back_with_its_own_payload() {
        for (v, kind, payload) in [
            (
                Version::V1,
                crate::KIND_ADDRESS,
                b"kwee26@stillpost.dev".as_slice(),
            ),
            (
                Version::V1,
                crate::KIND_VERIFY,
                &[
                    0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89,
                    0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01,
                ],
            ),
        ] {
            let r = scannable(v, kind, payload);
            let d = decode(r.size(), r.size(), &r.gray()).expect("the drawing decodes");
            assert_eq!(d.kind, kind);
            assert_eq!(d.payload, payload);
            assert_eq!(d.version, v);
        }
    }

    #[test]
    fn v2_draws_and_reads_back() {
        let payload: Vec<u8> = (0..32u8)
            .map(|i| i.wrapping_mul(37) ^ 0xa5)
            .chain((0..32u8).map(|i| i.wrapping_mul(91) ^ 0x3c))
            .chain(*b"relay.example.io")
            .collect();
        let rows = encode_for(Version::V2, crate::KIND_PAMP_PAIR, &payload).unwrap();
        let r = rasterize(Version::V2, &rows, 180);
        let d = decode(r.size(), r.size(), &r.gray()).expect("the drawing decodes");
        assert_eq!(d.kind, crate::KIND_PAMP_PAIR);
        assert_eq!(d.payload, payload);
    }

    #[test]
    fn renderers_agree_on_the_grid() {
        let r = show(Version::V1, crate::KIND_ADDRESS, b"a@b.co");
        let half = r.half_blocks();
        let ascii = r.ascii();
        // Same number of character lines, same width, and the ink sits
        // in the same columns.
        let h: Vec<&str> = half.lines().collect();
        let a: Vec<&str> = ascii.lines().collect();
        assert_eq!(h.len(), a.len());
        assert!(h.len() >= 20, "a v1 code at 22 px/r is about 30 lines");
        for (h, a) in h.iter().zip(a.iter()) {
            assert_eq!(h.chars().count(), a.chars().count());
            for (hc, ac) in h.chars().zip(a.chars()) {
                let ink_h = matches!(hc, '█' | '▀' | '▄');
                let ink_a = matches!(ac, '#' | '\'' | '.');
                assert_eq!(ink_h, ink_a, "the two renderers ink the same cells");
            }
        }
        // Half-blocks use the Unicode set; ASCII stays ASCII.
        assert!(half.contains('▀') || half.contains('▄') || half.contains('█'));
        assert!(ascii.is_ascii());
    }

    #[test]
    fn the_geometry_is_round_and_open() {
        let r = show(Version::V1, crate::KIND_ADDRESS, b"a@b.co");
        let n = r.size();
        let mid = n / 2;
        // The opening is at +x. Dead centre is where the middle wave
        // passes, and the flat wave runs at y = 0.2, so probe 22 degrees
        // in from either side of the gap: clear of every wave, and no
        // ring ink there. (Negative coordinates must not saturate a
        // usize cast, so the offsets are computed as floats first.)
        // show() rasterizes at 22 px/R.
        let open = |deg: f64| {
            let rad = deg.to_radians();
            let x = mid as f64 + crate::RING_R * rad.cos() * 22.0;
            let y = mid as f64 + crate::RING_R * rad.sin() * 22.0;
            let at = |v: f64| v.round().clamp(0.0, (n - 1) as f64) as usize;
            (at(x), at(y))
        };
        for deg in [22.0, 338.0] {
            let (i, j) = open(deg);
            assert!(!r.px[j][i], "the ring is open at {deg} degrees");
        }
        let (i, j) = open(180.0);
        assert!(r.px[j][i], "the ring is closed at -x");
        // The centre dot.
        assert!(r.px[mid][mid], "the centre dot is inked");
        // The waves leave through the opening: ink beyond the ring at
        // y near the centre line, x past the ring.
        let wave_i = ((1.1 / EXTENT) * n as f64) as usize;
        let mut wave_ink = false;
        for dy in 0..3 {
            if r.px[mid + dy][wave_i] {
                wave_ink = true;
            }
        }
        assert!(wave_ink, "a wave passes x = 1.1R");
    }

    #[test]
    fn default_and_for_agree() {
        let rows = encode(crate::KIND_ADDRESS, b"a@b.co").unwrap();
        let v = crate::Version::fitting(b"a@b.co".len() + 2).unwrap();
        let a = rasterize(v, &rows, 10);
        let b = render_for(v, crate::KIND_ADDRESS, b"a@b.co", 10).unwrap();
        assert_eq!(a, b);
    }
}
