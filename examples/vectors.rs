//! Prints the vector file: `cargo run --example vectors > vectors/v1.txt`.
fn main() {
    println!("# Stillcode v1 vectors: <kind> <payload hex> <one 0/1 string per track>");
    let cases: [(u8, &[u8]); 5] = [
        (1, b"kwee26@stillpost.dev"),
        (2, b"stillpost.dev|K7QM-92XD"),
        (5, b"0123456789abcdefghijstillpost.dev"),
        (3, &[0x5a, 0x3d, 0x7a, 0x1e, 0x2e, 0x7a, 0x68, 0xa3]),
        (
            4,
            &[
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab,
                0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01,
            ],
        ),
    ];
    for (kind, payload) in cases {
        let rows = stillcode::encode(kind, payload).unwrap();
        let hex: String = payload.iter().map(|b| format!("{b:02x}")).collect();
        let tracks: Vec<String> = rows
            .iter()
            .map(|r| r.iter().map(|&b| if b { '1' } else { '0' }).collect())
            .collect();
        println!("{kind} {hex} {}", tracks.join(" "));
    }
}
