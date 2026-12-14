# Changelog

## 0.3.0

- `stillcode::render`: a terminal renderer. `rasterize` draws the whole
  symbol into a bitmap (the ring with its round-capped opening, the
  centre dot, every cell at its on/off radius, the three waves);
  `Raster::half_blocks` prints it as Unicode half-blocks two pixel rows
  per character line, and `Raster::ascii` the same grid in plain ASCII
  (`#`, `'`, `.`, space) for terminals and logs that are not
  Unicode-clean. `Raster::gray` returns the bitmap as a greyscale
  frame, and the drawn code reads back through the crate's own decoder
  with the payload it was drawn from — that round trip is a test.
  `examples/ascii.rs` prints either layout from the command line.

## 0.2.0

- Layout v2: sixteen tracks at a pitch of 0.040 R, 997 cells, a 124-byte codeword (84 data, 40 parity; corrects 20 wrong bytes), up to 82 payload bytes. It carries PAMP's large pairing code. It needs about 1.5 times the pixels per R of v1.
- Cargo features `v1` and `v2`, both on by default. Each layout has its own mask, and a layout that is not compiled in is never read.
- `Version`, `VERSIONS`, `encode_for` and `layout_for`; `Decoded` gains `version`. `encode`, `layout` and the root constants stay v1 and need the `v1` feature.
- Kinds 6 (PAMP pairing, v2 only) and 7 (PAMP address hint).
- v1 output is unchanged; `vectors/v1.txt` still holds, and `vectors/v2.txt` is new.

## 0.1.9

- Refinement now also corrects perspective (two projective terms), lens distortion (one radial term) and rotation, which a coarse scan of the opening's direction seeds. Found on real phone photos of a screen: a sharp close-up showed 70% cell clarity yet failed because the opening's direction was several degrees out. Those photos now read.

## 0.1.8

- Alignment refinement: a tilted phone view is a perspective that the ring's ellipse only approximates, so the sampling grid could sit slightly off the cells while every cell still looked crisp (high `conf`, no read). When the cells look crisp but do not decode, the decoder now nudges the centre, rotation and shape to maximise how decisive the cells are and lets the error-correcting code judge each improvement. Tilts up to about 30% read, up from about 15%.
- `conf` measures how crisp the cells are, not whether the grid is aligned: it can be high on a frame that does not read.

## 0.1.7

- Soft retry: when the cells do not form a valid codeword, the weakest cells (brightness nearest the on/off split) are flipped singly and in pairs and the error-correcting code judges each try. Only a valid codeword is ever accepted.

## 0.1.6

- More retry variants for hard frames: percentile contrast stretch, a slight soften for over-sharpened or noisy frames, and sharpening after each contrast fix.

## 0.1.5

- Washed-out and glary frames: when a plain read fails, the decoder and `locate()` normalise local contrast (subtract the local mean, stretch the spread) before sharpening, so ink and paper a few percent apart still read.
- `locate()` is blur-tolerant (same retry variants as `decode()`).
- `Located::conf` (0..1): how clearly the cells can be made out, for showing read progress on a code that does not decode yet.

## 0.1.4

- `locate()`: finds a code's ring (centre and radius) without reading the cells, so a scanner can aim, zoom, focus on and upscale a code it cannot yet decode.

## 0.1.3

- Blur-tolerant: when a frame fails to decode, the decoder retries on unsharp-masked copies (three radii). Reads out-of-focus codes up to a blur of about 1.5% of the code's diameter, up from about 1%.

## 0.1.2

- Decoder reads tilted views: the ring is fitted as an ellipse and the cells are sampled through the matching affine map, so a code held at an angle to the camera (about 10% foreshortening and more) decodes. Previously only a face-on view did.

## 0.1.1

- Kind 5: the pairing link packed (20 code bytes + host up to 16 bytes), because the full `host|code` text (51 bytes for a 32-character code) does not fit in 36.

## 0.1.0

- First version: layout, encoder, Reed-Solomon (RS(52,38) over GF(256)), camera-frame decoder (rotation, scale, mirror, inversion, noise, local smudges; no perspective correction), `decode_cells`, published vectors.
