# Stillcode

A scannable circular code in the shape of the [Stillpost](https://stillpost.dev)
mark: a ring that opens to the right, a dot at its centre, ten tracks of dots
between them, and three lines leaving through the gap.

It carries short texts (an address, a pairing link, a safety code) the way a
QR code does, but it is its own symbology. A phone's stock QR reader will not
read it; anything built on this crate or on [`SPEC.md`](SPEC.md) will.

* **36 payload bytes**, Reed-Solomon corrected (up to 7 wrong bytes).
* **Reads** rotated, scaled, mirrored (front cameras), inverted, noisy and
  partly smudged frames from a plain greyscale image. No calibration. Roughly
  frontal view assumed (no perspective correction in v1).
* **Zero dependencies**, no `unsafe`, no I/O. The crate draws nothing: you get
  the cell layout and bits, and draw them however your UI draws.

```rust
use stillcode::{encode, layout, KIND_ADDRESS};

// Drawing: one row of bits per track, cell angles from the layout.
let rows = encode(KIND_ADDRESS, b"kwee26@stillpost.dev").unwrap();
let tracks = layout(); // radius and cell angles per track
assert_eq!(rows.len(), tracks.len());

// Reading: a greyscale frame, row-major.
// let hit = stillcode::decode(width, height, &gray); // Some(Decoded { kind, payload })
```

The geometry, coding and payload kinds are in [`SPEC.md`](SPEC.md). Stillcode
is not part of the Stillpost wire protocol and adds no secrecy or
authentication: it is an encoding, exactly like a QR code.

Licensed under the Apache License 2.0.
