# Security

## Status

Stillcode is a standalone circular code. It has **not** had an
independent review. Treat it as early software for evaluation.

## Reporting a vulnerability

Please do not open a public issue. Use GitHub's **private vulnerability
reporting** on this repository (Security tab → Report a vulnerability).

Include a description, the version or commit you tested against, and
steps to reproduce. You will get an acknowledgement within 7 days. We ask
for 90 days before public disclosure and will credit you unless you
prefer not to be named.

## What is in scope

- The codec: encoding, decoding, error correction, and tolerance to
  rotation, mirror and inversion.
- The specification in `SPEC.md`: ambiguities an attacker could exploit.

## Out of scope

- Side channels against specific hardware.
- Misuse of the code to carry secrets it was not designed to protect.
