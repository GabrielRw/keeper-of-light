//! Recovery codes: the 256-bit library key written so a person can copy it
//! down and type it back (PRIVACY_AND_SECURITY.md §6, review 2026-11-16).
//!
//! Format: the 32 key bytes plus a 2-byte SHA-256 checksum, in Crockford
//! base32 (no I, L, O, U; case-insensitive; O→0 and I/L→1 when typed), in
//! groups of five separated by dashes. The checksum catches typos before the
//! code is ever tried against the library.

use sha2::{Digest, Sha256};

use crate::DomainError;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const KEY_BYTES: usize = 32;
const CHECK_BYTES: usize = 2;
const GROUP: usize = 5;

fn checksum(key: &[u8; KEY_BYTES]) -> [u8; CHECK_BYTES] {
    let d = Sha256::digest([b"personal-ai-recovery-v1:".as_slice(), key].concat());
    [d[0], d[1]]
}

/// Encode a library key as a recovery code.
pub fn encode(key: &[u8; KEY_BYTES]) -> String {
    let mut bytes = key.to_vec();
    bytes.extend_from_slice(&checksum(key));
    let mut out = String::new();
    let (mut buffer, mut bits) = (0u32, 0u32);
    for b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out.as_bytes()
        .chunks(GROUP)
        .map(|c| std::str::from_utf8(c).expect("ASCII"))
        .collect::<Vec<_>>()
        .join("-")
}

/// Decode a typed recovery code back into the key, checking its checksum.
pub fn decode(code: &str) -> Result<[u8; KEY_BYTES], DomainError> {
    let bad = |why: &'static str| DomainError::InvalidRecoveryCode(why);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    let mut bytes = Vec::with_capacity(KEY_BYTES + CHECK_BYTES);
    for c in code.chars().filter(|c| !c.is_whitespace() && *c != '-') {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            other => other,
        };
        let value = ALPHABET
            .iter()
            .position(|&a| a as char == c)
            .ok_or(bad("it contains characters that are not part of a recovery code"))?;
        buffer = (buffer << 5) | value as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    if bytes.len() != KEY_BYTES + CHECK_BYTES {
        return Err(bad("it is too short or too long"));
    }
    let key: [u8; KEY_BYTES] = bytes[..KEY_BYTES].try_into().expect("length checked");
    if bytes[KEY_BYTES..] != checksum(&key) {
        return Err(bad("it has a typo (the checksum does not match)"));
    }
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(seed: u8) -> [u8; 32] {
        std::array::from_fn(|i| (i as u8).wrapping_mul(31).wrapping_add(seed))
    }

    #[test]
    fn round_trips_and_is_grouped() {
        for seed in [0u8, 1, 77, 255] {
            let code = encode(&key(seed));
            assert_eq!(decode(&code).unwrap(), key(seed));
            assert!(code.split('-').all(|g| g.len() <= 5));
            assert_eq!(code.replace('-', "").len(), 55);
        }
    }

    #[test]
    fn typing_is_forgiving_about_case_spaces_and_lookalikes() {
        let code = encode(&key(9));
        let typed = code
            .to_lowercase()
            .replace('-', " ")
            .replace('0', "o")
            .replace('1', "l");
        assert_eq!(decode(&typed).unwrap(), key(9));
    }

    #[test]
    fn typos_are_caught_by_the_checksum() {
        let code = encode(&key(3));
        let mut chars: Vec<char> = code.chars().collect();
        let i = chars.iter().position(|c| *c != '-').unwrap();
        chars[i] = if chars[i] == 'A' { 'B' } else { 'A' };
        let typo: String = chars.into_iter().collect();
        assert!(matches!(decode(&typo), Err(DomainError::InvalidRecoveryCode(_))));
        assert!(decode("").is_err());
        assert!(decode("ABCDE-UUUUU").is_err(), "U is not in the alphabet");
    }
}
