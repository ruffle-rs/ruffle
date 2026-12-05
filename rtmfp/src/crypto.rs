//! The cryptography profile of RFC 7425 section 4: AES-128 in CBC mode with a
//! zero IV, HMAC-SHA256 key derivation, and Diffie-Hellman over MODP group 2.

use crate::util::{checksum, put_u32};
use aes::Aes128;
use aes::cipher::generic_array::GenericArray;
use aes::cipher::{BlockDecrypt, BlockEncrypt, KeyInit};
use num_bigint::BigUint;
use sha2::{Digest, Sha256};

/// The default session key, used until the session keys are derived.
pub const DEFAULT_KEY: [u8; 16] = *b"Adobe Systems 02";

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }

    let mut inner = Sha256::new();
    inner.update(block.map(|byte| byte ^ 0x36));
    inner.update(message);
    let inner = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(block.map(|byte| byte ^ 0x5c));
    outer.update(inner);
    outer.finalize().into()
}

/// Encrypts whole blocks in place.
fn cbc_encrypt(key: &[u8; 16], data: &mut [u8]) {
    let cipher = Aes128::new(GenericArray::from_slice(key));
    let mut previous = [0u8; 16];
    for block in data.as_chunks_mut::<16>().0 {
        for (byte, chained) in block.iter_mut().zip(previous) {
            *byte ^= chained;
        }
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
        previous = *block;
    }
}

/// Decrypts whole blocks in place.
fn cbc_decrypt(key: &[u8; 16], data: &mut [u8]) {
    let cipher = Aes128::new(GenericArray::from_slice(key));
    let mut previous = [0u8; 16];
    for block in data.as_chunks_mut::<16>().0 {
        let encrypted = *block;
        cipher.decrypt_block(GenericArray::from_mut_slice(block));
        for (byte, chained) in block.iter_mut().zip(previous) {
            *byte ^= chained;
        }
        previous = encrypted;
    }
}

/// Turns a plain packet into a datagram for the session the far end knows
/// as `session_id`: padding, checksum, encryption, and the scrambled id.
pub fn seal(key: &[u8; 16], session_id: u32, packet: &[u8]) -> Vec<u8> {
    let mut plain = Vec::with_capacity(packet.len() + 18);
    plain.extend_from_slice(&[0, 0]);
    plain.extend_from_slice(packet);
    while plain.len() % 16 != 0 {
        plain.push(0xff);
    }
    let sum = checksum(&plain[2..]);
    plain[..2].copy_from_slice(&sum.to_be_bytes());
    cbc_encrypt(key, &mut plain);

    let first = u32::from_be_bytes(plain[0..4].try_into().unwrap());
    let second = u32::from_be_bytes(plain[4..8].try_into().unwrap());
    let mut datagram = Vec::with_capacity(plain.len() + 4);
    put_u32(&mut datagram, session_id ^ first ^ second);
    datagram.extend_from_slice(&plain);
    datagram
}

/// The session id a datagram is addressed to (zero during startup).
pub fn session_id(datagram: &[u8]) -> Option<u32> {
    if datagram.len() < 12 {
        return None;
    }
    let word = |at: usize| u32::from_be_bytes(datagram[at..at + 4].try_into().unwrap());
    Some(word(0) ^ word(4) ^ word(8))
}

/// Decrypts a datagram and checks it, returning the plain packet (with any
/// padding still at its end).
pub fn open(key: &[u8; 16], datagram: &[u8]) -> Option<Vec<u8>> {
    let encrypted = datagram.get(4..)?;
    if encrypted.is_empty() || encrypted.len() % 16 != 0 {
        return None;
    }
    let mut plain = encrypted.to_vec();
    cbc_decrypt(key, &mut plain);
    let sum = u16::from_be_bytes([plain[0], plain[1]]);
    if checksum(&plain[2..]) != sum {
        return None;
    }
    plain.drain(..2);
    Some(plain)
}

/// The 1024-bit prime of MODP group 2 (RFC 7296, appendix B.2).
const GROUP_2_PRIME: &str = "\
FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74\
020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F1437\
4FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED\
EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE65381FFFFFFFFFFFFFFFF";

/// A Diffie-Hellman key pair in group 2.
pub struct DhKey {
    private: BigUint,
    /// The public key, as 128 big-endian bytes.
    pub public: Vec<u8>,
}

impl DhKey {
    /// Makes a key pair from 128 random bytes.
    pub fn new(random: &[u8; 128]) -> Self {
        let prime = BigUint::parse_bytes(GROUP_2_PRIME.as_bytes(), 16).unwrap();
        let private = BigUint::from_bytes_be(random) % &prime;
        let public = BigUint::from(2u8).modpow(&private, &prime).to_bytes_be();
        let mut padded = vec![0; 128 - public.len()];
        padded.extend_from_slice(&public);
        Self {
            private,
            public: padded,
        }
    }

    /// The shared secret with the far end's public key, big-endian with no
    /// leading zero bytes. `None` if that key is not acceptable.
    pub fn shared_secret(&self, far_public: &[u8]) -> Option<Vec<u8>> {
        let prime = BigUint::parse_bytes(GROUP_2_PRIME.as_bytes(), 16).unwrap();
        let far = BigUint::from_bytes_be(far_public);
        let margin = BigUint::from(1u32 << 24);
        if far < margin || far > &prime - &margin {
            return None;
        }
        Some(far.modpow(&self.private, &prime).to_bytes_be())
    }
}

/// The two packet keys of a session, from the shared secret and the two
/// keying components (RFC 7425 section 4.6.3). Returns (encrypt, decrypt)
/// for the end that sent `near`.
pub fn session_keys(secret: &[u8], near: &[u8], far: &[u8]) -> ([u8; 16], [u8; 16]) {
    let encrypt = hmac_sha256(secret, &hmac_sha256(far, near));
    let decrypt = hmac_sha256(secret, &hmac_sha256(near, far));
    (
        encrypt[..16].try_into().unwrap(),
        decrypt[..16].try_into().unwrap(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::util::hex;

    #[test]
    fn hmac_matches_rfc_4231() {
        // Test case 2 of RFC 4231.
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(
            hex(&mac),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn seal_then_open() {
        let key = *b"0123456789abcdef";
        for len in [1usize, 13, 14, 15, 30, 200] {
            let packet: Vec<u8> = (0..len).map(|i| i as u8).collect();
            let datagram = seal(&key, 0x1234_5678, &packet);
            assert_eq!(session_id(&datagram), Some(0x1234_5678));
            let opened = open(&key, &datagram).unwrap();
            assert_eq!(&opened[..len], &packet[..]);
            assert!(opened[len..].iter().all(|&byte| byte == 0xff));
            assert!(open(&DEFAULT_KEY, &datagram).is_none());
        }
    }

    #[test]
    fn both_ends_agree() {
        let a = DhKey::new(&[7; 128]);
        let b = DhKey::new(&[9; 128]);
        let secret = a.shared_secret(&b.public).unwrap();
        assert_eq!(Some(&secret), b.shared_secret(&a.public).as_ref());

        let (a_encrypt, a_decrypt) = session_keys(&secret, b"near", b"far");
        let (b_encrypt, b_decrypt) = session_keys(&secret, b"far", b"near");
        assert_eq!(a_encrypt, b_decrypt);
        assert_eq!(a_decrypt, b_encrypt);
    }
}
