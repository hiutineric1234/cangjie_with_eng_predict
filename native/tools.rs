//! Local tools are an overlay on the existing candidate menu. No additional
//! input hook, background listener, synthetic keystrokes or clipboard writes.
use crate::{
    engine::*,
    lexicon::{simplify, Candidate},
};
use windows::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

pub const MAX_CLIPS: usize = 25;
pub const MAX_CLIP_UNITS: usize = 16_384;
const PHRASES: &str = include_str!("../data/quick-phrases.tsv");
const EMOJI: &str = include_str!("../data/emoji.tsv");
const SYMBOLS: &str = "「 」 『 』 「」 『』 《》 【】 《 》 〈 〉 【 】 （ ） 、 。 ， ： ； ？ ！ …… —— · • ～ ※ ＃ ＆ ＠ ＋ － × ÷ ± ％ ℃ HK$ $ ₺ € £ ¥ ₩ ฿ ₱ ← → ↑ ↓ ✓ ✗ ★ ♡ ≠ ≤ ≥ ≈ ° ² ³ √";
const POPULAR: [&str; 24] = [
    "😂", "❤️", "👍", "🙏", "😊", "🤣", "🥹", "😍", "😭", "😘", "😅", "🔥", "👏", "🤔", "🥳", "😎",
    "🥰", "😆", "💪", "👌", "😢", "🎉", "☕", "🇭🇰",
];
const GROUPS: [(&str, &str, &str); 10] = [
    ("", "Favourites", "常用"),
    ("SMILEYS", "Smileys", "表情"),
    ("PEOPLE", "People", "人物"),
    ("ANIMALS", "Nature", "動植物"),
    ("FOOD", "Food", "食物"),
    ("TRAVEL", "Travel", "旅遊"),
    ("ACTIVITIES", "Activities", "活動"),
    ("OBJECTS", "Objects", "物件"),
    ("SYMBOLS", "Symbols", "符號"),
    ("FLAGS", "Flags", "旗幟"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tool {
    #[default]
    Home,
    Clipboard,
    Phrases,
    Emoji,
    Symbols,
    Date,
}

const TOOLS: [(Tool, &str, &str, &str); 5] = [
    (Tool::Clipboard, "Clipboard", "剪貼簿", "V"),
    (Tool::Phrases, "Phrases", "常用語", "P"),
    (Tool::Emoji, "Emoji", "表情符號", "E"),
    (Tool::Symbols, "Symbols", "常用符號", "S"),
    (Tool::Date, "Date & time", "日期及時間", "D"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClipState {
    #[default]
    Pending,
    Ready,
    Current,
    Unavailable,
    Sample,
}

#[derive(Clone, Debug, Default)]
pub struct Picker {
    pub tool: Tool,
    pub query: String,
    group: usize,
    tone: usize,
    pub clip_state: ClipState,
    personal: Vec<String>,
    old: Vec<Candidate>,
    old_index: usize,
}

fn item(display: &str, value: &str, hint: &str) -> Candidate {
    Candidate {
        text: display.into(),
        source: value.into(),
        detail: hint.into(),
        literal: true,
        correction: false,
    }
}

fn date_values(t: SYSTEMTIME) -> Vec<String> {
    let (y, m, d, h, minute, sec) = (t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond);
    let weekday = "日一二三四五六"
        .chars()
        .nth(t.wDayOfWeek as usize)
        .unwrap_or('日');
    let iso = format!("{y:04}-{m:02}-{d:02}");
    let time = format!("{h:02}:{minute:02}");
    let local = format!(
        "{}{}:{minute:02}",
        if h < 12 { "上午" } else { "下午" },
        (h + 11) % 12 + 1
    );
    vec![
        iso.clone(),
        format!("{d:02}/{m:02}/{y:04}"),
        format!("{y}年{m}月{d}日"),
        format!("{m}月{d}日（星期{weekday}）"),
        format!("星期{weekday}"),
        time.clone(),
        format!("{time}:{sec:02}"),
        local.clone(),
        format!("{iso} {time}"),
        format!("{m}月{d}日（星期{weekday}） {local}"),
    ]
}

fn phrases(personal: &[String], query: &str, en: bool, simple: bool) -> Vec<Candidate> {
    let mut choices = vec![];
    // A personal phrase is always inserted exactly as saved, in either mode.
    for text in personal {
        if text.to_ascii_lowercase().contains(query) {
            choices.push(item(text, text, if en { "Saved" } else { "自訂" }));
        }
    }
    for line in PHRASES.lines() {
        let mut fields = line.split('\t');
        let (Some(zh), Some(english)) = (fields.next(), fields.next()) else {
            continue;
        };
        if !query.is_empty() && !line.to_ascii_lowercase().contains(query) {
            continue;
        }
        let text = if en {
            english.to_owned()
        } else if simple {
            simplify(zh)
        } else {
            zh.to_owned()
        };
        if !choices.iter().any(|c| c.source == text) {
            choices.push(item(&text, &text, ""));
        }
    }
    choices
}

fn emoji(query: &str, group: usize, tone: usize, en: bool) -> Vec<Candidate> {
    let q = match query {
        "thumbsup" => "thumbs up",
        "thumbsdown" => "thumbs down",
        "lol" => "joy",
        "love" => "heart",
        "uk" => "united kingdom",
        "usa" => "united states",
        _ => query,
    };
    let mut matches = vec![];
    for (pos, line) in EMOJI.lines().enumerate() {
        let mut columns = line.split('\t');
        let (Some(category), Some(glyph), Some(name), Some(zh), Some(words)) = (
            columns.next(),
            columns.next(),
            columns.next(),
            columns.next(),
            columns.next(),
        ) else {
            continue;
        };
        let fav = || POPULAR.iter().position(|&s| s == glyph);
        let rank = if q.is_empty() {
            if group == 0 {
                let Some(index) = fav() else {
                    continue;
                };
                index
            } else if category == GROUPS[group].0 {
                pos
            } else {
                continue;
            }
        } else {
            // Match complete names and exact aliases ahead of partial matches.
            // Search ignores category, so every entry is reachable from Home.
            let title = name.to_ascii_lowercase();
            let exact_alias = words
                .split_ascii_whitespace()
                .any(|word| word.eq_ignore_ascii_case(q));
            let preferred = matches!(
                (q, glyph),
                ("heart", "❤️")
                    | ("joy", "😂")
                    | ("laugh", "😂")
                    | ("smile", "😊")
                    | ("cry", "😭")
                    | ("thanks", "🙏")
                    | ("hk", "🇭🇰")
                    | ("ok", "👌")
                    | ("like", "👍")
                    | ("thumb", "👍")
                    | ("happy", "😀")
                    | ("fire", "🔥")
            );
            let level = if preferred || title == q || title.strip_prefix("flag: ") == Some(q) {
                0
            } else if title.starts_with(q) {
                1
            } else if exact_alias || title.split_ascii_whitespace().any(|w| w == q) {
                2
            } else if title.contains(q) || words.to_ascii_lowercase().contains(q) {
                3
            } else {
                continue;
            };
            level * 4096 + fav().unwrap_or(pos + POPULAR.len())
        };
        let chosen = if tone == 0 {
            glyph
        } else {
            columns
                .next()
                .and_then(|v| v.split_ascii_whitespace().nth(tone - 1))
                .unwrap_or(glyph)
        };
        let hint = if en { name } else { zh };
        matches.push((rank, item(chosen, chosen, hint)));
    }
    matches.sort_by_key(|x| x.0);
    matches.into_iter().map(|(_, c)| c).collect()
}

pub fn valid_clip(s: &str) -> bool {
    !s.trim().is_empty()
        && !s.contains('\0')
        && s.encode_utf16().take(MAX_CLIP_UNITS + 1).count() <= MAX_CLIP_UNITS
}
fn clipped_preview(s: &str) -> String {
    // A one-line, bounded label only. The candidate's payload retains all
    // original line breaks, tabs and spacing. Do not display directional overrides.
    let mut out = String::new();
    for ch in s.trim().chars().take(64) {
        if matches!(ch, '\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{200e}'|'\u{200f}') {
            continue;
        }
        if ch == '\n' {
            out.push('↵');
        } else if ch != '\r' {
            out.push(if ch.is_control() { ' ' } else { ch });
        }
    }
    if s.trim().chars().nth(64).is_some() {
        out.push('…');
    }
    out
}

impl Picker {
    fn entries(&self, en: bool, simple: bool, options: u32) -> Vec<Candidate> {
        match self.tool {
            Tool::Home => TOOLS
                .iter()
                .map(|(tool, eng, zh, key)| {
                    let label = if en { *eng } else { *zh };
                    let hint = if *tool == Tool::Clipboard && options & NO_CLIPBOARD != 0 {
                        if en {
                            "Off"
                        } else {
                            "已關閉"
                        }
                    } else {
                        *key
                    };
                    item(label, "", hint)
                })
                .collect(),
            Tool::Clipboard => vec![],
            Tool::Phrases => phrases(&self.personal, &self.query, en, simple),
            Tool::Emoji => emoji(&self.query, self.group, self.tone, en),
            Tool::Symbols => SYMBOLS.split_whitespace().map(|s| item(s, s, "")).collect(),
            Tool::Date => date_values(unsafe { GetLocalTime() })
                .iter()
                .map(|s| item(s, s, ""))
                .collect(),
        }
    }
    pub fn header(&self, en: bool) -> String {
        let mut name = if self.tool == Tool::Home {
            if en {
                "Quick tools"
            } else {
                "快選工具"
            }
        } else {
            let row = TOOLS.iter().find(|r| r.0 == self.tool).unwrap();
            if en {
                row.1
            } else {
                row.2
            }
        }
        .to_owned();
        if !self.query.is_empty() {
            name.push_str(&format!("   ·   {}", self.query));
        } else if self.tool == Tool::Emoji {
            let g = GROUPS[self.group];
            name.push_str(&format!("   ·   {}", if en { g.1 } else { g.2 }));
        }
        if self.tool == Tool::Emoji && self.tone != 0 {
            name.push_str(&format!("   +{}", self.tone));
        }
        if self.tool == Tool::Clipboard && self.clip_state == ClipState::Sample {
            name.push_str(if en {
                "   ·   Sample"
            } else {
                "   ·   範例"
            });
        }
        name
    }
    pub fn footer(&self, en: bool, empty: bool) -> &'static str {
        let pair = match self.tool {
            Tool::Clipboard if self.clip_state == ClipState::Pending => (
                "Loading text…   ·   Esc to close",
                "讀取文字中…   ·   Esc 關閉",
            ),
            Tool::Clipboard if self.clip_state == ClipState::Unavailable => (
                "Unavailable here. Try Win + V.",
                "未能讀取。請試用 Win + V。",
            ),
            Tool::Clipboard if empty => (
                "No text to show. Check Win + V.",
                "沒有可用文字。請查看 Win + V。",
            ),
            Tool::Clipboard if self.clip_state == ClipState::Current => (
                "Current text only   ·   Win + V for history",
                "僅顯示目前文字   ·   Win + V 查看記錄",
            ),
            Tool::Clipboard => (
                "1–8  Paste     PgDn  More     Esc  Close",
                "1–8 貼上     PgDn 下一頁     Esc 關閉",
            ),
            Tool::Home => (
                "Pick a number or letter   ·   Esc to close",
                "按數字或英文字母選擇   ·   Esc 關閉",
            ),
            _ if empty => (
                "No matches   ·   Backspace to edit",
                "沒有結果   ·   按退格鍵修改",
            ),
            Tool::Phrases => (
                "Type to filter     PgDn  More     Esc  Close",
                "英文搜尋     PgDn 下一頁     Esc 關閉",
            ),
            Tool::Emoji => (
                "Type to search    ← → Groups    . Tone",
                "英文搜尋     ← → 分類     . 膚色",
            ),
            _ => (
                "1–8  Insert     PgDn  More     Esc  Close",
                "1–8 輸入     PgDn 下一頁     Esc 關閉",
            ),
        };
        if en {
            pair.0
        } else {
            pair.1
        }
    }
}

fn handled() -> Action {
    Action {
        eaten: true,
        ..Action::default()
    }
}

impl Engine {
    pub fn tool(&self) -> Option<Tool> {
        self.picker.as_ref().map(|p| p.tool)
    }
    pub fn tool_header(&self) -> Option<String> {
        self.picker.as_ref().map(|p| p.header(self.english()))
    }
    fn reload_tools(&mut self) {
        if let Some(p) = &self.picker {
            self.menu = p.entries(self.english(), self.simple(), self.options);
            self.selected = 0;
        }
    }
    pub(crate) fn open_tool(&mut self, tool: Tool) -> Action {
        if self.options & NO_TOOLS != 0 {
            return Action::default();
        }
        if tool == Tool::Clipboard && self.options & NO_CLIPBOARD != 0 {
            return handled();
        }
        let (old, old_index) = if let Some(p) = self.picker.take() {
            (p.old, p.old_index)
        } else {
            (std::mem::take(&mut self.menu), self.selected)
        };
        self.picker = Some(Picker {
            tool,
            old,
            old_index,
            ..Picker::default()
        });
        self.reload_tools();
        Action {
            request: Some(tool),
            ..handled()
        }
    }
    pub fn provide_phrases(&mut self, contents: &str) {
        if self.tool() != Some(Tool::Phrases) {
            return;
        }
        let p = self.picker.as_mut().unwrap();
        p.personal.clear();
        for line in contents.lines().map(str::trim) {
            if !line.is_empty()
                && line.encode_utf16().count() <= 120
                && !line.chars().any(char::is_control)
                && !p.personal.iter().any(|s| s == line)
            {
                p.personal.push(line.to_owned());
                if p.personal.len() == 48 {
                    break;
                }
            }
        }
        self.reload_tools();
    }
    pub fn provide_clips(&mut self, clips: Vec<String>, status: ClipState) {
        if self.tool() != Some(Tool::Clipboard) {
            return;
        }
        self.picker.as_mut().unwrap().clip_state = status;
        self.menu.clear();
        self.selected = 0;
        for value in clips {
            if !valid_clip(&value) || self.menu.iter().any(|c| c.source == value) {
                continue;
            }
            let display = clipped_preview(&value);
            if display.is_empty() {
                continue;
            }
            self.menu.push(item(&display, &value, ""));
            if self.menu.len() == MAX_CLIPS {
                break;
            }
        }
    }
    pub(crate) fn close_tools(&mut self) {
        if let Some(p) = self.picker.take() {
            self.menu = p.old;
            self.selected = p.old_index;
        }
    }
    pub(crate) fn pick(&mut self, index: usize) -> Action {
        if self.tool() == Some(Tool::Home) {
            if let Some(row) = TOOLS.get(index) {
                return self.open_tool(row.0);
            }
            return handled();
        }
        if let Some(c) = self.menu.get(index) {
            let text = c.source.clone();
            self.close_tools();
            let mut commit = self.literal();
            commit.push_str(&text);
            self.clear();
            return Action {
                commit,
                ..handled()
            };
        }
        handled()
    }
    pub(crate) fn picker_key(&mut self, k: u32, f: u32) -> Action {
        let Some(tool) = self.tool() else {
            return Action::default();
        };
        let mut changed = false;
        match k {
            0x1b => self.close_tools(),
            0x08 => {
                let p = self.picker.as_mut().unwrap();
                if p.query.pop().is_some() {
                    changed = true;
                } else if tool != Tool::Home {
                    return self.open_tool(Tool::Home);
                } else {
                    self.close_tools();
                }
            }
            0x31..=0x38 if f & REPEAT == 0 => {
                return self.pick(self.page_start() + (k - 0x31) as usize)
            }
            0x0d | 0x20 if f & REPEAT == 0 => return self.pick(self.selected),
            0x26 => self.selected = self.selected.saturating_sub(1),
            0x28 => self.selected = (self.selected + 1).min(self.menu.len().saturating_sub(1)),
            0x21 => self.selected = self.page_start().saturating_sub(PAGE),
            0x22 if self.page_start() + PAGE < self.menu.len() => {
                self.selected = self.page_start() + PAGE
            }
            0x24 => self.selected = 0,
            0x23 => self.selected = self.menu.len().saturating_sub(1),
            0x25 | 0x27 if tool == Tool::Emoji => {
                let p = self.picker.as_mut().unwrap();
                p.query.clear();
                p.group = (p.group + if k == 0x25 { GROUPS.len() - 1 } else { 1 }) % GROUPS.len();
                changed = true;
            }
            0x25 => return self.open_tool(Tool::Home),
            0x27 if tool == Tool::Home => return self.pick(self.selected),
            0xbe if tool == Tool::Emoji => {
                let index = self.selected;
                let p = self.picker.as_mut().unwrap();
                p.tone = (p.tone + 1) % 6;
                self.reload_tools();
                self.selected = index.min(self.menu.len().saturating_sub(1));
            }
            0x41..=0x5a if tool == Tool::Home => {
                if let Some(i) = TOOLS.iter().position(|row| row.3.as_bytes()[0] == k as u8) {
                    return self.pick(i);
                }
            }
            0x41..=0x5a if matches!(tool, Tool::Emoji | Tool::Phrases) => {
                let p = self.picker.as_mut().unwrap();
                if p.query.len() < 32 {
                    p.query.push((k as u8 as char).to_ascii_lowercase());
                    changed = true;
                }
            }
            _ => {}
        }
        if changed {
            self.reload_tools();
        }
        handled()
    }
}
