use bitvec::{order::Msb0, view::BitView};

/// Pad a message given as bits (LSB-first per byte) and split into 512-bit SHA-256 blocks.
///
/// Input:
///   `bits`: message bits, where the first element is the least-significant bit of the first byte.
/// Output:
///   Vec of blocks, each block as [bool; 512].
pub fn pad_and_chunk_input(bits: &[bool]) -> Vec<[bool; 512]> {
    let bit_len = bits.len() as u128;
    assert!(
        bit_len <= u64::MAX as u128,
        "Message too long for SHA-256 (length field overflow)"
    );

    // 1) Copy and append the single '1' bit
    let mut padded = bits.to_vec();
    padded.push(true);

    // 2) Append '0' bits until (len + 64) ≡ 448 (mod 512)
    while ((padded.len() + 64) % 512) != 0 {
        padded.push(false);
    }

    // 3) Append the original length as a 64-bit big-endian integer
    let bit_len = bit_len as u64;
    bit_len
        .view_bits::<Msb0>()
        .iter()
        .for_each(|bit| padded.push(*bit));

    // 4) Chunk into 512-bit blocks
    let mut out = Vec::with_capacity(padded.len() / 512);
    for chunk in padded.chunks(512) {
        let mut block = [false; 512];
        block.copy_from_slice(chunk);
        out.push(block);
    }

    out
}

pub fn hex_to_bits_le(hex: &str) -> Vec<bool> {
    if hex.len() % 2 != 0 {
        panic!("Hex string must have an even length");
    }

    let mut bits = Vec::with_capacity(hex.len() * 4);

    for i in (0..hex.len()).step_by(2) {
        let byte_str = &hex[i..i + 2];
        let byte = u8::from_str_radix(byte_str, 16).unwrap();

        // Push bits LSB-first
        for j in 0..8 {
            bits.push(((byte >> j) & 1) != 0);
        }
    }

    bits
}

pub fn hex_to_bytes_be(hex: &str) -> Vec<u8> {
    let mut bytes = Vec::new();
    for i in (0..hex.len()).step_by(2) {
        let byte_str = &hex[i..i + 2];
        let byte = u8::from_str_radix(byte_str, 16).unwrap();
        bytes.push(byte);
    }
    // bytes.reverse();
    bytes
}
