# Changelog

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
