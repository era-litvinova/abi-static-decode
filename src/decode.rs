//! Decoding of static ABI words into printable values.
//!
//! Every static value occupies one 32-byte word. The decoder checks padding,
//! converts integers to decimal text, and renders addresses and `bytes32`
//! values as lowercase hex.

use std::error::Error;
use std::fmt;

/// Size of a single ABI word in bytes.
pub const WORD_BYTES: usize = 32;

/// Static ABI types supported by this decoder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StaticType {
    Uint256,
    Int256,
    Address,
    Bool,
    Bytes32,
}

impl StaticType {
    /// Parse a type name such as `uint256` or `address`.
    pub fn parse(name: &str) -> Result<Self, DecodeError> {
        match name {
            "uint256" => Ok(Self::Uint256),
            "int256" => Ok(Self::Int256),
            "address" => Ok(Self::Address),
            "bool" => Ok(Self::Bool),
            "bytes32" => Ok(Self::Bytes32),
            other => Err(DecodeError::UnknownType(other.to_string())),
        }
    }
}

/// Reasons a payload cannot be decoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    UnknownType(String),
    OddHexLength,
    InvalidHex(char),
    EmptyPayload,
    PayloadLength(usize),
    WordCount { expected: usize, found: usize },
    NonZeroPadding(&'static str),
    InvalidBool(u8),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownType(name) => write!(f, "unsupported type: {name}"),
            Self::OddHexLength => write!(f, "hex payload has an odd number of digits"),
            Self::InvalidHex(ch) => write!(f, "invalid hex digit: {ch}"),
            Self::EmptyPayload => write!(f, "payload is empty"),
            Self::PayloadLength(len) => write!(f, "payload length {len} is not a multiple of 32"),
            Self::WordCount { expected, found } => {
                write!(f, "expected {expected} words, found {found}")
            }
            Self::NonZeroPadding(kind) => write!(f, "non-zero padding for {kind}"),
            Self::InvalidBool(byte) => write!(f, "invalid bool byte: {byte}"),
        }
    }
}

impl Error for DecodeError {}

/// Drop a leading `0x` or `0X` prefix.
pub fn strip_prefix(input: &str) -> &str {
    input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input)
}

fn nibble(ch: char) -> Result<u8, DecodeError> {
    match ch {
        '0'..='9' => Ok(ch as u8 - b'0'),
        'a'..='f' => Ok(ch as u8 - b'a' + 10),
        'A'..='F' => Ok(ch as u8 - b'A' + 10),
        other => Err(DecodeError::InvalidHex(other)),
    }
}

/// Decode a hex string into bytes, ignoring an optional `0x` prefix.
pub fn parse_hex(input: &str) -> Result<Vec<u8>, DecodeError> {
    let body = strip_prefix(input.trim());
    if body.len() % 2 != 0 {
        return Err(DecodeError::OddHexLength);
    }
    let chars: Vec<char> = body.chars().collect();
    let mut out = Vec::with_capacity(chars.len() / 2);
    for pair in chars.chunks(2) {
        let high = nibble(pair[0])?;
        let low = nibble(pair[1])?;
        out.push((high << 4) | low);
    }
    Ok(out)
}

fn hex_encode(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0f) as usize] as char);
    }
    out
}

/// Split a payload into 32-byte words.
pub fn split_words(payload: &[u8]) -> Result<Vec<[u8; WORD_BYTES]>, DecodeError> {
    if payload.is_empty() {
        return Err(DecodeError::EmptyPayload);
    }
    if payload.len() % WORD_BYTES != 0 {
        return Err(DecodeError::PayloadLength(payload.len()));
    }
    let mut words = Vec::with_capacity(payload.len() / WORD_BYTES);
    for chunk in payload.chunks_exact(WORD_BYTES) {
        let mut word = [0u8; WORD_BYTES];
        word.copy_from_slice(chunk);
        words.push(word);
    }
    Ok(words)
}

fn to_decimal(magnitude: &[u8]) -> String {
    let mut buffer = magnitude.to_vec();
    let mut digits = Vec::new();
    loop {
        let mut remainder = 0u32;
        let mut non_zero = false;
        for byte in buffer.iter_mut() {
            let acc = remainder * 256 + u32::from(*byte);
            *byte = (acc / 10) as u8;
            remainder = acc % 10;
            if *byte != 0 {
                non_zero = true;
            }
        }
        digits.push(b'0' + remainder as u8);
        if !non_zero {
            break;
        }
    }
    while digits.len() > 1 && digits.last() == Some(&b'0') {
        digits.pop();
    }
    digits.reverse();
    String::from_utf8(digits).expect("decimal digits are ASCII")
}

fn twos_complement(word: &[u8; WORD_BYTES]) -> [u8; WORD_BYTES] {
    let mut out = [0u8; WORD_BYTES];
    let mut carry = 1u16;
    for index in (0..WORD_BYTES).rev() {
        let value = u16::from(!word[index]) + carry;
        out[index] = (value & 0xff) as u8;
        carry = value >> 8;
    }
    out
}

/// Decode a single word according to the requested type.
pub fn decode_word(kind: StaticType, word: &[u8; WORD_BYTES]) -> Result<String, DecodeError> {
    match kind {
        StaticType::Uint256 => Ok(to_decimal(word)),
        StaticType::Int256 => {
            if word[0] & 0x80 == 0 {
                Ok(to_decimal(word))
            } else {
                Ok(format!("-{}", to_decimal(&twos_complement(word))))
            }
        }
        StaticType::Address => {
            if word[..12].iter().any(|byte| *byte != 0) {
                return Err(DecodeError::NonZeroPadding("address"));
            }
            Ok(format!("0x{}", hex_encode(&word[12..])))
        }
        StaticType::Bool => {
            if word[..31].iter().any(|byte| *byte != 0) {
                return Err(DecodeError::NonZeroPadding("bool"));
            }
            match word[31] {
                0 => Ok("false".to_string()),
                1 => Ok("true".to_string()),
                other => Err(DecodeError::InvalidBool(other)),
            }
        }
        StaticType::Bytes32 => Ok(format!("0x{}", hex_encode(word))),
    }
}

/// Decode a full payload, one word per requested type.
pub fn decode(types: &[StaticType], payload: &[u8]) -> Result<Vec<String>, DecodeError> {
    let words = split_words(payload)?;
    if words.len() != types.len() {
        return Err(DecodeError::WordCount {
            expected: types.len(),
            found: words.len(),
        });
    }
    types
        .iter()
        .zip(words.iter())
        .map(|(kind, word)| decode_word(*kind, word))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word_with_tail(tail: &[u8]) -> [u8; WORD_BYTES] {
        let mut word = [0u8; WORD_BYTES];
        word[WORD_BYTES - tail.len()..].copy_from_slice(tail);
        word
    }

    #[test]
    fn parses_prefixed_and_bare_hex() {
        assert_eq!(parse_hex("0x2a").unwrap(), vec![42]);
        assert_eq!(parse_hex("2A").unwrap(), vec![42]);
    }

    #[test]
    fn rejects_odd_hex() {
        assert_eq!(parse_hex("0xabc"), Err(DecodeError::OddHexLength));
        assert_eq!(parse_hex("zz"), Err(DecodeError::InvalidHex('z')));
    }

    #[test]
    fn decodes_uint256_values() {
        assert_eq!(decode_word(StaticType::Uint256, &[0u8; WORD_BYTES]).unwrap(), "0");
        assert_eq!(decode_word(StaticType::Uint256, &word_with_tail(&[42])).unwrap(), "42");
        let mut shifted = [0u8; WORD_BYTES];
        shifted[23] = 1;
        assert_eq!(
            decode_word(StaticType::Uint256, &shifted).unwrap(),
            "18446744073709551616"
        );
    }

    #[test]
    fn decodes_signed_values() {
        assert_eq!(decode_word(StaticType::Int256, &[0xff; WORD_BYTES]).unwrap(), "-1");
        let mut minus_two = [0xff; WORD_BYTES];
        minus_two[31] = 0xfe;
        assert_eq!(decode_word(StaticType::Int256, &minus_two).unwrap(), "-2");
        assert_eq!(decode_word(StaticType::Int256, &word_with_tail(&[7])).unwrap(), "7");
    }

    #[test]
    fn decodes_address_and_bool() {
        let mut address = [0u8; WORD_BYTES];
        address[12..].fill(0x11);
        assert_eq!(
            decode_word(StaticType::Address, &address).unwrap(),
            format!("0x{}", "11".repeat(20))
        );
        assert_eq!(decode_word(StaticType::Bool, &word_with_tail(&[1])).unwrap(), "true");
        assert_eq!(decode_word(StaticType::Bool, &[0u8; WORD_BYTES]).unwrap(), "false");
    }

    #[test]
    fn rejects_bad_padding_and_bool() {
        let mut dirty = [0u8; WORD_BYTES];
        dirty[0] = 1;
        assert_eq!(
            decode_word(StaticType::Address, &dirty),
            Err(DecodeError::NonZeroPadding("address"))
        );
        assert_eq!(
            decode_word(StaticType::Bool, &word_with_tail(&[2])),
            Err(DecodeError::InvalidBool(2))
        );
    }

    #[test]
    fn rejects_word_count_mismatch() {
        let payload = [0u8; WORD_BYTES];
        let types = [StaticType::Uint256, StaticType::Bool];
        assert_eq!(
            decode(&types, &payload),
            Err(DecodeError::WordCount { expected: 2, found: 1 })
        );
        assert_eq!(
            decode(&[], &payload),
            Err(DecodeError::WordCount { expected: 0, found: 1 })
        );
    }

    #[test]
    fn decodes_mixed_payload() {
        let mut payload = word_with_tail(&[7]).to_vec();
        let mut address = [0u8; WORD_BYTES];
        address[12..].fill(0x22);
        payload.extend_from_slice(&address);
        let types = [StaticType::Uint256, StaticType::Address];
        let values = decode(&types, &payload).unwrap();
        assert_eq!(values[0], "7");
        assert_eq!(values[1], format!("0x{}", "22".repeat(20)));
    }
}
