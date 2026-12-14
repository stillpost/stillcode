//! Prints a Stillcode as terminal text, half-blocks first, then the
//! ASCII fallback:
//!
//! ```sh
//! cargo run --example ascii                          # a v1 address
//! cargo run --example ascii -- kwee26@stillpost.dev   # your own
//! cargo run --example ascii -- --v2 [host]           # a PAMP large
//!                                                     # pairing code
//! ```
use stillcode::render::{rasterize, Raster};
use stillcode::{encode_for, Version, KIND_ADDRESS, KIND_PAMP_PAIR};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let v2 = args.iter().any(|a| a == "--v2");
    let text = args.iter().find(|a| !a.starts_with("--")).cloned();
    let r: Raster = if v2 {
        // A PAMP large pairing code (kind 6): commitment, PSK, host.
        let host = text.unwrap_or_else(|| "relay.example.io".into());
        let payload: Vec<u8> = (0..32u8)
            .map(|i| i.wrapping_mul(37) ^ 0xa5)
            .chain((0..32u8).map(|i| i.wrapping_mul(91) ^ 0x3c))
            .chain(host.into_bytes())
            .collect();
        let rows = encode_for(Version::V2, KIND_PAMP_PAIR, &payload).unwrap();
        rasterize(Version::V2, &rows, 30)
    } else {
        let payload = text
            .unwrap_or_else(|| "kwee26@stillpost.dev".into())
            .into_bytes();
        let v = Version::fitting(payload.len() + 2).unwrap();
        let rows = encode_for(v, KIND_ADDRESS, &payload).unwrap();
        rasterize(v, &rows, 22)
    };
    println!("{}", r.half_blocks());
    println!("{}", r.ascii());
}
