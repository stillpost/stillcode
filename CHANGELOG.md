# Changelog

## 0.1.1

- Kind 5: the pairing link packed (20 code bytes + host up to 16 bytes), because the full `host|code` text (51 bytes for a 32-character code) does not fit in 36.

## 0.1.0

- First version: layout, encoder, Reed-Solomon (RS(52,38) over GF(256)), camera-frame decoder (rotation, scale, mirror, inversion, noise, local smudges; no perspective correction), `decode_cells`, published vectors.
