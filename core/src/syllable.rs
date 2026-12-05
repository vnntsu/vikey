//! Real Vietnamese syllables, from `data/syllables.txt`.
//!
//! The lookup ignores letter case and tone position. Each word maps to a key:
//! its lowercase letters without the tone mark, then one tone digit (0-5).
//! "hòa", "hoà" and "HÒA" all map to "hoa2". The engine checks one word per
//! word break, so a lookup must not allocate.

use std::collections::HashSet;
use std::sync::LazyLock;

const CORPUS: &str = include_str!("../data/syllables.txt");

/// Toned forms of each vowel. Column index is the tone digit:
/// none, acute, grave, hook, tilde, dot.
const TONED: [&str; 12] = [
    "aáàảãạ",
    "ăắằẳẵặ",
    "âấầẩẫậ",
    "eéèẻẽẹ",
    "êếềểễệ",
    "iíìỉĩị",
    "oóòỏõọ",
    "ôốồổỗộ",
    "ơớờởỡợ",
    "uúùủũụ",
    "ưứừửữự",
    "yýỳỷỹỵ",
];

/// Key buffer size in bytes. The longest syllable ("nghiêng") needs 8 bytes
/// plus the tone digit. Longer words cannot be syllables.
const KEY_CAP: usize = 24;

static SYLLABLES: LazyLock<HashSet<Box<str>>> = LazyLock::new(|| {
    let mut buf = [0; KEY_CAP];
    CORPUS
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let len = key(line, &mut buf).unwrap_or_else(|| panic!("bad corpus line {line:?}"));
            // `key` writes whole chars and an ASCII digit: valid UTF-8.
            std::str::from_utf8(&buf[..len]).unwrap().into()
        })
        .collect()
});

/// True when `word` (any letter case, old or modern tone placement) is a real
/// Vietnamese syllable. `word` must use precomposed (NFC) letters.
pub fn is_valid_syllable(word: &str) -> bool {
    let mut buf = [0; KEY_CAP];
    key(word, &mut buf).is_some_and(|len| contains(&buf[..len]))
}

/// True when `word` is a real syllable, or has no tone mark yet and some
/// toned form of it is a real syllable ("viêt" can still become "việt").
pub fn could_be_syllable(word: &str) -> bool {
    let mut buf = [0; KEY_CAP];
    let Some(len) = key(word, &mut buf) else {
        return false;
    };
    if buf[len - 1] != b'0' {
        return contains(&buf[..len]);
    }
    (b'0'..=b'5').any(|digit| {
        buf[len - 1] = digit;
        contains(&buf[..len])
    })
}

fn contains(key: &[u8]) -> bool {
    // `key` fills only whole chars, so the bytes are always valid UTF-8.
    std::str::from_utf8(key).is_ok_and(|k| SYLLABLES.contains(k))
}

/// Splits a toned vowel into its toneless form and tone digit.
fn split_tone(c: char) -> Option<(char, u8)> {
    TONED.iter().find_map(|row| {
        let tone = row.chars().position(|v| v == c)?;
        Some((row.chars().next()?, tone as u8))
    })
}

/// Writes the lookup key of `word` into `buf` and returns its length in
/// bytes. The last byte is the tone digit. Returns `None` for a word with a
/// character outside the Vietnamese alphabet, more than one tone mark, or
/// more bytes than `buf` holds.
fn key(word: &str, buf: &mut [u8; KEY_CAP]) -> Option<usize> {
    let mut len = 0;
    let mut tone = 0;
    for c in word.chars() {
        let mut lower = c.to_lowercase();
        let c = lower.next()?;
        if lower.next().is_some() {
            return None;
        }
        let base = if c.is_ascii_lowercase() || c == 'đ' {
            c
        } else {
            let (base, t) = split_tone(c)?;
            if t != 0 {
                if tone != 0 {
                    return None;
                }
                tone = t;
            }
            base
        };
        let end = len + base.len_utf8();
        // Keep one byte free for the tone digit.
        if end >= KEY_CAP {
            return None;
        }
        base.encode_utf8(&mut buf[len..end]);
        len = end;
    }
    buf[len] = b'0' + tone;
    Some(len + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_both_tone_styles_and_any_case() {
        for word in [
            "hòa", "hoà", "HÒA", "Hoà", "thủy", "thuỷ", "THUỶ", "khỏe", "khoẻ", "khuya", "khuỷu",
            "người", "NGƯỜI", "Việt", "được", "quốc", "gì", "giếng", "tỉ", "tỷ", "đi", "Đi",
            "ĐƯỜNG",
        ] {
            assert!(is_valid_syllable(word), "{word}");
        }
    }

    #[test]
    fn rejects_english_and_malformed_words() {
        // "the" is not here: it is also Vietnamese (vải the, a silk cloth).
        for word in [
            "class", "window", "they", "with", "string", "", "hòaa", "táà", "nghiêngg", "ab1",
            "hoa\u{300}", "đđ", "tet\u{301}",
        ] {
            assert!(!is_valid_syllable(word), "{word:?}");
        }
    }

    #[test]
    fn tet_follows_the_corpus() {
        // The corpus lists "tét" (bánh tét).
        assert!(is_valid_syllable("tét"));
        assert!(is_valid_syllable("tết"));
    }

    #[test]
    fn toneless_prefix_of_a_toned_syllable_could_be_one() {
        for word in ["viêt", "Viêt", "tiêng", "chao", "nguyên", "đươc"] {
            assert!(could_be_syllable(word), "{word}");
        }
        for word in ["ươ", "tẽt", "clas", "class", "", "táà"] {
            assert!(!could_be_syllable(word), "{word:?}");
        }
    }

    #[test]
    fn corpus_lines_have_distinct_keys() {
        let lines = CORPUS.lines().filter(|l| !l.is_empty() && !l.starts_with('#'));
        assert_eq!(lines.count(), SYLLABLES.len());
    }
}
