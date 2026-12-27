//! Pure key handling shared by the real TSF service and the settings playground.
use crate::lexicon::{self as lex, Candidate};

pub const PAGE: usize = 8;
pub const SHIFT: u32 = 1;
pub const CTRL: u32 = 2;
pub const ALT: u32 = 4;
pub const WIN: u32 = 8;
pub const CAPS: u32 = 16;
pub const UP: u32 = 32;
pub const REPEAT: u32 = 64;
pub const LANG_EN: u32 = 1;
pub const SIMPLIFIED: u32 = 2;
pub const NO_PREVIEW: u32 = 1 << 2;
pub const NO_FOLLOW: u32 = 1 << 3;
pub const NO_TRANSLATE: u32 = 1 << 4;
pub const NO_SPACE: u32 = 1 << 5;
pub const NO_EN_NEXT: u32 = 1 << 6;
pub const NO_SPELL: u32 = 1 << 7;
pub const LATIN_KEYS: u32 = 1 << 8;
pub const NO_HINTS: u32 = 1 << 9;
pub const NO_FLASH: u32 = 1 << 14;
pub const EXTENDED: u32 = 1 << 15;
pub const WIDE_PUNCT: u32 = 1 << 16;
pub const NO_SHIFT: u32 = 1 << 17;
pub const DIRECT_EN: u32 = 1 << 18;
pub const SHOW_CODE: u32 = 1 << 19;
pub const OPAQUE: u32 = 1 << 22;

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Action {
    pub eaten: bool,
    pub commit: String,
    pub changed_mode: bool,
}
#[derive(Clone, Debug, Default)]
pub struct Engine {
    pub options: u32,
    pub mode: u32,
    pub raw: String,
    pub menu: Vec<Candidate>,
    pub selected: usize,
    zh_tail: String,
    en_history: Vec<String>,
    shift: Option<u32>,
    need_sep: bool,
}
fn shift_key(k: u32) -> bool {
    matches!(k, 0x10 | 0xa0 | 0xa1)
}
pub fn is_modifier(k: u32) -> bool {
    matches!(k,0x10..=0x12|0x5b|0x5c|0xa0..=0xa5)
}
fn punctuation(k: u32, shift: bool) -> Option<&'static str> {
    match (k, shift) {
        (0xbc, false) => Some("，"),
        (0xbe, false) => Some("。"),
        (0xbf, true) => Some("？"),
        (0xba, false) => Some("；"),
        (0xba, true) => Some("："),
        (0x31, true) => Some("！"),
        (0x39, true) => Some("（"),
        (0x30, true) => Some("）"),
        (0xbc, true) => Some("《"),
        (0xbe, true) => Some("》"),
        (0xdb, false) => Some("「"),
        (0xdd, false) => Some("」"),
        (0xdc, false) => Some("、"),
        _ => None,
    }
}
impl Engine {
    pub fn new(options: u32, mode: u32) -> Self {
        Self {
            options,
            mode: mode & 3,
            ..Self::default()
        }
    }
    pub fn english(&self) -> bool {
        self.mode & LANG_EN != 0
    }
    pub fn simple(&self) -> bool {
        self.mode & SIMPLIFIED != 0
    }
    pub fn badge(&self) -> &'static str {
        if self.english() {
            "EN"
        } else if self.simple() {
            "简"
        } else {
            "中"
        }
    }
    pub fn table(&self) -> char {
        ['3', '5', 'q', 't'][(self.options & 3) as usize]
    }
    pub fn title(&self) -> &'static str {
        if self.english() {
            "English"
        } else {
            match self.table() {
                '3' => "倉頡三代",
                '5' => "倉頡五代",
                'q' => "速成",
                _ => "英譯中文",
            }
        }
    }
    pub fn page_start(&self) -> usize {
        self.selected / PAGE * PAGE
    }
    pub fn open(&self) -> bool {
        !self.raw.is_empty() || !self.menu.is_empty()
    }
    pub fn cancel_shift(&mut self) {
        self.shift = None
    }
    pub fn clear(&mut self) {
        self.raw.clear();
        self.menu.clear();
        self.zh_tail.clear();
        self.en_history.clear();
        self.shift = None;
        self.need_sep = false;
        self.selected = 0;
    }
    pub fn config(&mut self, options: u32, mode: u32) {
        if self.options == options && self.mode == mode & 3 {
            return;
        }
        if self.english() != (mode & 1 != 0) || self.options & 3 != options & 3 {
            self.clear()
        }
        self.options = options;
        self.mode = mode & 3;
        self.refresh();
    }
    fn refresh(&mut self) {
        self.selected = 0;
        let letters = self.options & LATIN_KEYS != 0;
        let hints = self.options & NO_HINTS == 0;
        self.menu = if self.raw.is_empty() {
            if self.english() && self.options & NO_EN_NEXT == 0 {
                lex::english_next(&self.en_history)
            } else if !self.english() && self.options & NO_FOLLOW == 0 {
                lex::chinese_next(&self.zh_tail, self.table(), self.simple(), letters, hints)
            } else {
                vec![]
            }
        } else if self.english() {
            lex::english(&self.raw, &self.en_history, self.options & NO_SPELL == 0)
        } else {
            lex::chinese(
                &self.raw,
                self.table(),
                self.simple(),
                self.options & NO_PREVIEW == 0,
                self.options & NO_TRANSLATE == 0,
                letters,
                hints,
                self.options & EXTENDED != 0,
            )
        };
    }
    pub fn literal(&self) -> String {
        if self.raw.is_empty() {
            String::new()
        } else if self.english() {
            self.raw.clone()
        } else {
            self.menu
                .first()
                .map(|c| c.text.clone())
                .unwrap_or_else(|| self.raw.clone())
        }
    }
    fn english_commit(&mut self, s: &str, space: bool, next: bool) -> String {
        let mut out = if self.need_sep && next {
            format!(" {s}")
        } else {
            s.to_owned()
        };
        if space {
            out.push(' ')
        }
        self.raw.clear();
        if self.options & NO_EN_NEXT != 0 || !lex::known(s) {
            self.clear();
            return out;
        }
        self.en_history.push(s.to_ascii_lowercase());
        if self.en_history.len() > 3 {
            self.en_history.remove(0);
        }
        self.refresh();
        self.need_sep = !space && !self.menu.is_empty();
        out
    }
    pub fn choose(&mut self, index: usize) -> Action {
        let Some(c) = self.menu.get(index).cloned() else {
            return Action::default();
        };
        let commit = if self.english() {
            let next = self.raw.is_empty() || c.detail == "Next";
            self.english_commit(&c.text, !c.literal && self.options & NO_SPACE == 0, next)
        } else {
            let mut out = c.text;
            if self.options & SHOW_CODE != 0 {
                let code = lex::hint(&c.source, self.table(), self.options & LATIN_KEYS != 0);
                if !code.is_empty() {
                    out.push_str(&format!("（{code}）"))
                }
            }
            self.raw.clear();
            self.zh_tail.push_str(&c.source);
            if let Some((end, _)) = self.zh_tail.char_indices().rev().nth(3) {
                self.zh_tail.drain(..end);
            }
            self.refresh();
            out
        };
        Action {
            commit,
            eaten: true,
            ..Action::default()
        }
    }
    pub fn switch(&mut self) -> Action {
        let commit = self.literal();
        self.clear();
        self.mode ^= LANG_EN;
        Action {
            eaten: true,
            commit,
            changed_mode: true,
        }
    }
    pub fn script(&mut self) -> Action {
        self.mode ^= SIMPLIFIED;
        self.refresh();
        Action {
            eaten: true,
            changed_mode: true,
            ..Action::default()
        }
    }
    // Track modifiers even for key messages TSF will return to the application.
    // Holding Shift for a letter, selection or shortcut must never toggle mode.
    pub fn note_down(&mut self, k: u32, mods: u32) {
        if shift_key(k) && self.options & NO_SHIFT == 0 && mods & (CTRL | ALT | WIN) == 0 {
            if mods & REPEAT == 0 {
                self.shift = match self.shift {
                    Some(old) if old != k => None,
                    _ => Some(k),
                };
            }
        } else {
            self.shift = None
        }
    }
    pub fn shift_up(&self, k: u32, mods: u32) -> bool {
        shift_key(k) && self.shift == Some(k) && mods & (CTRL | ALT | WIN) == 0
    }
    pub fn preflight(&self, k: u32, flags: u32) -> bool {
        if flags & UP != 0 {
            return self.shift_up(k, flags);
        }
        if shift_key(k) {
            return false;
        }
        if flags & (CTRL | ALT | WIN) != 0 {
            return k == 0x34 && flags & (CTRL | ALT | SHIFT | WIN) == (CTRL | SHIFT);
        }
        if self.english() && self.options & DIRECT_EN != 0 {
            return false;
        }
        let shifted = flags & SHIFT != 0;
        if (0x41..=0x5a).contains(&k) {
            return self.raw.len() < 64 && (self.english() || (!shifted && flags & CAPS == 0));
        }
        if !self.english() && self.options & WIDE_PUNCT != 0 && punctuation(k, shifted).is_some() {
            return true;
        }
        if shifted {
            return false;
        }
        match k {
            0xc0 => !self.english() && self.raw.is_empty(),
            0xde => self.english() && !self.raw.is_empty() && self.raw.len() < 64,
            0x09 | 0x26 | 0x28 | 0x21 | 0x22 => !self.menu.is_empty(),
            0x1b => self.open(),
            0x08 => !self.raw.is_empty(),
            0x20 => !self.raw.is_empty() || self.need_sep,
            0x31..=0x38 => self.page_start() + ((k - 0x31) as usize) < self.menu.len(),
            _ => false,
        }
    }
    pub fn step(&mut self, k: u32, flags: u32) -> Action {
        if flags & UP != 0 {
            let tapped = self.shift_up(k, flags);
            if shift_key(k) {
                self.shift = None
            }
            return if tapped {
                self.switch()
            } else {
                Action::default()
            };
        }
        self.note_down(k, flags);
        if is_modifier(k) {
            return Action::default();
        }
        let shifted = flags & SHIFT != 0;
        if !self.preflight(k, flags) {
            // Finalize the existing composition without eating Return, punctuation,
            // app shortcuts or the user's own focus/navigation key.
            let commit = self.raw.clone();
            self.clear();
            return Action {
                commit,
                ..Action::default()
            };
        }
        let mut action = Action {
            eaten: true,
            ..Action::default()
        };
        if k == 0x34 && flags & CTRL != 0 {
            if flags & REPEAT == 0 {
                return self.script();
            } else {
                return action;
            }
        }
        if !self.english() && self.options & WIDE_PUNCT != 0 {
            if let Some(p) = punctuation(k, shifted) {
                action.commit = self.literal();
                action.commit.push_str(p);
                self.clear();
                return action;
            }
        }
        match k {
            0x31..=0x38 => return self.choose(self.page_start() + (k - 0x31) as usize),
            0x09 => return self.choose(self.page_start()),
            0x26 => self.selected = self.selected.saturating_sub(1),
            0x28 => self.selected = (self.selected + 1).min(self.menu.len() - 1),
            0x21 => self.selected = self.page_start().saturating_sub(PAGE),
            0x22 => {
                let n = self.page_start() + PAGE;
                if n < self.menu.len() {
                    self.selected = n
                }
            }
            0x20 if self.raw.is_empty() && self.need_sep => {
                self.need_sep = false;
                action.commit.push(' ')
            }
            0x20 if self.english() => {
                action.commit = self.english_commit(&self.raw.clone(), true, false)
            }
            0x20 if !self.menu.is_empty() => return self.choose(self.selected),
            0x20 => {
                action.commit = self.raw.clone();
                self.clear()
            }
            0x1b => self.clear(),
            0x08 => {
                self.raw.pop();
                if self.raw.is_empty() {
                    self.clear()
                } else {
                    self.refresh()
                }
            }
            0x41..=0x5a | 0xde | 0xc0 => {
                let ch = match k {
                    0xde => '\'',
                    0xc0 => '`',
                    _ => {
                        if shifted ^ (flags & CAPS != 0) {
                            k as u8 as char
                        } else {
                            (k as u8 as char).to_ascii_lowercase()
                        }
                    }
                };
                self.raw.push(ch);
                self.refresh()
            }
            _ => {}
        }
        action
    }
}
