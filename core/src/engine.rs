//! Vietnamese composition engine.
//!
//! The engine tracks the word under the cursor as a list of letters plus one
//! tone. After each key it renders the word again and returns the smallest
//! edit (backspaces + replacement text) that turns the previously shown text
//! into the new text. When the new text is exactly what the app would show
//! anyway, it returns `None` so the host lets the original key through.
//!
//! A word break is any key that is not a word letter. On a break the engine
//! can rewrite the finished word, in this order:
//! 1. Macro: the typed keys of the word equal a macro key. The word becomes
//!    the macro text.
//! 2. Restore: the shown word differs from its typed keys, has a vowel, saw
//!    no undo, and cannot be a Vietnamese syllable. The word becomes its
//!    typed keys ("text" shows "tẽt" while typing, then "text").
//!
//! Neither applies to a word that lost a letter to backspace, because its
//! typed keys no longer describe it. Restore also skips a word that went
//! through an undo ("ass" -> "as"): the user already chose the shown text.
//! So "class" stays "clas"; type the extra key to undo, as in plain Telex
//! ("classs" gives "class"). Break edits set `replay`, because the break key
//! itself must still reach the app.
//!
//! A backspace right after a printable break key (space, punctuation)
//! deletes that key and makes the word before it current again, so the user
//! can keep composing it ("vieet", space, backspace, "j" gives "việt").

use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    Telex,
    Vni,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Edit {
    pub backspaces: usize,
    pub text: String,
    /// The host delivers the original key after the edit. False: the edit
    /// already contains the effect of the key.
    pub replay: bool,
}

/// Longest word the engine composes. Longer runs pass through untouched and
/// get no macro and no restore.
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
    /// then takes shape keys literally until it shrinks back to this length.
    raw_at: Option<usize>,
    /// While `raw_at` is set, tone keys are literal too. Only a tone undo
    /// sets this, so "booongs" still gives "boóng".
    raw_tones: bool,
    /// Keys typed for this word, exactly as typed (case included).
    keys: Vec<char>,
    /// A backspace removed a letter, so `keys` no longer describe the word.
    edited: bool,
}

impl Word {
    /// The word as plain `keys`. It takes keys literally until a backspace
    /// shrinks it, like a word after an undo.
    fn literal(keys: Vec<char>) -> Self {
        Word {
            letters: keys.iter().map(|&c| Letter::literal(c)).collect(),
            tone: Tone::None,
            raw_at: Some(keys.len()),
            raw_tones: true,
            keys,
            edited: false,
        }
    }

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
        let n = self.letters.len();
        self.letters
            .iter()
            .enumerate()
            .map(|(i, l)| {
                // Open "ươ" does not exist ("thuở", "huơ"). The "u" shows its
                // horn once a final or i/u follows ("thương", "người").
                let open_uo = i + 2 == n
                    && l.base == 'u'
                    && l.mark == Mark::Horn
                    && self.letters[i + 1].base == 'o'
                    && self.letters[i + 1].mark == Mark::Horn;
                let l = if open_uo { Letter { mark: Mark::None, ..*l } } else { *l };
                l.render(if Some(i) == pos { self.tone } else { Tone::None })
            })
            .collect()
    }

    // Each modifier returns true when it consumed the key. On false the caller
    // appends the key as a literal letter. With `free` false, a shape key
    // acts only on the last letter of the word (or the "uo" pair that ends
    // it); otherwise it acts on the vowel run wherever it is.

    fn apply_tone(&mut self, tone: Tone) -> bool {
        if vowel_span(&self.letters).is_none() {
            return false;
        }
        if self.tone == tone {
            self.tone = Tone::None;
            self.mark_raw();
            self.raw_tones = true;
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

    fn apply_circumflex(&mut self, target: impl Fn(char) -> bool, free: bool) -> bool {
        let Some((s, e)) = vowel_span(&self.letters) else {
            return false;
        };
        let found = if free {
            (s..e).rev().find(|&i| target(self.letters[i].base))
        } else {
            Some(e - 1).filter(|&i| e == self.letters.len() && target(self.letters[i].base))
        };
        let Some(i) = found else {
            return false;
        };
        if self.letters[i].mark == Mark::Circumflex {
            self.letters[i].mark = Mark::None;
            self.mark_raw();
            return false;
        }
        // Only âu ây êu ôi exist, so "ngoeo" and "ngoao" keep a plain "o".
        if let Some(next) = self.letters[i + 1..e].first() {
            let pair = (self.letters[i].base, next.base);
            if !matches!(pair, ('a', 'u' | 'y') | ('e', 'u') | ('o', 'i')) {
                return false;
            }
        }
        self.letters[i].mark = Mark::Circumflex;
        true
    }

    fn hook_targets(&self, horn: bool, breve: bool, free: bool) -> Vec<usize> {
        let Some((s, e)) = vowel_span(&self.letters) else {
            return Vec::new();
        };
        let b = |i: usize| self.letters[i].base;
        if !free {
            if e != self.letters.len() {
                return Vec::new();
            }
            let last = e - 1;
            if horn {
                // `e - s >= 2` keeps the "u" of "qu" out: "quo" + w is "quơ".
                if e - s >= 2 && b(last - 1) == 'u' && b(last) == 'o' {
                    return vec![last - 1, last];
                }
                if matches!(b(last), 'u' | 'o') {
                    return vec![last];
                }
            }
            if breve && b(last) == 'a' {
                return vec![last];
            }
            return Vec::new();
        }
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
    fn apply_hook(&mut self, horn: bool, breve: bool, free: bool) -> bool {
        let targets = self.hook_targets(horn, breve, free);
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

    /// The stroke goes on a leading "d". Strict: the word is that "d" alone.
    fn apply_stroke(&mut self, free: bool) -> bool {
        if !free && self.letters.len() != 1 {
            return false;
        }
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

/// A break key after which a backspace may reopen the previous word: one
/// printable character (space, punctuation). Control keys (Return, Tab,
/// arrows as ASCII 0x1C-0x1F) and the private-use function key codes
/// (arrows as U+F700...) do not qualify.
fn reopens_word(c: char) -> bool {
    !c.is_control() && !('\u{E000}'..='\u{F8FF}').contains(&c)
}

/// Edit that turns `old` into `new`, keeping their common prefix.
fn diff(old: &[char], new: &[char], replay: bool) -> Edit {
    let common = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    Edit {
        backspaces: old.len() - common,
        text: new[common..].iter().collect(),
        replay,
    }
}

pub struct Engine {
    method: Method,
    modern_tone: bool,
    restore_english: bool,
    brackets: bool,
    free_marking: bool,
    /// Typed keys -> replacement text.
    macros: HashMap<String, String>,
    /// Restore keeps a word when this returns true. Tests swap in a small
    /// fixed set so they do not depend on the dictionary.
    is_valid: fn(&str) -> bool,
    word: Word,
    /// What the engine believes the app shows for the current word.
    shown: Vec<char>,
    /// The current run is longer than `MAX_WORD`; pass keys until a break.
    skip: bool,
    /// The word before the last break and what the app shows for it. Set only
    /// by a break that `reopens_word`; every key clears it. The current word
    /// is empty while it is set.
    prev: Option<(Word, Vec<char>)>,
}

impl Engine {
    pub fn new(method: Method, modern_tone: bool) -> Self {
        Engine {
            method,
            modern_tone,
            restore_english: true,
            brackets: false,
            free_marking: true,
            macros: HashMap::new(),
            is_valid: crate::syllable::could_be_syllable,
            word: Word::default(),
            shown: Vec::new(),
            skip: false,
            prev: None,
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

    pub fn set_restore_english(&mut self, on: bool) {
        self.restore_english = on;
    }

    /// Telex only: "[" "]" "{" "}" type ơ ư Ơ Ư. Off: they are word breaks.
    pub fn set_brackets(&mut self, on: bool) {
        self.brackets = on;
        self.reset();
    }

    pub fn set_free_marking(&mut self, on: bool) {
        self.free_marking = on;
    }

    pub fn clear_macros(&mut self) {
        self.macros.clear();
    }

    /// A macro matches the typed keys of one word, so a key that contains a
    /// non-word character (space, punctuation, a Telex digit) never matches.
    pub fn add_macro(&mut self, key: &str, text: &str) {
        if !key.is_empty() {
            self.macros.insert(key.to_owned(), text.to_owned());
        }
    }

    /// Forget the current word and the saved previous word. Call on cursor
    /// moves, clicks and shortcuts.
    pub fn reset(&mut self) {
        self.word = Word::default();
        self.shown.clear();
        self.skip = false;
        self.prev = None;
    }

    pub fn key(&mut self, c: char) -> Option<Edit> {
        self.prev = None;
        if !self.is_word_char(c) {
            return self.word_break(c);
        }
        if self.skip {
            return None;
        }
        if self.word.letters.len() >= MAX_WORD {
            self.skip = true;
            return None;
        }
        self.word.keys.push(c);
        if let Some(letter) = self.bracket_letter(c) {
            self.word.letters.push(letter);
        } else {
            let consumed = self.transform(c);
            if !consumed {
                self.word.letters.push(Letter::literal(c));
            }
        }
        let mut expected = self.shown.clone();
        expected.push(c);
        self.sync(expected)
    }

    pub fn backspace(&mut self) -> Option<Edit> {
        if let Some((word, shown)) = self.prev.take() {
            // The key deletes the break character; the word is current again.
            self.word = word;
            self.shown = shown;
            return None;
        }
        if self.skip {
            return None;
        }
        if self.word.letters.is_empty() {
            self.reset();
            return None;
        }
        let tone_at = self.word.tone_pos(self.modern_tone);
        self.word.letters.pop();
        self.word.edited = true;
        let len = self.word.letters.len();
        if tone_at == Some(len) || vowel_span(&self.word.letters).is_none() {
            self.word.tone = Tone::None;
        }
        if self.word.raw_at.is_some_and(|r| len <= r) {
            self.word.raw_at = None;
            self.word.raw_tones = false;
        }
        if len == 0 {
            self.reset();
            return None;
        }
        let mut expected = self.shown.clone();
        expected.pop();
        self.sync(expected)
    }

    fn is_word_char(&self, c: char) -> bool {
        c.is_ascii_alphabetic()
            || match self.method {
                Method::Vni => c.is_ascii_digit(),
                Method::Telex => self.brackets && matches!(c, '[' | ']' | '{' | '}'),
            }
    }

    fn bracket_letter(&self, c: char) -> Option<Letter> {
        if self.method != Method::Telex || !self.brackets {
            return None;
        }
        let (base, upper) = match c {
            '[' => ('o', false),
            '{' => ('o', true),
            ']' => ('u', false),
            '}' => ('u', true),
            _ => return None,
        };
        Some(Letter { base, mark: Mark::Horn, upper, from_w: false })
    }

    /// Ends the current word. Returns the macro or restore edit, if any.
    fn word_break(&mut self, c: char) -> Option<Edit> {
        let word = std::mem::take(&mut self.word);
        let shown = std::mem::take(&mut self.shown);
        if std::mem::replace(&mut self.skip, false) || word.letters.is_empty() {
            return None;
        }
        let reopen = reopens_word(c);
        if !word.edited {
            if !self.macros.is_empty() {
                let keys: String = word.keys.iter().collect();
                if let Some(text) = self.macros.get(&keys) {
                    // The engine cannot rebuild letters from arbitrary text, so
                    // a backspace does not reopen an expanded macro.
                    let new: Vec<char> = text.chars().collect();
                    return (new != shown).then(|| diff(&shown, &new, true));
                }
            }
            // A word with no vowel only changed by "dd" -> "đ" ("đc", "đt"):
            // a Vietnamese abbreviation, not English.
            if self.restore_english
                && word.raw_at.is_none()
                && word.keys != shown
                && vowel_span(&word.letters).is_some()
                && !(self.is_valid)(&shown.iter().collect::<String>())
            {
                let edit = diff(&shown, &word.keys, true);
                if reopen {
                    let keys = word.keys;
                    self.prev = Some((Word::literal(keys.clone()), keys));
                }
                return Some(edit);
            }
        }
        if reopen {
            self.prev = Some((word, shown));
        }
        None
    }

    fn transform(&mut self, c: char) -> bool {
        let free = self.free_marking;
        let w = &mut self.word;
        if w.raw_at.is_some() {
            let tone_key = match self.method {
                Method::Telex => matches!(c.to_ascii_lowercase(), 's' | 'f' | 'r' | 'x' | 'j' | 'z'),
                Method::Vni => matches!(c, '0'..='5'),
            };
            if !tone_key || w.raw_tones {
                return false;
            }
        }
        match self.method {
            Method::Telex => match c.to_ascii_lowercase() {
                's' => w.apply_tone(Tone::Acute),
                'f' => w.apply_tone(Tone::Grave),
                'r' => w.apply_tone(Tone::Hook),
                'x' => w.apply_tone(Tone::Tilde),
                'j' => w.apply_tone(Tone::Dot),
                'z' => w.clear_tone(),
                k @ ('a' | 'e' | 'o') => w.apply_circumflex(|b| b == k, free),
                'd' => w.apply_stroke(free),
                'w' => {
                    if w.apply_hook(true, true, free) {
                        return true;
                    }
                    // `raw_at` is set when the hook just undid "ww".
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
                '6' => w.apply_circumflex(|b| matches!(b, 'a' | 'e' | 'o'), free),
                '7' => w.apply_hook(true, false, free),
                '8' => w.apply_hook(false, true, free),
                '9' => w.apply_stroke(free),
                _ => false,
            },
        }
    }

    fn sync(&mut self, expected: Vec<char>) -> Option<Edit> {
        let new = self.word.render(self.modern_tone);
        let edit = (new != expected).then(|| diff(&self.shown, &new, false));
        self.shown = new;
        edit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BS: char = '\u{8}';

    fn edit(backspaces: usize, text: &str, replay: bool) -> Option<Edit> {
        Some(Edit { backspaces, text: text.into(), replay })
    }

    /// Engine whose validator accepts every word, so restore never fires.
    fn engine(method: Method, modern: bool) -> Engine {
        let mut engine = Engine::new(method, modern);
        engine.is_valid = |_| true;
        engine
    }

    /// Engine whose validator knows only a few syllables. Like
    /// `could_be_syllable`, it accepts the untoned "viêt".
    fn restoring() -> Engine {
        let mut engine = Engine::new(Method::Telex, true);
        engine.is_valid = |w| matches!(w, "việt" | "viêt" | "tét" | "tớ" | "ơ" | "mưa");
        engine
    }

    /// Types `keys` into a fake text field and returns its content.
    /// `\u{8}` is backspace.
    fn run(engine: &mut Engine, keys: &str) -> String {
        let mut screen: Vec<char> = Vec::new();
        for c in keys.chars() {
            let edit = if c == BS { engine.backspace() } else { engine.key(c) };
            let pass = match edit {
                None => true,
                Some(e) => {
                    screen.truncate(screen.len() - e.backspaces);
                    screen.extend(e.text.chars());
                    e.replay
                }
            };
            if pass {
                if c == BS {
                    screen.pop();
                } else {
                    screen.push(c);
                }
            }
        }
        screen.into_iter().collect()
    }

    fn telex(keys: &str) -> String {
        run(&mut engine(Method::Telex, true), keys)
    }

    fn telex_old(keys: &str) -> String {
        run(&mut engine(Method::Telex, false), keys)
    }

    fn vni(keys: &str) -> String {
        run(&mut engine(Method::Vni, true), keys)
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
            ("tana", "tân"),
            // An undone shape still takes a tone.
            ("booongs", "boóng"),
            ("booosng", "boóng"),
            // ô before e or a does not exist.
            ("ngoeoj", "ngoẹo"),
            ("ngoaos", "ngoáo"),
            ("khoeo", "khoeo"),
            ("tieue", "tiêu"),
            // Open "uơ"; the horn on "u" appears once the word goes on.
            ("thuowr", "thuở"),
            ("huow", "huơ"),
            ("huowng", "hương"),
            ("nguowif", "người"),
            ("huowng\u{8}\u{8}", "huơ"),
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
        let mut engine = engine(Method::Telex, false);
        assert_eq!(engine.key('t'), None);
        assert_eq!(engine.key('o'), None);
        assert_eq!(engine.key('a'), None);
        assert_eq!(engine.key('s'), edit(2, "óa", false));
        assert_eq!(engine.key('n'), edit(2, "oán", false));
    }

    #[test]
    fn plain_keys_pass_through() {
        let mut engine = engine(Method::Telex, true);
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
            ("thuo73", "thuở"),
            ("huo7", "huơ"),
        ];
        for (keys, want) in cases {
            assert_eq!(vni(keys), want, "keys {keys:?}");
        }
    }

    #[test]
    fn long_runs_pass_through() {
        let keys = "a".repeat(MAX_WORD) + "s";
        let mut engine = engine(Method::Vni, true);
        for c in keys.chars() {
            assert_eq!(engine.key(c), None);
        }
        assert_eq!(engine.key(' '), None);
        assert_eq!(engine.key('a'), None);
        assert_eq!(engine.key('1'), edit(1, "á", false));
    }

    #[test]
    fn restore_puts_back_typed_keys_of_invalid_words() {
        let cases = [
            ("text ", "text "),
            ("Text.", "Text."),
            ("wow\r", "wow\r"),
            ("wow ", "wow "),
            ("vieetj ", "việt "),
            ("vieet ", "viêt "),
            ("test ", "tét "),
            ("muwa ", "mưa "),
            // An undo means the user chose the shown text.
            ("ass ", "as "),
            ("classs ", "class "),
            ("tesst ", "test "),
            ("class ", "clas "),
            // No vowel: only "dd" changed it, so it is an abbreviation.
            ("ddc ", "đc "),
            // A backspace inside the word turns restore off for it.
            ("text\u{8} ", "tẽ "),
            // The word ends at the break; the next word starts fresh.
            ("text as", "text á"),
        ];
        for (keys, want) in cases {
            assert_eq!(run(&mut restoring(), keys), want, "keys {keys:?}");
        }
    }

    #[test]
    fn restore_edit_replays_the_break_key() {
        let mut engine = restoring();
        for c in "tex".chars() {
            engine.key(c);
        }
        assert_eq!(engine.key('t'), None);
        assert_eq!(engine.key(' '), edit(2, "ext", true));
    }

    #[test]
    fn restore_can_be_turned_off() {
        let mut engine = restoring();
        engine.set_restore_english(false);
        assert_eq!(run(&mut engine, "text "), "tẽt ");
    }

    #[test]
    fn macros_expand_typed_keys() {
        let mut engine = restoring();
        engine.add_macro("vn", "Việt Nam");
        engine.add_macro("vieet", "nope");
        engine.add_macro("vieet", "Việt");
        // Macros win over restore.
        engine.add_macro("class", "lớp");
        assert_eq!(run(&mut engine, "vn vieet class Vn "), "Việt Nam Việt lớp Vn ");

        let mut engine = restoring();
        engine.add_macro("vn", "Việt Nam");
        for c in "vn".chars() {
            engine.key(c);
        }
        assert_eq!(engine.key('.'), edit(2, "Việt Nam", true));

        engine.clear_macros();
        assert_eq!(run(&mut engine, "vn "), "vn ");
    }

    #[test]
    fn macro_is_not_reopened_by_backspace() {
        let mut engine = restoring();
        engine.add_macro("vn", "Việt Nam");
        assert_eq!(run(&mut engine, "vn \u{8}s"), "Việt Nams");
    }

    #[test]
    fn backspace_after_break_reopens_the_word() {
        let cases = [
            ("vieet \u{8}j", "việt"),
            ("vieet,\u{8}j", "việt"),
            ("vieet \u{8}\u{8}", "viê"),
            // Any other key in between clears the saved word.
            ("vieet .\u{8}\u{8}j", "viêtj"),
            ("vieet a\u{8}\u{8}j", "viêtj"),
            // Return is not a printable break.
            ("vieet\r\u{8}j", "viêtj"),
        ];
        for (keys, want) in cases {
            assert_eq!(telex(keys), want, "keys {keys:?}");
        }
        // A restored word reopens as its typed keys.
        assert_eq!(run(&mut restoring(), "text \u{8}s "), "texts ");
        // A word kept after an undo reopens as shown.
        assert_eq!(run(&mut restoring(), "classs \u{8}es "), "classes ");
        assert_eq!(run(&mut restoring(), "vieet \u{8}j"), "việt");
    }

    #[test]
    fn reset_forgets_the_saved_word() {
        let mut engine = engine(Method::Telex, true);
        run(&mut engine, "vieet ");
        engine.reset();
        assert_eq!(engine.backspace(), None);
        assert_eq!(engine.key('j'), None);
    }

    #[test]
    fn brackets_type_horned_vowels() {
        let mut on = engine(Method::Telex, true);
        on.set_brackets(true);
        assert_eq!(run(&mut on, "t[s ] {} t]f"), "tớ ư ƠƯ từ");
        assert_eq!(telex("t[s"), "t[s");
        let mut vni = engine(Method::Vni, true);
        vni.set_brackets(true);
        assert_eq!(run(&mut vni, "t[1"), "t[1");
    }

    #[test]
    fn strict_marking_acts_on_the_last_letter_only() {
        let cases = [
            ("tana", "tana"),
            ("taan", "tân"),
            ("tasn", "tán"),
            ("didd", "didd"),
            ("ddi", "đi"),
            ("muaw", "muă"),
            ("muwa", "mưa"),
            ("huow", "huơ"),
            ("huowng", "hương"),
            ("huongw", "huongw"),
            ("quow", "quơ"),
            ("hoawcj", "hoặc"),
            ("dduowcj", "được"),
            ("nguyeenx", "nguyễn"),
            ("aaa", "aa"),
        ];
        for (keys, want) in cases {
            let mut engine = engine(Method::Telex, true);
            engine.set_free_marking(false);
            assert_eq!(run(&mut engine, keys), want, "telex {keys:?}");
        }
        let cases = [("tan6", "tan6"), ("ta6n", "tân"), ("d9", "đ"), ("di9", "di9"), ("tu7", "tư")];
        for (keys, want) in cases {
            let mut engine = engine(Method::Vni, true);
            engine.set_free_marking(false);
            assert_eq!(run(&mut engine, keys), want, "vni {keys:?}");
        }
    }
}
