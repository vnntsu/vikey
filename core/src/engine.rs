//! Vietnamese composition engine.
//!
//! The engine tracks the word under the cursor as a list of letters plus one
//! tone. After each key it renders the word again and returns the smallest
//! edit (backspaces + replacement text) that turns the previously shown text
//! into the new text. When the new text is exactly what the app would show
//! anyway, it returns `None` so the host lets the original key through.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    Telex,
    Vni,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Edit {
    pub backspaces: usize,
    pub text: String,
}

/// Longest word the engine composes. Longer runs pass through untouched.
pub const MAX_WORD: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    None,
    Circumflex,
    Breve,
    Horn,
    Stroke,
}

/// Discriminants index the tone columns of `VOWELS`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Tone {
    #[default]
    None = 0,
    Acute = 1,
    Grave = 2,
    Hook = 3,
    Tilde = 4,
    Dot = 5,
}

const VOWELS: [(char, Mark, &str); 12] = [
    ('a', Mark::None, "aáàảãạ"),
    ('a', Mark::Breve, "ăắằẳẵặ"),
    ('a', Mark::Circumflex, "âấầẩẫậ"),
    ('e', Mark::None, "eéèẻẽẹ"),
    ('e', Mark::Circumflex, "êếềểễệ"),
    ('i', Mark::None, "iíìỉĩị"),
    ('o', Mark::None, "oóòỏõọ"),
    ('o', Mark::Circumflex, "ôốồổỗộ"),
    ('o', Mark::Horn, "ơớờởỡợ"),
    ('u', Mark::None, "uúùủũụ"),
    ('u', Mark::Horn, "ưứừửữự"),
    ('y', Mark::None, "yýỳỷỹỵ"),
];

#[derive(Clone, Copy, Debug)]
struct Letter {
    /// Lowercase ASCII key that produced the letter.
    base: char,
    mark: Mark,
    upper: bool,
    /// Telex `w` typed with no vowel before it ("w" -> "ư").
    from_w: bool,
}

impl Letter {
    fn literal(c: char) -> Self {
        Letter {
            base: c.to_ascii_lowercase(),
            mark: Mark::None,
            upper: c.is_ascii_uppercase(),
            from_w: false,
        }
    }

    fn is_vowel(&self) -> bool {
        matches!(self.base, 'a' | 'e' | 'i' | 'o' | 'u' | 'y')
    }

    fn render(&self, tone: Tone) -> char {
        let c = if self.is_vowel() {
            VOWELS
                .iter()
                .find(|(b, m, _)| *b == self.base && *m == self.mark)
                .and_then(|(_, _, forms)| forms.chars().nth(tone as usize))
                .unwrap_or(self.base)
        } else if self.base == 'd' && self.mark == Mark::Stroke {
            'đ'
        } else {
            self.base
        };
        if self.upper {
            c.to_uppercase().next().unwrap_or(c)
        } else {
            c
        }
    }
}

/// Half-open range of the last vowel run, without the `u` of "qu" and the
/// `i` of "gi" when another vowel follows them.
fn vowel_span(letters: &[Letter]) -> Option<(usize, usize)> {
    let end = letters.iter().rposition(Letter::is_vowel)? + 1;
    let mut start = letters[..end]
        .iter()
        .rposition(|l| !l.is_vowel())
        .map_or(0, |i| i + 1);
    if start == 1 && end - start > 1 {
        let (first, second) = (letters[0].base, letters[1]);
        let glide = (first == 'q' && second.base == 'u') || (first == 'g' && second.base == 'i');
        if glide && second.mark == Mark::None {
            start = 2;
        }
    }
    Some((start, end))
}

#[derive(Default)]
struct Word {
    letters: Vec<Letter>,
    tone: Tone,
    /// Set when the user undid a transformation (e.g. "ass" -> "as"). The word
    /// then takes keys literally until it shrinks back to this length.
    raw_at: Option<usize>,
}

impl Word {
    fn mark_raw(&mut self) {
        self.raw_at = Some(self.letters.len());
    }

    /// Index of the vowel that carries the tone.
    fn tone_pos(&self, modern: bool) -> Option<usize> {
        let (s, e) = vowel_span(&self.letters)?;
        let cluster = &self.letters[s..e];
        // A shaped vowel (â ê ô ơ ă ư) always takes the tone; in "ươ" it is ơ.
        if let Some(i) = cluster.iter().rposition(|l| l.mark != Mark::None) {
            return Some(s + i);
        }
        Some(match cluster.len() {
            1 => s,
            2 => {
                let closed = e < self.letters.len();
                let modern_pair = matches!(
                    (cluster[0].base, cluster[1].base),
                    ('o', 'a') | ('o', 'e') | ('u', 'y')
                );
                if closed || (modern && modern_pair) {
                    s + 1
                } else {
                    s
                }
            }
            _ => s + 1,
        })
    }

    fn render(&self, modern: bool) -> Vec<char> {
        let pos = match self.tone {
            Tone::None => None,
            _ => self.tone_pos(modern),
        };
        self.letters
            .iter()
            .enumerate()
            .map(|(i, l)| l.render(if Some(i) == pos { self.tone } else { Tone::None }))
            .collect()
    }

    // Each modifier returns true when it consumed the key. On false the caller
    // appends the key as a literal letter.

    fn apply_tone(&mut self, tone: Tone) -> bool {
        if vowel_span(&self.letters).is_none() {
            return false;
        }
        if self.tone == tone {
            self.tone = Tone::None;
            self.mark_raw();
            return false;
        }
        self.tone = tone;
        true
    }

    fn clear_tone(&mut self) -> bool {
        let had = self.tone != Tone::None;
        self.tone = Tone::None;
        had
    }

    fn apply_circumflex(&mut self, target: impl Fn(char) -> bool) -> bool {
        let Some((s, e)) = vowel_span(&self.letters) else {
            return false;
        };
        let Some(i) = (s..e).rev().find(|&i| target(self.letters[i].base)) else {
            return false;
        };
        if self.letters[i].mark == Mark::Circumflex {
            self.letters[i].mark = Mark::None;
            self.mark_raw();
            return false;
        }
        self.letters[i].mark = Mark::Circumflex;
        true
    }

    fn hook_targets(&self, horn: bool, breve: bool) -> Vec<usize> {
        let Some((s, e)) = vowel_span(&self.letters) else {
            return Vec::new();
        };
        let b = |i: usize| self.letters[i].base;
        if horn {
            if let Some(i) = (s..e - 1).find(|&i| b(i) == 'u' && b(i + 1) == 'o') {
                return vec![i, i + 1];
            }
            if let Some(i) = (s..e).find(|&i| b(i) == 'u') {
                return vec![i];
            }
            // "oa" + w is "oă" (hoặc), not "ơa".
            if let Some(i) = (s..e).find(|&i| b(i) == 'o' && !(i + 1 < e && b(i + 1) == 'a')) {
                return vec![i];
            }
        }
        if breve {
            if let Some(i) = (s..e).find(|&i| b(i) == 'a') {
                return vec![i];
            }
        }
        Vec::new()
    }

    /// Horn (ư ơ) and breve (ă).
    fn apply_hook(&mut self, horn: bool, breve: bool) -> bool {
        let targets = self.hook_targets(horn, breve);
        if targets.is_empty() {
            return false;
        }
        let mark_for = |l: &Letter| if l.base == 'a' { Mark::Breve } else { Mark::Horn };
        if targets.iter().all(|&i| self.letters[i].mark == mark_for(&self.letters[i])) {
            if let Some(&i) = targets.iter().find(|&&i| self.letters[i].from_w) {
                // "ww": drop the "ư" that the first w made; the caller adds "w".
                self.letters.remove(i);
            } else {
                for &i in &targets {
                    self.letters[i].mark = Mark::None;
                }
            }
            self.mark_raw();
            return false;
        }
        for &i in &targets {
            self.letters[i].mark = mark_for(&self.letters[i]);
        }
        true
    }

    fn apply_stroke(&mut self) -> bool {
        let Some(mark) = self.letters.first().filter(|l| l.base == 'd').map(|l| l.mark) else {
            return false;
        };
        if mark == Mark::Stroke {
            self.letters[0].mark = Mark::None;
            self.mark_raw();
            return false;
        }
        self.letters[0].mark = Mark::Stroke;
        true
    }
}

pub struct Engine {
    method: Method,
    modern_tone: bool,
    word: Word,
    /// What the engine believes the app shows for the current word.
    shown: Vec<char>,
    /// The current run is longer than `MAX_WORD`; pass keys until a break.
    skip: bool,
}

impl Engine {
    pub fn new(method: Method, modern_tone: bool) -> Self {
        Engine {
            method,
            modern_tone,
            word: Word::default(),
            shown: Vec::new(),
            skip: false,
        }
    }

    pub fn set_method(&mut self, method: Method) {
        self.method = method;
        self.reset();
    }

    pub fn set_modern_tone(&mut self, modern: bool) {
        self.modern_tone = modern;
        self.reset();
    }

    /// Forget the current word. Call on cursor moves, clicks and shortcuts.
    pub fn reset(&mut self) {
        self.word = Word::default();
        self.shown.clear();
        self.skip = false;
    }

    pub fn key(&mut self, c: char) -> Option<Edit> {
        let in_word = c.is_ascii_alphabetic() || (self.method == Method::Vni && c.is_ascii_digit());
        if !in_word {
            self.reset();
            return None;
        }
        if self.skip {
            return None;
        }
        if self.word.letters.len() >= MAX_WORD {
            self.skip = true;
            return None;
        }
        let consumed = self.word.raw_at.is_none() && self.transform(c);
        if !consumed {
            self.word.letters.push(Letter::literal(c));
        }
        let mut expected = self.shown.clone();
        expected.push(c);
        self.sync(expected)
    }

    pub fn backspace(&mut self) -> Option<Edit> {
        if self.skip {
            return None;
        }
        if self.word.letters.is_empty() {
            self.reset();
            return None;
        }
        let tone_at = self.word.tone_pos(self.modern_tone);
        self.word.letters.pop();
        let len = self.word.letters.len();
        if tone_at == Some(len) || vowel_span(&self.word.letters).is_none() {
            self.word.tone = Tone::None;
        }
        if self.word.raw_at.is_some_and(|r| len <= r) {
            self.word.raw_at = None;
        }
        if len == 0 {
            self.reset();
            return None;
        }
        let mut expected = self.shown.clone();
        expected.pop();
        self.sync(expected)
    }

    fn transform(&mut self, c: char) -> bool {
        let w = &mut self.word;
        match self.method {
            Method::Telex => match c.to_ascii_lowercase() {
                's' => w.apply_tone(Tone::Acute),
                'f' => w.apply_tone(Tone::Grave),
                'r' => w.apply_tone(Tone::Hook),
                'x' => w.apply_tone(Tone::Tilde),
                'j' => w.apply_tone(Tone::Dot),
                'z' => w.clear_tone(),
                k @ ('a' | 'e' | 'o') => w.apply_circumflex(|b| b == k),
                'd' => w.apply_stroke(),
                'w' => {
                    if w.apply_hook(true, true) {
                        return true;
                    }
                    if w.raw_at.is_some() || vowel_span(&w.letters).is_some() {
                        return false;
                    }
                    w.letters.push(Letter {
                        base: 'u',
                        mark: Mark::Horn,
                        upper: c.is_ascii_uppercase(),
                        from_w: true,
                    });
                    true
                }
                _ => false,
            },
            Method::Vni => match c {
                '1' => w.apply_tone(Tone::Acute),
                '2' => w.apply_tone(Tone::Grave),
                '3' => w.apply_tone(Tone::Hook),
                '4' => w.apply_tone(Tone::Tilde),
                '5' => w.apply_tone(Tone::Dot),
                '0' => w.clear_tone(),
                '6' => w.apply_circumflex(|b| matches!(b, 'a' | 'e' | 'o')),
                '7' => w.apply_hook(true, false),
                '8' => w.apply_hook(false, true),
                '9' => w.apply_stroke(),
                _ => false,
            },
        }
    }

    fn sync(&mut self, expected: Vec<char>) -> Option<Edit> {
        let new = self.word.render(self.modern_tone);
        if new == expected {
            self.shown = new;
            return None;
        }
        let common = self.shown.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let edit = Edit {
            backspaces: self.shown.len() - common,
            text: new[common..].iter().collect(),
        };
        self.shown = new;
        Some(edit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BS: char = '\u{8}';

    /// Types `keys` into a fake text field and returns its content.
    /// `\u{8}` is backspace.
    fn type_keys(method: Method, modern: bool, keys: &str) -> String {
        let mut engine = Engine::new(method, modern);
        let mut screen: Vec<char> = Vec::new();
        for c in keys.chars() {
            let edit = if c == BS { engine.backspace() } else { engine.key(c) };
            match edit {
                None if c == BS => {
                    screen.pop();
                }
                None => screen.push(c),
                Some(e) => {
                    screen.truncate(screen.len() - e.backspaces);
                    screen.extend(e.text.chars());
                }
            }
        }
        screen.into_iter().collect()
    }

    fn telex(keys: &str) -> String {
        type_keys(Method::Telex, true, keys)
    }

    fn telex_old(keys: &str) -> String {
        type_keys(Method::Telex, false, keys)
    }

    fn vni(keys: &str) -> String {
        type_keys(Method::Vni, true, keys)
    }

    #[test]
    fn telex_words() {
        let cases = [
            ("vieetj", "việt"),
            ("nguyeenx", "nguyễn"),
            ("dduowcj", "được"),
            ("Dduwowngf", "Đường"),
            ("tieengs", "tiếng"),
            ("quas", "quá"),
            ("gif", "gì"),
            ("giuwax", "giữa"),
            ("cuar", "của"),
            ("muwa", "mưa"),
            ("ruwowuj", "rượu"),
            ("hoawcj", "hoặc"),
            ("nhw", "như"),
            ("w", "ư"),
            ("VIEETJ NAM", "VIỆT NAM"),
            ("tieesng", "tiếng"),
            ("as as", "á á"),
            ("2024", "2024"),
        ];
        for (keys, want) in cases {
            assert_eq!(telex(keys), want, "keys {keys:?}");
        }
    }

    #[test]
    fn telex_undo_types_the_key_literally() {
        let cases = [
            ("ass", "as"),
            ("aaa", "aa"),
            ("ddd", "dd"),
            ("uww", "uw"),
            ("ww", "w"),
            ("classs", "class"),
            ("asz", "a"),
            ("az", "az"),
        ];
        for (keys, want) in cases {
            assert_eq!(telex(keys), want, "keys {keys:?}");
        }
    }

    #[test]
    fn tone_placement_styles() {
        let cases = [
            ("hoaf", "hoà", "hòa"),
            ("thuyr", "thuỷ", "thủy"),
            ("khoer", "khoẻ", "khỏe"),
            ("hoans", "hoán", "hoán"),
            ("toasn", "toán", "toán"),
            ("maf", "mà", "mà"),
            ("ngoaif", "ngoài", "ngoài"),
        ];
        for (keys, modern, old) in cases {
            assert_eq!(telex(keys), modern, "modern {keys:?}");
            assert_eq!(telex_old(keys), old, "old {keys:?}");
        }
    }

    #[test]
    fn tone_moves_when_letters_follow() {
        let mut engine = Engine::new(Method::Telex, false);
        assert_eq!(engine.key('t'), None);
        assert_eq!(engine.key('o'), None);
        assert_eq!(engine.key('a'), None);
        assert_eq!(engine.key('s'), Some(Edit { backspaces: 2, text: "óa".into() }));
        assert_eq!(engine.key('n'), Some(Edit { backspaces: 2, text: "oán".into() }));
    }

    #[test]
    fn plain_keys_pass_through() {
        let mut engine = Engine::new(Method::Telex, true);
        for c in "chao".chars() {
            assert_eq!(engine.key(c), None);
        }
    }

    #[test]
    fn backspace() {
        let cases = [
            ("tieengs\u{8}", "tiến"),
            ("tieengs\u{8}g", "tiếng"),
            ("hoaf\u{8}", "ho"),
            ("as\u{8}", ""),
            ("as\u{8}a", "a"),
            ("ass\u{8}s", "á"),
            ("\u{8}a", "a"),
        ];
        for (keys, want) in cases {
            assert_eq!(telex(keys), want, "keys {keys:?}");
        }
        // Old style: "toán" minus "n" moves the tone back to "o".
        assert_eq!(telex_old("toasn\u{8}"), "tóa");
    }

    #[test]
    fn vni_words() {
        let cases = [
            ("vie65t", "việt"),
            ("d9u7o7ng2", "đường"),
            ("d9uo7ng2", "đường"),
            ("nguye6n4", "nguyễn"),
            ("hoa2", "hoà"),
            ("a8n", "ăn"),
            ("u7", "ư"),
            ("a11", "a1"),
            ("2024", "2024"),
            ("a10", "a"),
        ];
        for (keys, want) in cases {
            assert_eq!(vni(keys), want, "keys {keys:?}");
        }
    }

    #[test]
    fn long_runs_pass_through() {
        let keys = "a".repeat(MAX_WORD) + "s";
        let mut engine = Engine::new(Method::Vni, true);
        for c in keys.chars() {
            assert_eq!(engine.key(c), None);
        }
        assert_eq!(engine.key(' '), None);
        assert_eq!(engine.key('a'), None);
        assert_eq!(engine.key('1'), Some(Edit { backspaces: 1, text: "á".into() }));
    }
}
