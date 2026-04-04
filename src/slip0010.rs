// SLIP-0010 Ed25519 hardened-only derivation.
// Reference: https://github.com/satoshilabs/slips/blob/master/slip-0010.md
//
// Replaces the `slip10` crate which transitively pulls in
// curve25519-dalek 3.2.0 (CVE-2024-58262 timing side-channel).
use hmac::{Hmac, Mac};
use sha2::Sha512;
use zeroize::Zeroize;

type HmacSha512 = Hmac<Sha512>;

const HARDENED_BIT: u32 = 0x8000_0000;

pub struct ExtendedKey {
    pub key: [u8; 32],
    pub chain_code: [u8; 32],
}

impl Drop for ExtendedKey {
    fn drop(&mut self) {
        self.key.zeroize();
        self.chain_code.zeroize();
    }
}

pub fn master_key_ed25519(seed: &[u8]) -> ExtendedKey {
    let mut mac =
        HmacSha512::new_from_slice(b"ed25519 seed").expect("HMAC accepts any key length");
    mac.update(seed);
    let result = mac.finalize().into_bytes();
    let mut ek = ExtendedKey {
        key: [0u8; 32],
        chain_code: [0u8; 32],
    };
    ek.key.copy_from_slice(&result[..32]);
    ek.chain_code.copy_from_slice(&result[32..]);
    ek
}

pub fn derive_hardened(parent: &ExtendedKey, index: u32) -> ExtendedKey {
    assert!(
        index & HARDENED_BIT != 0,
        "SLIP-0010 Ed25519 only supports hardened derivation"
    );
    let mut mac =
        HmacSha512::new_from_slice(&parent.chain_code).expect("HMAC accepts any key length");
    mac.update(&[0x00]);
    mac.update(&parent.key);
    mac.update(&index.to_be_bytes());
    let result = mac.finalize().into_bytes();
    let mut ek = ExtendedKey {
        key: [0u8; 32],
        chain_code: [0u8; 32],
    };
    ek.key.copy_from_slice(&result[..32]);
    ek.chain_code.copy_from_slice(&result[32..]);
    ek
}

/// Derive key at `m / indices[0]' / indices[1]' / ...`.
/// All indices are automatically treated as hardened.
pub fn derive_path(seed: &[u8], indices: &[u32]) -> ExtendedKey {
    let mut current = master_key_ed25519(seed);
    for &idx in indices {
        let hardened_idx = idx | HARDENED_BIT;
        let child = derive_hardened(&current, hardened_idx);
        current.key.zeroize();
        current.chain_code.zeroize();
        current = child;
    }
    current
}
