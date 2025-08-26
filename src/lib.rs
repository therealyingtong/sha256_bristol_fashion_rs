mod bristol;
mod utils;

#[cfg(test)]
use crate::bristol::Circuit;
#[cfg(test)]
use crate::utils::*;

#[cfg(test)]
fn sha256_circuit_inner(circuit: Circuit, message: &[u8], expected_output: String) {
    use bitvec::{
        order::{Lsb0, Msb0},
        view::BitView,
    };

    // Initialisation vector
    let iv = {
        let iv = [
            0x6a09e667u32,
            0xbb67ae85u32,
            0x3c6ef372u32,
            0xa54ff53au32,
            0x510e527fu32,
            0x9b05688cu32,
            0x1f83d9abu32,
            0x5be0cd19u32,
        ];

        iv.view_bits::<Lsb0>()
            .iter()
            .by_vals()
            .collect::<Vec<bool>>()
    };

    let message_bitstring = message
        .view_bits::<Msb0>()
        .iter()
        .by_vals()
        .collect::<Vec<bool>>();

    let mut state = iv;
    for chunk in pad_and_chunk_input(&message_bitstring).iter() {
        let inputs = vec![chunk.to_vec(), state.clone()];
        state = circuit.eval(inputs)[0].to_vec();
    }
    let output = {
        use sha2::Digest;
        let digest: Vec<_> = sha2::Sha256::digest(message).into_iter().collect();
        let digest = digest
            .view_bits::<Lsb0>()
            .iter()
            .by_vals()
            .collect::<Vec<bool>>();

        assert_eq!(digest, hex_to_bits_le(&expected_output));
        digest
    };

    let mut reordered_output = [false; 256];
    for i in 0..8 {
        for j in 0..4 {
            for k in 0..8 {
                reordered_output[i * 32 + j * 8 + k] = state[i * 32 + 8 * (3 - j) + k];
            }
        }
    }

    assert_eq!(reordered_output.to_vec(), output);
}

#[test]
fn eval_sha256_circuit() {
    use crate::bristol::read;
    use std::fs::File;
    use std::io::BufReader;

    // Circuit from https://github.com/n-for-1-auth/circuits/blob/cab09737ee7a76ead1cefa43860c949e8d7b16df/sha256/sha-256-multiblock-aligned.txt
    let f = File::open("src/sha-256-multiblock-aligned.txt").unwrap();
    let f = BufReader::new(f);
    let circuit = read(f).unwrap();

    let a_str = ["a"; 1000000].join("").to_string();
    let hexstring = hex_to_bytes_be("de188941a3375d3a8a061e67576e926d");
    let hexstring2 = hex_to_bytes_be("de188941a3375d3a8a061e67576e926dc71a7fa3f0cceb97452b4d3227965f9ea8cc75076d9fb9c5417aa5cb30fc22198b34982dbb629e");
    let messages: Vec<(&[u8], &str)> = vec![
        (
            "".as_bytes(),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
        ),
        (
            "abc".as_bytes(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        ),
        (
            "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq".as_bytes(),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu".as_bytes(),
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
        ),
        (
            &a_str.as_bytes(),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        ),
        (
            &hexstring,
            "067c531269735ca7f541fdaca8f0dc76305d3cada140f89372a410fe5eff6e4d"
        ),
        (
            &hexstring2,
            "038051e9c324393bd1ca1978dd0952c2aa3742ca4f1bd5cd4611cea83892d382"
        )
    ];

    for (message, hash) in messages.into_iter() {
        sha256_circuit_inner(circuit.clone(), message, hash.to_string());
    }
}
