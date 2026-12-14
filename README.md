# Stillcode

A scannable circular code in the shape of the [Stillpost](https://stillpost.dev)
mark: a ring that opens to the right, a dot at its centre, tracks of dots
between them, and three lines leaving through the gap.

It carries short texts (an address, a pairing link, a safety code) the way a
QR code does, but it is its own symbology. A phone's stock QR reader will not
read it; anything built on this crate or on [`SPEC.md`](SPEC.md) will.

* **Two layouts.** v1: ten tracks, 36 payload bytes, corrects 7 wrong bytes.
  v2: sixteen tracks, 82 payload bytes, corrects 20 wrong bytes; it needs a
  larger drawing. The Cargo features `v1` and `v2` (both on by default)
  choose which are compiled in; the two never read as each other.
* **Reads** rotated, scaled, mirrored (front cameras), inverted, noisy and
  partly smudged, tilted frames from a plain greyscale image. No
  calibration.
* **Terminal rendering.** `stillcode::render` rasterizes the full symbol —
  ring, opening, centre dot, cells, waves — and prints it as Unicode
  half-blocks (`▀ ▄ █`, two pixel rows per line, so it comes out round)
  or as a plain-ASCII fallback. The bitmap also feeds straight back into
  `decode`: a drawn code reads with its own payload. Try it:
  `cargo run --example ascii -- kwee26@stillpost.dev`.
* **Zero dependencies**, no `unsafe`, no I/O. The crate still draws
  nothing on its own screens; the renderer is one more thing you can
  ignore.

```rust
use stillcode::{encode_for, layout_for, Version, KIND_ADDRESS};

// Drawing: pick the smallest layout that fits, then one row of bits per
// track, cell angles from the layout. `v.cell_radii()` gives the dot sizes.
let msg = b"kwee26@stillpost.dev";
let v = Version::fitting(msg.len()).unwrap();
let rows = encode_for(v, KIND_ADDRESS, msg).unwrap();
let tracks = layout_for(v); // radius and cell angles per track
assert_eq!(rows.len(), tracks.len());

// Reading: a greyscale frame, row-major. Every compiled-in layout is tried.
// let hit = stillcode::decode(width, height, &gray); // Some(Decoded { kind, payload, version })
```

The geometry, coding and payload kinds are in [`SPEC.md`](SPEC.md). Stillcode
is not part of the Stillpost wire protocol and adds no secrecy or
authentication: it is an encoding, exactly like a QR code.

Licensed under the Apache License 2.0.
