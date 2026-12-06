//! Deterministic Zobrist keys.
//!
//! Keys are generated at first use from a fixed seed, so they are stable across
//! runs and platforms. They are used for transposition tables, repetition
//! detection and opening lookup. A 64-bit hash collision is theoretically
//! possible; opening names are additionally looked up by move sequence where
//! it matters.

use crate::types::{CastlingRights, Color, PieceKind};
use std::sync::OnceLock;

pub struct Zobrist {
    pub piece: [[u64; 64]; 12],
    pub side: u64,
    pub castle_bit: [u64; 4],
    pub castle: [u64; 16],
    pub ep_file: [u64; 8],
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn build() -> Zobrist {
    let mut seed = 0xC1E0_9A7A_5EED_2026u64;
    let mut table = Zobrist {
        piece: [[0; 64]; 12],
        side: 0,
        castle_bit: [0; 4],
        castle: [0; 16],
        ep_file: [0; 8],
    };
    for color in [Color::White, Color::Black] {
        for kind in PieceKind::ALL {
            for sq in 0..64 {
                table.piece[color.index() * 6 + kind.index()][sq] = splitmix64(&mut seed);
            }
        }
    }
    table.side = splitmix64(&mut seed);
    for bit in &mut table.castle_bit {
        *bit = splitmix64(&mut seed);
    }
    table.castle[0] = 0;
    for mask in 1u8..16 {
        let mut key = 0;
        for (bit, key_bit) in table.castle_bit.iter().enumerate() {
            if mask & (1 << bit) != 0 {
                key ^= *key_bit;
            }
        }
        table.castle[mask as usize] = key;
    }
    for key in &mut table.ep_file {
        *key = splitmix64(&mut seed);
    }
    table
}

pub fn table() -> &'static Zobrist {
    static TABLE: OnceLock<Zobrist> = OnceLock::new();
    TABLE.get_or_init(build)
}

#[inline]
pub fn piece_key(color: Color, kind: PieceKind, sq: usize) -> u64 {
    table().piece[color.index() * 6 + kind.index()][sq]
}

#[inline]
pub fn side_key() -> u64 {
    table().side
}

#[inline]
pub fn castle_key(rights: CastlingRights) -> u64 {
    table().castle[rights.bits() as usize]
}

#[inline]
pub fn ep_key(file: u8) -> u64 {
    table().ep_file[file as usize]
}
