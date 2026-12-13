//! Prints a vector file:
//! `cargo run --example vectors > vectors/v1.txt` and
//! `cargo run --example vectors -- v2 > vectors/v2.txt`.
use stillcode::{encode_for, Version};

fn main() {
    let v2 = std::env::args().nth(1).as_deref() == Some("v2");
    let (version, name) = if v2 {
        (Version::V2, "v2")
    } else {
        (Version::V1, "v1")
    };
    let pamp_pair: Vec<u8> = (0..32u8)
        .map(|i| i.wrapping_mul(37) ^ 0xa5)
        .chain((0..32u8).map(|i| i.wrapping_mul(91) ^ 0x3c))
        .chain(*b"relay.example.io")
        .collect();
    let mut cases: Vec<(u8, Vec<u8>)> = vec![
        (1, b"kwee26@stillpost.dev".to_vec()),
        (2, b"stillpost.dev|K7QM-92XD".to_vec()),
        (5, b"0123456789abcdefghijstillpost.dev".to_vec()),
        (3, vec![0x5a, 0x3d, 0x7a, 0x1e, 0x2e, 0x7a, 0x68, 0xa3]),
        (
            4,
            vec![
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01,
            ],
        ),
    ];
    if v2 {
        cases.push((6, pamp_pair));
        cases.push((7, b"kwee26@pamp.example".to_vec()));
    }
    println!("# Stillcode {name} vectors: <kind> <payload hex> <one 0/1 string per track>");
    for (kind, payload) in cases {
        let rows = encode_for(version, kind, &payload).unwrap();
        let hex: String = payload.iter().map(|b| format!("{b:02x}")).collect();
        let tracks: Vec<String> = rows
            .iter()
            .map(|r| r.iter().map(|&b| if b { '1' } else { '0' }).collect())
            .collect();
        println!("{kind} {hex} {}", tracks.join(" "));
    }
}
