# Stillcode (specification)

**Status:** v1. A standalone symbology: not part of the SPT wire protocol
(SPT/1, SPT/1.1); it touches no relay, envelope or manifest, and a client that
never draws or reads a Stillcode is a complete SPT client. The reference codec
is this crate (`src/lib.rs`); `vectors/v1.txt` and `vectors/v2.txt` hold
cell patterns every implementation must reproduce.

There are two layouts. **v1** has ten tracks and carries up to 36 payload
bytes. **v2** has sixteen tracks and carries up to 82; it exists for PAMP's
large pairing code. Both share the ring, the centre dot, the opening and the
waves, so they look alike. A writer SHOULD use the smallest layout that holds
the payload. The sections below describe v1; the v2 section lists what
differs.

A Stillcode is a scannable circular code in the shape of the Stillpost mark.
It carries the same short texts a QR code would (an address, a device-pairing
link, a safety code). A QR remains available everywhere as the alternative;
clients SHOULD offer both ("Show QR instead") and MUST fall back to a QR when
a text does not fit.

## Geometry

Units are the symbol radius R; the centre is the origin; angles run clockwise
from +x as drawn on screen (y down).

| Part | Definition |
|---|---|
| Locator ring | centre line r = 0.93, width 0.095, round caps, open over +-30 degrees around +x |
| Centre dot | r = 0.10 |
| Data tracks | 10 tracks, r = 0.22 + 0.062 k (k = 0..9) |
| Cells | per track `floor(300 deg in radians * r / 0.062)` cells, evenly spaced over 30..330 degrees, centres at `30 + (i + 0.5) * 300 / n` degrees |
| Cell | bit 1 = dot of radius 0.027, bit 0 = dot of radius 0.010 |
| Waves | three lines leaving through the opening (decoration; ignored when reading) |

The opening is the orientation mark; the ring is what a camera finds. Total
capacity is 416 cells (52 bytes).

## Coding

* Codeword: 52 bytes = 38 data bytes + 14 Reed-Solomon parity bytes over
  GF(256), primitive polynomial 0x11d, generator roots alpha^0 .. alpha^13
  (corrects up to 7 wrong bytes).
* Data bytes: `kind`, `len`, then `len` payload bytes (at most 36), zero padded.
* The codeword is XORed with a fixed byte stream: xorshift32, seed
  `0x5EA1C0DE`, shifts 13/17/5, each output byte is bits 8..15 of the state.
* Bit i of the codeword (MSB first) is cell i, tracks in order, cells in order
  within a track.

## Layout v2

Everything not listed here is as in v1.

| Part | v2 |
|---|---|
| Data tracks | 16 tracks, r = 0.18 + 0.040 k (k = 0..15) |
| Cells | per track `floor(300 deg in radians * r / 0.040)`, placed as in v1; 997 in total |
| Cell | bit 1 = dot of radius 0.0175, bit 0 = dot of radius 0.0065 |
| Codeword | 124 bytes = 84 data bytes + 40 parity bytes, generator roots alpha^0 .. alpha^39 (corrects up to 20 wrong bytes) |
| Data bytes | `kind`, `len`, then at most 82 payload bytes |
| Mask | as v1 with seed `0x2C0DE5EA` |
| Sampling | mean luminance within 0.013 R of each cell centre |

The first 992 cells carry the codeword; the last 5 are 0.

A v2 code needs about 1.5 times the pixels per R of a v1 code: in synthetic
frames v1 reads from about 40 px per R and v2 from about 60 px per R. A
client SHOULD draw a v2 code at least 1.5 times as large as it draws v1.

**Telling the versions apart.** A reader tries each layout it supports. The
two layouts have different cell counts and different masks, so the cells of
one never form a valid codeword of the other (the vector tests check this).
An implementation MAY support only one layout; it then ignores the other.
In this crate the Cargo features `v1` and `v2` (both on by default) select
the layouts compiled in.

## Kinds

| kind | Payload | Reads as |
|---|---|---|
| 1 | UTF-8 `name@host` | `stillpost://name@host` |
| 2 | UTF-8 `host\|code` (long form; use kind 5 when the code is 32 characters and the host fits) | `stillpost://pair?host=<host>&code=<code>` (the Stillpost device-pairing link) |
| 3 | up to 36 raw bytes | identity chip (a fingerprint prefix); display only |
| 5 | 20 bytes (the pairing code: 32 Crockford base32 characters `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, 5 bits each), then the UTF-8 host, at most 16 bytes | `stillpost://pair?host=<host>&code=<code as eight groups of four, dash-separated>` |
| 4 | 60 decimal digits as a 25-byte big-endian integer | `stillpost:verify:<60 digits>` (the safety code) |
| 6 | PAMP pairing: 32-byte commitment, 32-byte pre-shared key, then the UTF-8 relay host (1 to 16 bytes); 65 to 80 bytes, so v2 only | a PAMP large pairing code (see the PAMP core draft); a secret |
| 7 | UTF-8 `handle@host` | a PAMP address hint, resolved through the PAMP locator |

Kinds are shared by both layouts. Kinds 1 to 5 belong to the Stillpost
Protocol 1.x line; kinds 6 and 7 belong to PAMP.

A reader that sees an unknown kind MUST ignore the code.

## Reading

A conforming reader needs a greyscale frame and nothing else: find the largest
ring-like component (either polarity), fit a circle, take the longest run of
ring along its centre line as the ring arc (the opening is opposite its
middle), sample each cell as the mean luminance within 0.02 R of its centre
(0.013 R in v2),
split on and off by Otsu, undo the mask, and run Reed-Solomon. Readers SHOULD
retry mirrored (front cameras). When the cells look crisp but do not
decode, this crate also refines the fit for tilt, perspective and lens
distortion before giving up.

## Not a security feature

A Stillcode is an encoding, exactly like a QR code: it adds no secrecy and no
authentication. A scanned address or pairing link is the same untrusted input
as a typed one, and a safety-code scan is compared digit for digit with the
locally computed code. Identity chips (kind 3) are a visual aid only and MUST
NOT be trusted as proof of identity.
