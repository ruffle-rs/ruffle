//! The cryptography profile of RFC 7425 section 4: AES-128 in CBC mode with a
//! zero IV, HMAC-SHA256 key derivation, and Diffie-Hellman over MODP group 2.

use crate::util::checksum;
use aes::Aes128;
use aes::cipher::block_padding::NoPadding;
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, InnerIvInit, KeyInit};
use hmac::{Hmac, Mac};
use num_bigint::BigUint;
use sha2::{Digest, Sha256};
use std::sync::LazyLock;

/// The default session key, used until the session keys are derived.
pub const DEFAULT_KEY: [u8; 16] = *b"Adobe Systems 02";

/// The default key, expanded once.
pub(crate) static DEFAULT_PACKET_KEY: LazyLock<PacketKey> =
    LazyLock::new(|| PacketKey::new(&DEFAULT_KEY));

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("HMAC takes a key of any size");
    mac.update(message);
    mac.finalize().into_bytes().into()
}

/// A packet key with its AES key schedule worked out, to use for many
/// packets. Packets are AES-128 in CBC mode with a zero IV.
#[derive(Clone)]
pub struct PacketKey {
    cipher: Aes128,
}

impl PacketKey {
    pub fn new(key: &[u8; 16]) -> Self {
        Self {
            cipher: Aes128::new(key.into()),
        }
    }

    /// Turns a plain packet into a datagram for the session the far end
    /// knows as `session_id`: padding, checksum, encryption, and the
    /// scrambled id.
    pub fn seal(&self, session_id: u32, packet: &[u8]) -> Vec<u8> {
        let mut datagram = Vec::with_capacity(packet.len() + 22);
        datagram.extend_from_slice(&[0; 6]);
        datagram.extend_from_slice(packet);
        while (datagram.len() - 4) % 16 != 0 {
            datagram.push(0xff);
        }
        let sum = checksum(&datagram[6..]);
        datagram[4..6].copy_from_slice(&sum.to_be_bytes());
        let len = datagram.len() - 4;
        cbc::Encryptor::<Aes128>::inner_iv_init(self.cipher.clone(), &[0; 16].into())
            .encrypt_padded_mut::<NoPadding>(&mut datagram[4..], len)
            .expect("the packet is padded to whole blocks");

        let word = |at: usize| u32::from_be_bytes(datagram[at..at + 4].try_into().unwrap());
        let scrambled = session_id ^ word(4) ^ word(8);
        datagram[..4].copy_from_slice(&scrambled.to_be_bytes());
        datagram
    }

    /// Decrypts a datagram and checks it, returning the plain packet (with
    /// any padding still at its end).
    pub fn open(&self, datagram: &[u8]) -> Option<Vec<u8>> {
        let mut buffer = Vec::new();
        self.open_into(datagram, &mut buffer)?;
        buffer.drain(..2);
        Some(buffer)
    }

    /// Like [`PacketKey::open`], decrypting into `buffer`, whose memory can
    /// then serve the next datagram. Returns the plain packet within it.
    pub fn open_into<'a>(&self, datagram: &[u8], buffer: &'a mut Vec<u8>) -> Option<&'a [u8]> {
        let encrypted = datagram.get(4..)?;
        if encrypted.is_empty() || encrypted.len() % 16 != 0 {
            return None;
        }
        buffer.clear();
        buffer.extend_from_slice(encrypted);
        cbc::Decryptor::<Aes128>::inner_iv_init(self.cipher.clone(), &[0; 16].into())
            .decrypt_padded_mut::<NoPadding>(buffer)
            .ok()?;
        let sum = u16::from_be_bytes([buffer[0], buffer[1]]);
        if checksum(&buffer[2..]) != sum {
            return None;
        }
        Some(&buffer[2..])
    }
}

/// Seals a packet under a key given as bytes. See [`PacketKey::seal`].
pub fn seal(key: &[u8; 16], session_id: u32, packet: &[u8]) -> Vec<u8> {
    PacketKey::new(key).seal(session_id, packet)
}

/// The session id a datagram is addressed to (zero during startup).
pub fn session_id(datagram: &[u8]) -> Option<u32> {
    if datagram.len() < 12 {
        return None;
    }
    let word = |at: usize| u32::from_be_bytes(datagram[at..at + 4].try_into().unwrap());
    Some(word(0) ^ word(4) ^ word(8))
}

/// Opens a datagram under a key given as bytes. See [`PacketKey::open`].
pub fn open(key: &[u8; 16], datagram: &[u8]) -> Option<Vec<u8>> {
    PacketKey::new(key).open(datagram)
}

/// The 1024-bit prime of MODP group 2 (RFC 7296, appendix B.2).
const GROUP_2_PRIME: &str = "\
FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74\
020BBEA63B139B22514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F1437\
4FE1356D6D51C245E485B576625E7EC6F44C42E9A637ED6B0BFF5CB6F406B7ED\
EE386BFB5A899FA5AE9F24117C4B1FE649286651ECE65381FFFFFFFFFFFFFFFF";

/// A Diffie-Hellman key pair in group 2.
static GROUP_2: LazyLock<BigUint> = LazyLock::new(|| {
    BigUint::parse_bytes(GROUP_2_PRIME.as_bytes(), 16).expect("the prime is valid hexadecimal")
});

pub struct DhKey {
    private: BigUint,
    /// The public key, as 128 big-endian bytes.
    pub public: Vec<u8>,
}

impl DhKey {
    /// Makes a key pair from 128 random bytes.
    pub fn new(random: &[u8; 128]) -> Self {
        let prime = &*GROUP_2;
        let private = BigUint::from_bytes_be(random) % prime;
        let public = BigUint::from(2u8).modpow(&private, prime).to_bytes_be();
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
        let prime = &*GROUP_2;
        let far = BigUint::from_bytes_be(far_public);
        let margin = BigUint::from(1u32 << 24);
        if far < margin || far > prime - &margin {
            return None;
        }
        Some(far.modpow(&self.private, prime).to_bytes_be())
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
    fn hmac_with_a_long_key_matches_rfc_4231() {
        // Test case 6 of RFC 4231: a key longer than a block.
        let mac = hmac_sha256(
            &[0xaa; 131],
            b"Test Using Larger Than Block-Size Key - Hash Key First",
        );
        assert_eq!(
            hex(&mac),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn sealing_is_unchanged() {
        // A startup packet as sealed by the first, hand-written AES-CBC
        // code, which matched Flash Player byte for byte.
        let datagram = seal(&DEFAULT_KEY, 0, &[0x0b, 0x00, 0x00, 0x30, 0x00, 0x01, 0x00]);
        assert_eq!(hex(&datagram), "2385c8fd27150f830490c77e6e18664827b22a4d");
    }

    #[test]
    fn open_rejects_garbage() {
        let key = PacketKey::new(&DEFAULT_KEY);
        for len in [0usize, 3, 4, 5, 19, 20, 21, 36, 1000] {
            let garbage: Vec<u8> = (0..len).map(|i| (i * 31) as u8).collect();
            let opened = key.open(&garbage);
            if len < 20 || (len - 4) % 16 != 0 {
                assert!(opened.is_none());
            }
        }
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
