//! Conversions between Writer's character offsets and UTF-16 code units.

#![forbid(unsafe_code)]

/// UTF-16 units in the first `chars` characters.
pub fn units(text: &[char], chars: usize) -> u32 {
    text.iter().take(chars).map(|c| c.len_utf16() as u32).sum()
}

/// The character index at `units` UTF-16 units in, rounding down inside a surrogate pair.
pub fn chars_at(text: &[char], units: u32) -> usize {
    let mut u = 0;
    for (i, c) in text.iter().enumerate() {
        let next = u + c.len_utf16() as u32;
        if next > units {
            return i;
        }
        u = next;
    }
    text.len()
}

/// UTF-16 units in the first `bytes` bytes of `s`.
pub fn units_of_bytes(s: &str, bytes: usize) -> u32 {
    s[..bytes.min(s.len())].encode_utf16().count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surrogate_pairs_count_twice() {
        let t: Vec<char> = "a\u{1F600}b".chars().collect();
        assert_eq!(units(&t, 3), 4);
        assert_eq!(chars_at(&t, 3), 2);
        assert_eq!(chars_at(&t, 2), 1);
        assert_eq!(chars_at(&t, 9), 3);
        assert_eq!(units_of_bytes("a\u{1F600}b", 5), 3);
    }
}
