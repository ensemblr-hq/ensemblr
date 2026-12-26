//! Bytes written as lowercase hex, and read back.

/// `bytes` as lowercase hex, two digits a byte.
#[must_use]
pub fn encode(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0xf])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

/// The `N` bytes `text` spells, or `None` unless it is exactly `2 * N`
/// lowercase hex digits.
#[must_use]
pub fn decode<const N: usize>(text: &str) -> Option<[u8; N]> {
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let (pairs, rest) = text.as_bytes().as_chunks::<2>();
    if pairs.len() != N || !rest.is_empty() {
        return None;
    }
    let mut bytes = [0; N];
    for (byte, &[high, low]) in bytes.iter_mut().zip(pairs) {
        *byte = (digit(high)? << 4) | digit(low)?;
    }
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn hex_is_lowercase_and_two_digits_a_byte() {
        assert_eq!(encode(&[0x00, 0x0f, 0xab, 0xff]), "000fabff");
    }

    #[test]
    fn only_lowercase_hex_of_the_right_length_reads_back() {
        assert_eq!(decode("000fabff"), Some([0x00, 0x0f, 0xab, 0xff]));
        assert_eq!(decode::<4>("000FABFF"), None);
        assert_eq!(decode::<4>("000fab"), None);
        assert_eq!(decode::<4>("000fabfff"), None);
        assert_eq!(decode::<4>("000fabfg"), None);
    }
}
