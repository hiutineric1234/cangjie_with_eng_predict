//! Read-only dictionary. No network, SQLite, app data files or runtime indexing.
use std::cmp::Ordering;
use std::collections::HashSet;

static DB: &[u8] = include_bytes!("../data/lexicon.bin");
static EXTRA: &[u8] = include_bytes!("../data/suggestions.bin");

fn extra(key: &str) -> &'static str {
    find(EXTRA, key)
}
pub fn lookup(key: &str) -> &'static str {
    find(DB, key)
}
fn find(db: &'static [u8], key: &str) -> &'static str {
    let word = |at: usize| u32::from_le_bytes(db[at..at + 4].try_into().unwrap()) as usize;
    let n = word(4);
    let base = 12 + n * 4;
    let mut l = 0;
    let mut r = n;
    while l < r {
        let mid = (l + r) / 2;
        let i = 8 + 4 * mid;
        let row = &db[base + word(i)..base + word(i + 4)];
        let Some(k) = row.iter().position(|&x| x == 0) else {
            return "";
        };
        match row[..k].cmp(key.as_bytes()) {
            Ordering::Less => l = mid + 1,
            Ordering::Greater => r = mid,
            Ordering::Equal => return std::str::from_utf8(&row[k + 1..]).unwrap_or(""),
        }
    }
    ""
}
pub fn simplify(s: &str) -> String {
    s.chars()
        .map(|ch| lookup(&format!("S{ch}")).chars().next().unwrap_or(ch))
        .collect()
}
pub fn radicals(s: &str) -> String {
    const KEYS: [char; 26] = [
        '日', '月', '金', '木', '水', '火', '土', '竹', '戈', '十', '大', '中', '一', '弓', '人',
        '心', '手', '口', '尸', '廿', '山', '女', '田', '難', '卜', '重',
    ];
    s.chars()
        .map(|c| {
            if c.is_ascii_lowercase() {
                KEYS[(c as u8 - b'a') as usize]
            } else {
                c
            }
        })
        .collect()
}
pub fn hint(word: &str, table: char, letters: bool) -> String {
    let t = if table == '5' { '5' } else { '3' };
    let mut keys = vec![];
    for c in word.chars().take(8) {
        let key = lookup(&format!("R{t}{c}"));
        if !key.is_empty() {
            keys.push(key);
        }
    }
    show_code(&keys.join(" "), letters)
}
pub fn show_code(key: &str, letters: bool) -> String {
    let rad = radicals(key);
    if letters && !key.is_empty() {
        format!("{rad}  {}", key.to_ascii_uppercase())
    } else {
        rad
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,   // Visible/committed spelling
    pub source: String, // Original Chinese spelling for context and hints
    pub detail: String,
    pub literal: bool,
    pub correction: bool,
}
#[derive(Default)]
pub struct Menu {
    pub items: Vec<Candidate>,
    seen: HashSet<String>,
    pub simple: bool,
}
impl Menu {
    fn add(&mut self, s: &str, detail: String, literal: bool) {
        if s.is_empty() || self.items.len() >= 256 {
            return;
        }
        let shown = if self.simple {
            simplify(s)
        } else {
            s.to_owned()
        };
        if self.seen.insert(shown.clone()) {
            self.items.push(Candidate {
                text: shown,
                source: s.to_owned(),
                detail,
                literal,
                correction: false,
            })
        }
    }
}
pub fn chinese(
    raw: &str,
    table: char,
    simple: bool,
    partial: bool,
    translate: bool,
    letters: bool,
    hints: bool,
    extended: bool,
    corrections: bool,
) -> Vec<Candidate> {
    let mut m = Menu {
        simple,
        ..Menu::default()
    };
    let explicit = raw.starts_with('`') || table == 't';
    let code = raw.trim_start_matches('`');
    if code.is_empty() {
        return m.items;
    }
    let translations = explicit || (translate && code.len() >= 2);
    let hint_for = |s: &str| {
        if hints {
            hint(s, table, letters)
        } else {
            String::new()
        }
    };
    if !explicit {
        for c in lookup(&format!("{table}{code}")).chars() {
            if extended || ('\u{4e00}'..='\u{9fff}').contains(&c) {
                m.add(&c.to_string(), String::new(), false);
            }
        }
    }
    let exact_count = m.items.len();
    let mut exact = if translations {
        lookup(&format!("T{code}"))
    } else {
        ""
    }
    .split_ascii_whitespace();
    for s in exact.by_ref().take(4) {
        m.add(s, hint_for(s), false)
    }
    let mut previews = if !explicit && partial && code.len() < 5 {
        lookup(&format!("P{table}{code}"))
    } else {
        ""
    }
    .split_ascii_whitespace();
    let add_preview = |m: &mut Menu, item: &str| {
        if let Some(ch) = item.chars().next() {
            let tail = &item[ch.len_utf8()..];
            let detail = if hints {
                format!("～{}", show_code(tail, letters))
            } else {
                String::new()
            };
            m.add(&ch.to_string(), detail, false);
        }
    };
    let initial_count = m.items.len();
    for item in previews.by_ref().take(4) {
        add_preview(&mut m, item);
    }
    let preview_end = m.items.len();
    for s in exact {
        m.add(s, hint_for(s), false)
    }
    let mut more = if translations {
        lookup(&format!("U{code}"))
    } else {
        ""
    }
    .split_ascii_whitespace()
    .flat_map(|k| lookup(&format!("T{k}")).split_ascii_whitespace().take(2));
    for s in more.by_ref().take(4) {
        m.add(s, hint_for(s), false)
    }
    for item in previews {
        add_preview(&mut m, item);
    }
    for s in more {
        m.add(s, hint_for(s), false)
    }
    if corrections && !explicit && m.items.len() < 256 {
        // Keep every exact match and the first ordinary choice, as on
        // Android. Also keep the second incomplete code (e.g. oia2 for 倉).
        let offset = m.items.len();
        let keep = if initial_count == 0 && preview_end >= 2 {
            2
        } else {
            1
        };
        let insert = exact_count.max(keep).min(offset);
        for fix in crate::correction::lookup(table, code, extended) {
            let label = if hints {
                format!("≈ {}", show_code(fix.code(), true))
            } else {
                "≈".into()
            };
            m.add(&fix.ch.to_string(), label, false);
            if m.items.len() >= offset + 4 || m.items.len() >= 256 {
                break;
            }
        }
        if m.items.len() > offset {
            for item in &mut m.items[offset..] {
                item.correction = true;
            }
            m.items[insert..].rotate_left(offset - insert);
        }
    }
    m.items
}

pub fn chinese_next(tail: &str, simple: bool, hk: bool, mixed: bool) -> Vec<Candidate> {
    let mut m = Menu {
        simple,
        ..Menu::default()
    };
    if tail.is_empty() {
        return m.items;
    }
    let han = |c: char| matches!(c,'㐀'..='䶿'|'一'..='鿿');
    if tail.ends_with(|c: char| c.is_ascii_alphabetic()) {
        // Only match an entire known English expression after Chinese.
        if hk && mixed {
            if let Some((_, word)) = tail.rsplit_once(han) {
                let word = word.strip_prefix(' ').unwrap_or(word).to_ascii_lowercase();
                for s in extra(&format!("K{word}")).split('|') {
                    m.add(s, String::new(), false);
                }
            }
        }
        return m.items;
    }
    // Compute normalization once. A suffix boundary in the original need not
    // have the same UTF-8 byte offset as the corresponding simplified form.
    let normalized = simplify(tail);
    // As in the Android predictor, give a complete conversational rule
    // precedence over a rare longer dictionary fragment. For example, a
    // leading 你 must not push 幫我 → check behind 你幫我 → 落.
    for (i, ch) in tail.char_indices() {
        if !han(ch) {
            continue;
        }
        let key = &tail[i..];
        let local = if hk { extra(&format!("K{key}")) } else { "" };
        let daily = extra(&format!("L{key}"));
        for s in local.split('|').chain(daily.split('|')) {
            if !s.is_empty() && (mixed || !s.contains(|c: char| c.is_ascii_alphabetic())) {
                m.add(s, String::new(), false);
            }
        }
        if !m.items.is_empty() {
            break;
        }
    }
    for ((i, _), (j, _)) in tail.char_indices().zip(normalized.char_indices()) {
        let key = &tail[i..];
        if key.starts_with(|c: char| !han(c)) {
            continue;
        }
        let mut next = lookup(&format!("H@{key}"));
        if next.is_empty() {
            next = lookup(&format!("H{}", &normalized[j..]))
        }
        let added = extra(&format!("X{key}"));
        let mut original = next.split_ascii_whitespace();
        let mut more = added.split('|');
        for s in original.by_ref().take(5).chain(more.by_ref().take(4)) {
            m.add(s, String::new(), false);
            if m.items.len() >= 64 {
                return m.items;
            }
        }
        for s in original.chain(more) {
            m.add(s, String::new(), false);
            if m.items.len() >= 64 {
                return m.items;
            }
        }
    }
    m.items
}

fn entry(k: &str) -> Option<(&'static str, u32)> {
    let (word, num) = lookup(&format!("E{k}")).split_once(' ')?;
    Some((if word == "i" { "I" } else { word }, num.parse().ok()?))
}
pub fn known(word: &str) -> bool {
    entry(&word.to_ascii_lowercase().replace('\'', "")).is_some()
}
fn english_continuations(history: &[String]) -> impl Iterator<Item = &'static str> + '_ {
    (0..history.len()).flat_map(|i| {
        let key = format!("N{}", history[i..].join(" "));
        lookup(&key)
            .split_ascii_whitespace()
            .chain(extra(&key).split_ascii_whitespace())
    })
}
fn pronoun(word: &str) -> String {
    if word == "i" || word.starts_with("i'") {
        format!("I{}", &word[1..])
    } else {
        word.to_owned()
    }
}
pub fn english_next(history: &[String]) -> Vec<Candidate> {
    let mut m = Menu::default();
    for word in english_continuations(history) {
        m.add(&pronoun(word), "Next".into(), false);
        if m.items.len() >= 64 {
            break;
        }
    }
    m.items
}
fn casing(word: &str, raw: &str) -> String {
    if raw.len() > 1 && raw.bytes().all(|c| c.is_ascii_uppercase()) {
        return word.to_ascii_uppercase();
    }
    let mut s = word.to_owned();
    if raw.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
        if let Some(first) = s.get_mut(..1) {
            first.make_ascii_uppercase();
        }
    }
    s
}
fn edit_score<'a>(mut a: &'a [u8], mut b: &'a [u8]) -> Option<f64> {
    if a == b || a.len().abs_diff(b.len()) > 1 {
        return None;
    }
    let dropped = a.len() > b.len();
    if a.len() < b.len() {
        std::mem::swap(&mut a, &mut b)
    }
    let i = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(b.len());
    if a.len() != b.len() {
        if a.get(i + 1..) == Some(&b[i..]) {
            return Some(if i > 0 && a[i] == a[i - 1] {
                if dropped {
                    0.5
                } else {
                    2.2
                }
            } else {
                0.0
            });
        }
    } else if a[i + 1..] == b[i + 1..] {
        let pos = |ch: u8| {
            b"qwertyuiop asdfghjkl zxcvbnm"
                .iter()
                .position(|&c| c == ch)
                .unwrap_or(40)
        };
        let dist = pos(a[i]).abs_diff(pos(b[i]));
        return Some(if dist == 1 || (9..=11).contains(&dist) {
            1.6
        } else {
            0.0
        });
    } else if i + 1 < a.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && a[i + 2..] == b[i + 2..] {
        return Some(3.0);
    }
    None
}
fn within_two(a: &[u8], b: &[u8]) -> bool {
    if a.len().abs_diff(b.len()) > 2 || b.len() > 26 {
        return false;
    }
    let mut cost = [0usize; 27];
    for (i, v) in cost.iter_mut().enumerate() {
        *v = i;
    }
    for (i, &x) in a.iter().enumerate() {
        let mut prev = cost[0];
        cost[0] = i + 1;
        let mut best = i + 1;
        for (j, &y) in b.iter().enumerate() {
            let above = cost[j + 1];
            cost[j + 1] = (above + 1).min(cost[j] + 1).min(prev + usize::from(x != y));
            prev = above;
            best = best.min(cost[j + 1])
        }
        if best > 2 {
            return false;
        }
    }
    cost[b.len()] <= 2
}
fn correction(key: &str) -> Option<(&'static str, u32)> {
    if !(3..=24).contains(&key.len()) || !key.is_ascii() {
        return None;
    }
    let mut best = None;
    let mut score = f64::NEG_INFINITY;
    let mut try_word = |k: &str| {
        if k.starts_with(key) {
            return;
        }
        let Some(bonus) = edit_score(key.as_bytes(), k.as_bytes()) else {
            return;
        };
        if let Some((word, freq)) = entry(k) {
            let mut rank = (freq as f64 + 1.).ln() + bonus;
            if k.as_bytes().first() == key.as_bytes().first() {
                rank += 0.7
            }
            if k.as_bytes().last() == key.as_bytes().last() {
                rank += 0.7
            }
            if rank > score {
                score = rank;
                best = Some((word, freq));
            }
        }
    };
    for k in lookup(&format!("D{key}")).split_ascii_whitespace() {
        try_word(k)
    }
    for i in 0..key.len() {
        let mut short = key.to_owned();
        short.remove(i);
        try_word(&short);
        for k in lookup(&format!("D{short}")).split_ascii_whitespace() {
            try_word(k)
        }
    }
    if best.is_none() && key.len() >= 6 {
        let edge = format!("F{}{}", &key[..2], &key[key.len() - 2..]);
        for k in lookup(&edge).split_ascii_whitespace() {
            if !k.starts_with(key) && within_two(key.as_bytes(), k.as_bytes()) {
                return entry(k);
            }
        }
    }
    best
}
pub fn english(raw: &str, history: &[String], spelling: bool) -> Vec<Candidate> {
    let key = raw.to_ascii_lowercase().replace('\'', "");
    let mut m = Menu::default();
    let mut add =
        |s: &str, hint: &str, literal: bool| m.add(&casing(s, raw), hint.to_owned(), literal);
    let exact = entry(&key);
    if let Some((word, freq)) = exact {
        if freq >= 5000 || (freq >= 1000 && word.eq_ignore_ascii_case(raw)) {
            add(word, "", false)
        }
    }
    if let Some(next) = english_continuations(history).find(|i| i.starts_with(&key)) {
        add(&pronoun(next), "Next", false)
    }
    let mut rest = lookup(&format!("B{key}"))
        .split_ascii_whitespace()
        .filter_map(entry);
    let first = rest.next();
    let fix = if spelling && exact.is_none_or(|(_, f)| f < 5000) {
        correction(&key)
    } else {
        None
    };
    if let Some((word, freq)) = fix {
        if first.is_none_or(|(_, f)| f < freq / 4) {
            add(word, "Fix", false)
        }
    }
    if let Some((word, _)) = first {
        add(word, "", false)
    }
    if let Some((word, _)) = fix {
        add(word, "Fix", false)
    }
    if let Some((word, _)) = exact {
        add(word, "", false)
    }
    add(raw, "Typed", true);
    for (word, _) in rest {
        add(word, "", false)
    }
    m.items
}
