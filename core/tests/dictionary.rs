//! Types every corpus syllable the way a user does and checks the screen.
//!
//! Each syllable runs through Telex and VNI, with modern and old tone
//! placement. Shape keys follow their vowel ("aa", "ow", "dd", "a6"). The tone
//! key comes last; Telex also tries it right after the vowels, before the
//! final consonants. No word-break key is typed, so restore never runs.

use vikey_core::{Engine, Method};

const CORPUS: &str = include_str!("../data/syllables.txt");

/// Toned forms of each vowel. Column index is the tone: none, acute, grave,
/// hook, tilde, dot.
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

const TELEX_TONES: [&str; 6] = ["", "s", "f", "r", "x", "j"];
const VNI_TONES: [&str; 6] = ["", "1", "2", "3", "4", "5"];

/// A syllable as toneless letters plus a tone index into `TONED` columns.
struct Syllable {
    letters: Vec<char>,
    tone: usize,
}

impl Syllable {
    fn parse(word: &str) -> Self {
        let mut tone = 0;
        let letters = word
            .chars()
            .map(|c| {
                for row in TONED {
                    if let Some(t) = row.chars().position(|v| v == c) {
                        if t != 0 {
                            assert_eq!(tone, 0, "two tones in {word}");
                            tone = t;
                        }
                        return row.chars().next().unwrap();
                    }
                }
                c
            })
            .collect();
        Syllable { letters, tone }
    }

    /// Index one past the last vowel.
    fn vowels_end(&self) -> usize {
        self.letters.iter().rposition(|&c| is_vowel(c)).unwrap() + 1
    }

    /// The tone-carrying vowel run: the last vowel run without the "u" of
    /// "qu" and the "i" of "gi" when another vowel follows them.
    fn cluster(&self) -> (usize, usize) {
        let l = &self.letters;
        let end = self.vowels_end();
        let mut start = l[..end].iter().rposition(|&c| !is_vowel(c)).map_or(0, |i| i + 1);
        if start == 1 && end - start > 1 && matches!((l[0], l[1]), ('q', 'u') | ('g', 'i')) {
            start = 2;
        }
        (start, end)
    }

    /// Standard tone placement. A shaped vowel takes the tone ("ơ" in "ươ").
    /// Otherwise a closed pair takes it on the second vowel, an open pair on
    /// the first, except open "oa", "oe", "uy" in modern style.
    fn render(&self, modern: bool) -> String {
        let mut out = self.letters.clone();
        if self.tone == 0 {
            return out.into_iter().collect();
        }
        let (s, e) = self.cluster();
        let cl = &self.letters[s..e];
        let pos = if let Some(i) = cl.iter().rposition(|c| "ăâêôơư".contains(*c)) {
            s + i
        } else {
            match cl.len() {
                1 => s,
                2 => {
                    let closed = e < self.letters.len();
                    let modern_pair = matches!((cl[0], cl[1]), ('o', 'a') | ('o', 'e') | ('u', 'y'));
                    if closed || (modern && modern_pair) { s + 1 } else { s }
                }
                _ => s + 1,
            }
        };
        let row = TONED.iter().find(|r| r.starts_with(out[pos])).unwrap();
        out[pos] = row.chars().nth(self.tone).unwrap();
        out.into_iter().collect()
    }

    /// Telex keys. `tone_early` puts the tone key right after the vowels.
    /// `uo_w` types "ươ" as "uow" instead of "uwow".
    fn telex(&self, tone_early: bool, uo_w: bool) -> String {
        let l = &self.letters;
        let mut keys = String::new();
        let mut i = 0;
        while i < l.len() {
            if uo_w && l[i] == 'ư' && l.get(i + 1) == Some(&'ơ') {
                keys.push_str("uow");
                i += 2;
            } else {
                let shaped = match l[i] {
                    'đ' => "dd",
                    'ă' => "aw",
                    'â' => "aa",
                    'ê' => "ee",
                    'ô' => "oo",
                    'ơ' => "ow",
                    'ư' => "uw",
                    // "oo" makes "ô"; a third "o" undoes it ("xooong" -> "xoong").
                    'o' if i > 0 && l[i - 1] == 'o' => "oo",
                    _ => "",
                };
                if shaped.is_empty() {
                    keys.push(l[i]);
                } else {
                    keys.push_str(shaped);
                }
                i += 1;
            }
            if tone_early && i == self.vowels_end() {
                keys.push_str(TELEX_TONES[self.tone]);
            }
        }
        if !tone_early {
            keys.push_str(TELEX_TONES[self.tone]);
        }
        keys
    }

    fn vni(&self) -> String {
        let mut keys = String::new();
        for &c in &self.letters {
            let shaped = match c {
                'đ' => "d9",
                'ă' => "a8",
                'â' => "a6",
                'ê' => "e6",
                'ô' => "o6",
                'ơ' => "o7",
                'ư' => "u7",
                _ => "",
            };
            if shaped.is_empty() {
                keys.push(c);
            } else {
                keys.push_str(shaped);
            }
        }
        keys.push_str(VNI_TONES[self.tone]);
        keys
    }
}

fn is_vowel(c: char) -> bool {
    "aăâeêioôơuưy".contains(c)
}

/// Types `keys` into a fake text field and returns its content.
fn type_keys(method: Method, modern: bool, keys: &str) -> String {
    let mut engine = Engine::new(method, modern);
    let mut screen: Vec<char> = Vec::new();
    for c in keys.chars() {
        match engine.key(c) {
            Some(edit) => {
                screen.truncate(screen.len().saturating_sub(edit.backspaces));
                screen.extend(edit.text.chars());
                if edit.replay {
                    screen.push(c);
                }
            }
            None => screen.push(c),
        }
    }
    screen.into_iter().collect()
}

#[test]
fn every_syllable_types_correctly() {
    let mut count = 0;
    let mut failures = Vec::new();
    for word in CORPUS.lines().filter(|l| !l.is_empty() && !l.starts_with('#')) {
        count += 1;
        let syllable = Syllable::parse(word);
        let mut cases = vec![
            (Method::Telex, syllable.telex(false, false)),
            (Method::Telex, syllable.telex(true, false)),
            (Method::Vni, syllable.vni()),
        ];
        if word.contains("ươ") {
            cases.push((Method::Telex, syllable.telex(false, true)));
        }
        cases.dedup();
        for modern in [true, false] {
            let want = syllable.render(modern);
            for (method, keys) in &cases {
                let got = type_keys(*method, modern, keys);
                if got != want {
                    let style = if modern { "modern" } else { "old" };
                    failures.push(format!("{method:?} {style} {keys:?}: got {got:?}, want {want:?}"));
                }
            }
        }
    }
    for line in failures.iter().take(50) {
        eprintln!("{line}");
    }
    assert!(failures.is_empty(), "{} cases failed over {count} syllables; first 50 above", failures.len());
}
