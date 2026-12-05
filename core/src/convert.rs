//! Clipboard text conversions. See `include/vikey_convert.h`.
//!
//! TCVN3 (ABC, TCVN 5712:1993 VN3) and VNI Windows are byte fonts. On the
//! clipboard each byte shows as the Windows-1252 character with that byte
//! value. The legacy functions read and write that form.
//!
//! Lossy cases:
//! - TCVN3 has no toned capitals. Unicode → TCVN3 writes a toned capital with
//!   the code of its lowercase letter (real documents pair that code with a
//!   `.VnXxxH` capital font). TCVN3 → Unicode then gives the lowercase letter.
//!   The capitals Ă Â Ê Ô Ơ Ư Đ and all plain ASCII letters keep their case.
//! - Unicode → legacy copies other text through unchanged. A Windows-1252
//!   character whose byte is also a Vietnamese code (e.g. `©` = 0xA9 = TCVN3
//!   `â`) thus reads back as the Vietnamese letter.
//! - Legacy → Unicode copies a byte that is not a Vietnamese code (e.g. a lone
//!   VNI mark byte) through as its Windows-1252 character.
//!
//! Unicode input may use combining marks (NFD, e.g. from Finder file names).
//! The converters compose a letter and its marks first. Marks that do not
//! compose to a Vietnamese letter stay unchanged.

use std::ptr;

/// One Vietnamese letter (or plain ASCII letter) and its legacy codes.
struct VnChar {
    ch: char,
    /// `ch` without its tone mark, but with its shape mark (ă â ê ô ơ ư).
    plain: char,
    /// 0 none, 1 acute, 2 grave, 3 hook above, 4 tilde, 5 dot below.
    tone: u8,
    /// Base ASCII letter without any mark.
    ascii: u8,
    tcvn3: u8,
    /// VNI Windows code: low byte is the base, high byte (if not 0) is the
    /// mark byte that follows the base.
    vni: u16,
}

const fn e(ch: char, plain: char, tone: u8, ascii: u8, tcvn3: u8, vni: u16) -> VnChar {
    VnChar { ch, plain, tone, ascii, tcvn3, vni }
}

const COUNT: usize = 186;

/// Byte tables from UniKey vnconv (Pham Kim Long), file `ukengine/data.cpp`:
/// `SingleByteTables` (TCVN3), `DoubleByteTables` (VNI-WIN) and
/// `UnicodeTable`. Source:
/// https://github.com/vn-input/ibus-unikey/blob/master/ukengine/data.cpp
/// The order is the vnconv standard order: per letter, capital then small,
/// tones none, acute, grave, hook, tilde, dot. Do not reorder: TCVN3 decoding
/// relies on the small letter coming after the capital with the same code.
static VN_CHARS: [VnChar; COUNT] = [
    // a
    e('A', 'A', 0, b'A', 0x41, 0x0041),
    e('a', 'a', 0, b'a', 0x61, 0x0061),
    e('Á', 'A', 1, b'A', 0xB8, 0xD941),
    e('á', 'a', 1, b'a', 0xB8, 0xF961),
    e('À', 'A', 2, b'A', 0xB5, 0xD841),
    e('à', 'a', 2, b'a', 0xB5, 0xF861),
    e('Ả', 'A', 3, b'A', 0xB6, 0xDB41),
    e('ả', 'a', 3, b'a', 0xB6, 0xFB61),
    e('Ã', 'A', 4, b'A', 0xB7, 0xD541),
    e('ã', 'a', 4, b'a', 0xB7, 0xF561),
    e('Ạ', 'A', 5, b'A', 0xB9, 0xCF41),
    e('ạ', 'a', 5, b'a', 0xB9, 0xEF61),
    // a^
    e('Â', 'Â', 0, b'A', 0xA2, 0xC241),
    e('â', 'â', 0, b'a', 0xA9, 0xE261),
    e('Ấ', 'Â', 1, b'A', 0xCA, 0xC141),
    e('ấ', 'â', 1, b'a', 0xCA, 0xE161),
    e('Ầ', 'Â', 2, b'A', 0xC7, 0xC041),
    e('ầ', 'â', 2, b'a', 0xC7, 0xE061),
    e('Ẩ', 'Â', 3, b'A', 0xC8, 0xC541),
    e('ẩ', 'â', 3, b'a', 0xC8, 0xE561),
    e('Ẫ', 'Â', 4, b'A', 0xC9, 0xC341),
    e('ẫ', 'â', 4, b'a', 0xC9, 0xE361),
    e('Ậ', 'Â', 5, b'A', 0xCB, 0xC441),
    e('ậ', 'â', 5, b'a', 0xCB, 0xE461),
    // a(
    e('Ă', 'Ă', 0, b'A', 0xA1, 0xCA41),
    e('ă', 'ă', 0, b'a', 0xA8, 0xEA61),
    e('Ắ', 'Ă', 1, b'A', 0xBE, 0xC941),
    e('ắ', 'ă', 1, b'a', 0xBE, 0xE961),
    e('Ằ', 'Ă', 2, b'A', 0xBB, 0xC841),
    e('ằ', 'ă', 2, b'a', 0xBB, 0xE861),
    e('Ẳ', 'Ă', 3, b'A', 0xBC, 0xDA41),
    e('ẳ', 'ă', 3, b'a', 0xBC, 0xFA61),
    e('Ẵ', 'Ă', 4, b'A', 0xBD, 0xDC41),
    e('ẵ', 'ă', 4, b'a', 0xBD, 0xFC61),
    e('Ặ', 'Ă', 5, b'A', 0xC6, 0xCB41),
    e('ặ', 'ă', 5, b'a', 0xC6, 0xEB61),
    // B b C c D d
    e('B', 'B', 0, b'B', 0x42, 0x0042),
    e('b', 'b', 0, b'b', 0x62, 0x0062),
    e('C', 'C', 0, b'C', 0x43, 0x0043),
    e('c', 'c', 0, b'c', 0x63, 0x0063),
    e('D', 'D', 0, b'D', 0x44, 0x0044),
    e('d', 'd', 0, b'd', 0x64, 0x0064),
    // DD dd
    e('Đ', 'Đ', 0, b'D', 0xA7, 0x00D1),
    e('đ', 'đ', 0, b'd', 0xAE, 0x00F1),
    // e
    e('E', 'E', 0, b'E', 0x45, 0x0045),
    e('e', 'e', 0, b'e', 0x65, 0x0065),
    e('É', 'E', 1, b'E', 0xD0, 0xD945),
    e('é', 'e', 1, b'e', 0xD0, 0xF965),
    e('È', 'E', 2, b'E', 0xCC, 0xD845),
    e('è', 'e', 2, b'e', 0xCC, 0xF865),
    e('Ẻ', 'E', 3, b'E', 0xCE, 0xDB45),
    e('ẻ', 'e', 3, b'e', 0xCE, 0xFB65),
    e('Ẽ', 'E', 4, b'E', 0xCF, 0xD545),
    e('ẽ', 'e', 4, b'e', 0xCF, 0xF565),
    e('Ẹ', 'E', 5, b'E', 0xD1, 0xCF45),
    e('ẹ', 'e', 5, b'e', 0xD1, 0xEF65),
    // e^
    e('Ê', 'Ê', 0, b'E', 0xA3, 0xC245),
    e('ê', 'ê', 0, b'e', 0xAA, 0xE265),
    e('Ế', 'Ê', 1, b'E', 0xD5, 0xC145),
    e('ế', 'ê', 1, b'e', 0xD5, 0xE165),
    e('Ề', 'Ê', 2, b'E', 0xD2, 0xC045),
    e('ề', 'ê', 2, b'e', 0xD2, 0xE065),
    e('Ể', 'Ê', 3, b'E', 0xD3, 0xC545),
    e('ể', 'ê', 3, b'e', 0xD3, 0xE565),
    e('Ễ', 'Ê', 4, b'E', 0xD4, 0xC345),
    e('ễ', 'ê', 4, b'e', 0xD4, 0xE365),
    e('Ệ', 'Ê', 5, b'E', 0xD6, 0xC445),
    e('ệ', 'ê', 5, b'e', 0xD6, 0xE465),
    // F f G g H h
    e('F', 'F', 0, b'F', 0x46, 0x0046),
    e('f', 'f', 0, b'f', 0x66, 0x0066),
    e('G', 'G', 0, b'G', 0x47, 0x0047),
    e('g', 'g', 0, b'g', 0x67, 0x0067),
    e('H', 'H', 0, b'H', 0x48, 0x0048),
    e('h', 'h', 0, b'h', 0x68, 0x0068),
    // i
    e('I', 'I', 0, b'I', 0x49, 0x0049),
    e('i', 'i', 0, b'i', 0x69, 0x0069),
    e('Í', 'I', 1, b'I', 0xDD, 0x00CD),
    e('í', 'i', 1, b'i', 0xDD, 0x00ED),
    e('Ì', 'I', 2, b'I', 0xD7, 0x00CC),
    e('ì', 'i', 2, b'i', 0xD7, 0x00EC),
    e('Ỉ', 'I', 3, b'I', 0xD8, 0x00C6),
    e('ỉ', 'i', 3, b'i', 0xD8, 0x00E6),
    e('Ĩ', 'I', 4, b'I', 0xDC, 0x00D3),
    e('ĩ', 'i', 4, b'i', 0xDC, 0x00F3),
    e('Ị', 'I', 5, b'I', 0xDE, 0x00D2),
    e('ị', 'i', 5, b'i', 0xDE, 0x00F2),
    // J j K k L l M m N n
    e('J', 'J', 0, b'J', 0x4A, 0x004A),
    e('j', 'j', 0, b'j', 0x6A, 0x006A),
    e('K', 'K', 0, b'K', 0x4B, 0x004B),
    e('k', 'k', 0, b'k', 0x6B, 0x006B),
    e('L', 'L', 0, b'L', 0x4C, 0x004C),
    e('l', 'l', 0, b'l', 0x6C, 0x006C),
    e('M', 'M', 0, b'M', 0x4D, 0x004D),
    e('m', 'm', 0, b'm', 0x6D, 0x006D),
    e('N', 'N', 0, b'N', 0x4E, 0x004E),
    e('n', 'n', 0, b'n', 0x6E, 0x006E),
    // o
    e('O', 'O', 0, b'O', 0x4F, 0x004F),
    e('o', 'o', 0, b'o', 0x6F, 0x006F),
    e('Ó', 'O', 1, b'O', 0xE3, 0xD94F),
    e('ó', 'o', 1, b'o', 0xE3, 0xF96F),
    e('Ò', 'O', 2, b'O', 0xDF, 0xD84F),
    e('ò', 'o', 2, b'o', 0xDF, 0xF86F),
    e('Ỏ', 'O', 3, b'O', 0xE1, 0xDB4F),
    e('ỏ', 'o', 3, b'o', 0xE1, 0xFB6F),
    e('Õ', 'O', 4, b'O', 0xE2, 0xD54F),
    e('õ', 'o', 4, b'o', 0xE2, 0xF56F),
    e('Ọ', 'O', 5, b'O', 0xE4, 0xCF4F),
    e('ọ', 'o', 5, b'o', 0xE4, 0xEF6F),
    // o^
    e('Ô', 'Ô', 0, b'O', 0xA4, 0xC24F),
    e('ô', 'ô', 0, b'o', 0xAB, 0xE26F),
    e('Ố', 'Ô', 1, b'O', 0xE8, 0xC14F),
    e('ố', 'ô', 1, b'o', 0xE8, 0xE16F),
    e('Ồ', 'Ô', 2, b'O', 0xE5, 0xC04F),
    e('ồ', 'ô', 2, b'o', 0xE5, 0xE06F),
    e('Ổ', 'Ô', 3, b'O', 0xE6, 0xC54F),
    e('ổ', 'ô', 3, b'o', 0xE6, 0xE56F),
    e('Ỗ', 'Ô', 4, b'O', 0xE7, 0xC34F),
    e('ỗ', 'ô', 4, b'o', 0xE7, 0xE36F),
    e('Ộ', 'Ô', 5, b'O', 0xE9, 0xC44F),
    e('ộ', 'ô', 5, b'o', 0xE9, 0xE46F),
    // o+
    e('Ơ', 'Ơ', 0, b'O', 0xA5, 0x00D4),
    e('ơ', 'ơ', 0, b'o', 0xAC, 0x00F4),
    e('Ớ', 'Ơ', 1, b'O', 0xED, 0xD9D4),
    e('ớ', 'ơ', 1, b'o', 0xED, 0xF9F4),
    e('Ờ', 'Ơ', 2, b'O', 0xEA, 0xD8D4),
    e('ờ', 'ơ', 2, b'o', 0xEA, 0xF8F4),
    e('Ở', 'Ơ', 3, b'O', 0xEB, 0xDBD4),
    e('ở', 'ơ', 3, b'o', 0xEB, 0xFBF4),
    e('Ỡ', 'Ơ', 4, b'O', 0xEC, 0xD5D4),
    e('ỡ', 'ơ', 4, b'o', 0xEC, 0xF5F4),
    e('Ợ', 'Ơ', 5, b'O', 0xEE, 0xCFD4),
    e('ợ', 'ơ', 5, b'o', 0xEE, 0xEFF4),
    // P p Q q R r S s T t
    e('P', 'P', 0, b'P', 0x50, 0x0050),
    e('p', 'p', 0, b'p', 0x70, 0x0070),
    e('Q', 'Q', 0, b'Q', 0x51, 0x0051),
    e('q', 'q', 0, b'q', 0x71, 0x0071),
    e('R', 'R', 0, b'R', 0x52, 0x0052),
    e('r', 'r', 0, b'r', 0x72, 0x0072),
    e('S', 'S', 0, b'S', 0x53, 0x0053),
    e('s', 's', 0, b's', 0x73, 0x0073),
    e('T', 'T', 0, b'T', 0x54, 0x0054),
    e('t', 't', 0, b't', 0x74, 0x0074),
    // u
    e('U', 'U', 0, b'U', 0x55, 0x0055),
    e('u', 'u', 0, b'u', 0x75, 0x0075),
    e('Ú', 'U', 1, b'U', 0xF3, 0xD955),
    e('ú', 'u', 1, b'u', 0xF3, 0xF975),
    e('Ù', 'U', 2, b'U', 0xEF, 0xD855),
    e('ù', 'u', 2, b'u', 0xEF, 0xF875),
    e('Ủ', 'U', 3, b'U', 0xF1, 0xDB55),
    e('ủ', 'u', 3, b'u', 0xF1, 0xFB75),
    e('Ũ', 'U', 4, b'U', 0xF2, 0xD555),
    e('ũ', 'u', 4, b'u', 0xF2, 0xF575),
    e('Ụ', 'U', 5, b'U', 0xF4, 0xCF55),
    e('ụ', 'u', 5, b'u', 0xF4, 0xEF75),
    // u+
    e('Ư', 'Ư', 0, b'U', 0xA6, 0x00D6),
    e('ư', 'ư', 0, b'u', 0xAD, 0x00F6),
    e('Ứ', 'Ư', 1, b'U', 0xF8, 0xD9D6),
    e('ứ', 'ư', 1, b'u', 0xF8, 0xF9F6),
    e('Ừ', 'Ư', 2, b'U', 0xF5, 0xD8D6),
    e('ừ', 'ư', 2, b'u', 0xF5, 0xF8F6),
    e('Ử', 'Ư', 3, b'U', 0xF6, 0xDBD6),
    e('ử', 'ư', 3, b'u', 0xF6, 0xFBF6),
    e('Ữ', 'Ư', 4, b'U', 0xF7, 0xD5D6),
    e('ữ', 'ư', 4, b'u', 0xF7, 0xF5F6),
    e('Ự', 'Ư', 5, b'U', 0xF9, 0xCFD6),
    e('ự', 'ư', 5, b'u', 0xF9, 0xEFF6),
    // V v W w X x
    e('V', 'V', 0, b'V', 0x56, 0x0056),
    e('v', 'v', 0, b'v', 0x76, 0x0076),
    e('W', 'W', 0, b'W', 0x57, 0x0057),
    e('w', 'w', 0, b'w', 0x77, 0x0077),
    e('X', 'X', 0, b'X', 0x58, 0x0058),
    e('x', 'x', 0, b'x', 0x78, 0x0078),
    // y
    e('Y', 'Y', 0, b'Y', 0x59, 0x0059),
    e('y', 'y', 0, b'y', 0x79, 0x0079),
    e('Ý', 'Y', 1, b'Y', 0xFD, 0xD959),
    e('ý', 'y', 1, b'y', 0xFD, 0xF979),
    e('Ỳ', 'Y', 2, b'Y', 0xFA, 0xD859),
    e('ỳ', 'y', 2, b'y', 0xFA, 0xF879),
    e('Ỷ', 'Y', 3, b'Y', 0xFB, 0xDB59),
    e('ỷ', 'y', 3, b'y', 0xFB, 0xFB79),
    e('Ỹ', 'Y', 4, b'Y', 0xFC, 0xD559),
    e('ỹ', 'y', 4, b'y', 0xFC, 0xF579),
    e('Ỵ', 'Y', 5, b'Y', 0xFE, 0x00CE),
    e('ỵ', 'y', 5, b'y', 0xFE, 0x00EE),
    // Z z
    e('Z', 'Z', 0, b'Z', 0x5A, 0x005A),
    e('z', 'z', 0, b'z', 0x7A, 0x007A),
];

/// Windows-1252 characters for bytes 0x80-0x9F. Undefined bytes (0x81, 0x8D,
/// 0x8F, 0x90, 0x9D) map to the C1 control with the same value, as Windows
/// does. Bytes 0xA0-0xFF equal U+00A0-U+00FF.
const CP1252_HIGH: [char; 32] = [
    '\u{20AC}', '\u{0081}', '\u{201A}', '\u{0192}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{02C6}', '\u{2030}', '\u{0160}', '\u{2039}', '\u{0152}', '\u{008D}', '\u{017D}', '\u{008F}',
    '\u{0090}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{02DC}', '\u{2122}', '\u{0161}', '\u{203A}', '\u{0153}', '\u{009D}', '\u{017E}', '\u{0178}',
];

fn cp1252_char(byte: u8) -> char {
    match byte {
        0x80..=0x9F => CP1252_HIGH[(byte - 0x80) as usize],
        _ => byte as char,
    }
}

fn cp1252_byte(c: char) -> Option<u8> {
    match c as u32 {
        0..=0x7F | 0xA0..=0xFF => Some(c as u8),
        _ => CP1252_HIGH.iter().position(|&x| x == c).map(|i| 0x80 + i as u8),
    }
}

/// Indices into `VN_CHARS`, sorted by `key`.
const fn sorted_index(by_vni: bool) -> [u8; COUNT] {
    const fn key(i: u8, by_vni: bool) -> u32 {
        let v = &VN_CHARS[i as usize];
        if by_vni { v.vni as u32 } else { v.ch as u32 }
    }
    let mut idx = [0u8; COUNT];
    let mut i = 0;
    while i < COUNT {
        idx[i] = i as u8;
        i += 1;
    }
    // Insertion sort: const fn cannot call slice sort.
    let mut i = 1;
    while i < COUNT {
        let mut j = i;
        while j > 0 && key(idx[j - 1], by_vni) > key(idx[j], by_vni) {
            idx.swap(j, j - 1);
            j -= 1;
        }
        i += 1;
    }
    idx
}

static BY_CHAR: [u8; COUNT] = sorted_index(false);
static BY_VNI: [u8; COUNT] = sorted_index(true);

/// TCVN3 bytes 0x80-0xFF to Unicode, `'\0'` for no letter. A capital toned
/// letter shares its code with the small letter; the small letter comes later
/// in `VN_CHARS` and wins, as in vnconv.
static TCVN3_DECODE: [char; 128] = {
    let mut t = ['\0'; 128];
    let mut i = 0;
    while i < COUNT {
        let v = &VN_CHARS[i];
        if v.tcvn3 >= 0x80 {
            t[(v.tcvn3 - 0x80) as usize] = v.ch;
        }
        i += 1;
    }
    t
};

fn find(c: char) -> Option<&'static VnChar> {
    BY_CHAR
        .binary_search_by_key(&c, |&i| VN_CHARS[i as usize].ch)
        .ok()
        .map(|i| &VN_CHARS[BY_CHAR[i] as usize])
}

fn find_vni(code: u16) -> Option<&'static VnChar> {
    BY_VNI
        .binary_search_by_key(&code, |&i| VN_CHARS[i as usize].vni)
        .ok()
        .map(|i| &VN_CHARS[BY_VNI[i] as usize])
}

/// Composes `c` with one combining mark, if the result is a Vietnamese letter.
fn compose(c: char, mark: char) -> Option<char> {
    let v = find(c)?;
    let (plain, tone) = match mark {
        '\u{0301}' if v.tone == 0 => (v.plain, 1),
        '\u{0300}' if v.tone == 0 => (v.plain, 2),
        '\u{0309}' if v.tone == 0 => (v.plain, 3),
        '\u{0303}' if v.tone == 0 => (v.plain, 4),
        '\u{0323}' if v.tone == 0 => (v.plain, 5),
        _ => {
            let shaped = match (v.plain, mark) {
                ('a', '\u{0306}') => 'ă',
                ('A', '\u{0306}') => 'Ă',
                ('a', '\u{0302}') => 'â',
                ('A', '\u{0302}') => 'Â',
                ('e', '\u{0302}') => 'ê',
                ('E', '\u{0302}') => 'Ê',
                ('o', '\u{0302}') => 'ô',
                ('O', '\u{0302}') => 'Ô',
                ('o', '\u{031B}') => 'ơ',
                ('O', '\u{031B}') => 'Ơ',
                ('u', '\u{031B}') => 'ư',
                ('U', '\u{031B}') => 'Ư',
                _ => return None,
            };
            (shaped, v.tone)
        }
    };
    VN_CHARS.iter().find(|x| x.plain == plain && x.tone == tone).map(|x| x.ch)
}

/// Calls `f` for each char of `s`, with combining marks composed into the
/// letter before them where possible.
fn for_each_composed(s: &str, mut f: impl FnMut(char)) {
    let mut pending: Option<char> = None;
    for c in s.chars() {
        if let Some(p) = pending {
            if let Some(composed) = compose(p, c) {
                pending = Some(composed);
                continue;
            }
            f(p);
        }
        pending = Some(c);
    }
    if let Some(p) = pending {
        f(p);
    }
}

/// Replaces Vietnamese letters with their base ASCII letters (đ → d, Đ → D).
pub fn remove_accents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for_each_composed(s, |c| out.push(find(c).map_or(c, |v| v.ascii as char)));
    out
}

pub fn unicode_to_tcvn3(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for_each_composed(s, |c| out.push(find(c).map_or(c, |v| cp1252_char(v.tcvn3))));
    out
}

pub fn tcvn3_to_unicode(s: &str) -> String {
    s.chars()
        .map(|c| match cp1252_byte(c) {
            Some(b @ 0x80..) => match TCVN3_DECODE[(b - 0x80) as usize] {
                '\0' => c,
                v => v,
            },
            _ => c,
        })
        .collect()
}

pub fn unicode_to_vni(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for_each_composed(s, |c| match find(c) {
        Some(v) => {
            out.push(cp1252_char(v.vni as u8));
            if v.vni > 0xFF {
                out.push(cp1252_char((v.vni >> 8) as u8));
            }
        }
        None => out.push(c),
    });
    out
}

pub fn vni_to_unicode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let Some(b) = cp1252_byte(c) else {
            out.push(c);
            continue;
        };
        // A two-byte letter is a base byte (ASCII letter, or ơ/ư code) plus a
        // mark byte. Only pairs in the table match.
        let pair = chars
            .peek()
            .and_then(|&n| cp1252_byte(n))
            .filter(|&m| m >= 0x80)
            .and_then(|m| find_vni(u16::from(m) << 8 | u16::from(b)));
        if let Some(v) = pair {
            chars.next();
            out.push(v.ch);
            continue;
        }
        out.push(match find_vni(u16::from(b)) {
            Some(v) if b >= 0x80 => v.ch,
            _ => c,
        });
    }
    out
}

/// Converts UTF-16 `text[0..len]`. See `include/vikey_convert.h`.
///
/// # Safety
/// `text` must point to `len` readable units (or `len` is 0). `out_len` must be
/// writable or null.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_convert(
    kind: u32,
    text: *const u16,
    len: u32,
    out_len: *mut u32,
) -> *mut u16 {
    let convert: fn(&str) -> String = match kind {
        0 => remove_accents,
        1 => unicode_to_tcvn3,
        2 => tcvn3_to_unicode,
        3 => unicode_to_vni,
        4 => vni_to_unicode,
        _ => {
            if !out_len.is_null() {
                unsafe { *out_len = 0 };
            }
            return ptr::null_mut();
        }
    };
    let input = if text.is_null() || len == 0 {
        String::new()
    } else {
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(text, len as usize) })
    };
    let out: Box<[u16]> = convert(&input).encode_utf16().collect();
    if !out_len.is_null() {
        unsafe { *out_len = out.len() as u32 };
    }
    Box::into_raw(out).cast::<u16>()
}

/// Frees a buffer from `vk_convert`.
///
/// # Safety
/// `text` and `len` must be a pointer and length that `vk_convert` returned,
/// not yet freed. Null is a no-op.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn vk_string_free(text: *mut u16, len: u32) {
    if text.is_null() {
        return;
    }
    drop(unsafe { Box::from_raw(ptr::slice_from_raw_parts_mut(text, len as usize)) });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_letters() -> String {
        VN_CHARS.iter().map(|v| v.ch).filter(|c| !c.is_uppercase()).collect()
    }

    #[test]
    fn tcvn3_round_trip() {
        let text = format!("Tiếng Việt: {} ĂÂÊÔƠƯĐ ABCXYZ 0-9!", small_letters());
        assert_eq!(tcvn3_to_unicode(&unicode_to_tcvn3(&text)), text);
    }

    #[test]
    fn vni_round_trip() {
        let all: String = VN_CHARS.iter().map(|v| v.ch).collect();
        let text = format!("Tiếng Việt: {all} 0-9!");
        assert_eq!(vni_to_unicode(&unicode_to_vni(&text)), text);
    }

    #[test]
    fn tcvn3_known_bytes() {
        // TCVN3 row "a" in vnconv: á = 0xB8, â = 0xA9, Â = 0xA2, đ = 0xAE.
        assert_eq!(unicode_to_tcvn3("á"), "\u{B8}");
        assert_eq!(unicode_to_tcvn3("â"), "\u{A9}");
        assert_eq!(unicode_to_tcvn3("Â"), "\u{A2}");
        assert_eq!(unicode_to_tcvn3("đĐ"), "\u{AE}\u{A7}");
        assert_eq!(unicode_to_tcvn3("ự"), "\u{F9}");
        assert_eq!(tcvn3_to_unicode("\u{B8}\u{AE}"), "áđ");
    }

    #[test]
    fn tcvn3_toned_capital_uses_small_code() {
        assert_eq!(unicode_to_tcvn3("Ấ"), unicode_to_tcvn3("ấ"));
        assert_eq!(tcvn3_to_unicode(&unicode_to_tcvn3("Ấ")), "ấ");
    }

    #[test]
    fn vni_known_bytes() {
        // VNI-WIN in vnconv: á = 0xF961, Á = 0xD941, đ = 0xF1, ơ = 0xF4, ậ = 0xE461.
        assert_eq!(unicode_to_vni("á"), "aù");
        assert_eq!(unicode_to_vni("Á"), "AÙ");
        assert_eq!(unicode_to_vni("đ"), "ñ");
        assert_eq!(unicode_to_vni("ơ"), "ô");
        assert_eq!(unicode_to_vni("ậ"), "aä");
        assert_eq!(unicode_to_vni("ứ"), "öù");
        assert_eq!(vni_to_unicode("Vieät Nam"), "Việt Nam");
    }

    #[test]
    fn vni_lone_mark_byte_passes_through() {
        assert_eq!(vni_to_unicode("ù1"), "ù1");
    }

    #[test]
    fn cp1252_high_bytes() {
        assert_eq!(cp1252_char(0x80), '€');
        assert_eq!(cp1252_byte('€'), Some(0x80));
        assert_eq!(cp1252_byte('Ā'), None);
    }

    #[test]
    fn decomposed_input_composes() {
        // NFD of "ậ" is a + dot below + circumflex; "ơ" + acute is "ớ".
        assert_eq!(unicode_to_tcvn3("a\u{323}\u{302}"), unicode_to_tcvn3("ậ"));
        assert_eq!(unicode_to_vni("o\u{31B}\u{301}"), unicode_to_vni("ớ"));
        assert_eq!(remove_accents("Vie\u{302}\u{323}t"), "Viet");
        assert_eq!(remove_accents("x\u{301}"), "x\u{301}");
    }

    #[test]
    fn remove_accents_strips_marks() {
        assert_eq!(remove_accents("Tiếng Việt Đẹp"), "Tieng Viet Dep");
        assert_eq!(remove_accents("ăâêôơưđ ĂÂÊÔƠƯĐ"), "aaeooud AAEOOUD");
        assert_eq!(remove_accents("naïve 日本"), "naïve 日本");
    }

    #[test]
    fn ffi_convert_and_free() {
        let input: Vec<u16> = "Việt".encode_utf16().collect();
        let mut len = 0u32;
        unsafe {
            let p = vk_convert(0, input.as_ptr(), input.len() as u32, &mut len);
            assert!(!p.is_null());
            let out = String::from_utf16(std::slice::from_raw_parts(p, len as usize)).unwrap();
            assert_eq!(out, "Viet");
            vk_string_free(p, len);
            assert!(vk_convert(99, input.as_ptr(), input.len() as u32, &mut len).is_null());
            let p = vk_convert(1, ptr::null(), 0, &mut len);
            assert_eq!(len, 0);
            vk_string_free(p, len);
        }
    }

    #[test]
    fn ffi_invalid_utf16_is_lossy() {
        let input = [0xD800u16, 0x61];
        let mut len = 0u32;
        unsafe {
            let p = vk_convert(0, input.as_ptr(), 2, &mut len);
            let out = String::from_utf16(std::slice::from_raw_parts(p, len as usize)).unwrap();
            assert_eq!(out, "\u{FFFD}a");
            vk_string_free(p, len);
        }
    }
}
