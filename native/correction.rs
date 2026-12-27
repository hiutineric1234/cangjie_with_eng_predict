//! One different key, at the same position, in a complete 3–5 letter code.
//! The read-only index has only the ordinal ranks needed for comparison.
//! No characters, events or corrections are saved from a typing session.
use std::cmp::Reverse;

const INDEX: &[u8] = include_bytes!("../data/key-ranks.bin");
const WIDTH: usize = 12;

#[derive(Clone, Copy)]
pub struct Fix {
    pub ch: char,
    code: [u8; 5],
    rank: u16,
}
impl Fix {
    pub fn code(&self) -> &str {
        let len = self.code.iter().position(|b| *b == 0).unwrap_or(5);
        std::str::from_utf8(&self.code[..len]).unwrap_or("")
    }
}

fn position(key: u8) -> (u8, u8) {
    for (y, row) in [b"qwertyuiop".as_slice(), b"asdfghjkl", b"zxcvbnm"]
        .into_iter()
        .enumerate()
    {
        if let Some(x) = row.iter().position(|&ch| ch == key) {
            return (2 * x as u8 + y as u8, y as u8);
        }
    }
    (255, 255)
}
fn nearby(a: u8, b: u8) -> bool {
    let (x1, y1) = position(a);
    let (x2, y2) = position(b);
    x1.abs_diff(x2) <= 2 && y1.abs_diff(y2) <= 1
}
fn at(i: usize) -> u32 {
    u32::from_le_bytes(INDEX[i..i + 4].try_into().unwrap())
}
fn first(key: u32) -> usize {
    let (mut l, mut r) = (0, INDEX.len() / WIDTH);
    while l < r {
        let m = (l + r) / 2;
        if at(m * WIDTH) < key {
            l = m + 1
        } else {
            r = m
        }
    }
    l * WIDTH
}
pub fn lookup(table: char, raw: &str, extended: bool) -> Vec<Fix> {
    let mut found = vec![];
    if !matches!(table, '3' | '5')
        || !(3..=5).contains(&raw.len())
        || !raw.bytes().all(|b| b.is_ascii_lowercase())
    {
        return found;
    }
    let exact = raw.bytes().fold(table as u32 - '0' as u32, |n, b| {
        n * 27 + (b - b'a' + 1) as u32
    });
    let mut code = [0u8; 5];
    code[..raw.len()].copy_from_slice(raw.as_bytes());
    let mut scale = 1;
    for (index, original) in raw.bytes().enumerate().rev() {
        let base = exact - (original - b'a') as u32 * scale;
        for replacement in b'a'..=b'z' {
            if original == replacement {
                continue;
            }
            let key = base + (replacement - b'a') as u32 * scale;
            let mut i = first(key);
            code[index] = replacement;
            while i < INDEX.len() && at(i) == key {
                let Some(ch) = char::from_u32(at(i + 4)) else {
                    break;
                };
                if extended || ('一'..='鿿').contains(&ch) {
                    let k = i + if nearby(original, replacement) { 10 } else { 8 };
                    let rank = u16::from_le_bytes([INDEX[k], INDEX[k + 1]]);
                    found.push(Fix { ch, code, rank });
                }
                i += WIDTH;
            }
        }
        code[index] = original;
        scale *= 27;
    }
    found.sort_by_key(|item| Reverse(item.rank));
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn android_correction_cases() {
        for table in ['3', '5'] {
            for (raw, want) in [
                ("znf", '你'),
                ("omf", '你'),
                ("onr", '你'),
                ("ong", '你'),
                ("hapo", '的'),
                ("yfiki", '就'),
            ] {
                let matches = lookup(table, raw, false);
                assert_eq!(matches[0].ch, want, "{raw} {table}");
                for candidate in matches {
                    assert_eq!(candidate.code().len(), raw.len());
                    assert_eq!(
                        candidate
                            .code()
                            .bytes()
                            .zip(raw.bytes())
                            .filter(|(a, b)| a != b)
                            .count(),
                        1
                    );
                    assert!(
                        crate::lexicon::lookup(&format!("{table}{}", candidate.code()))
                            .contains(candidate.ch)
                    );
                }
            }
            for raw in ["", "a", "on", "abcdef", "on*", "ONF", "a_B", "你ab", "onf "] {
                assert!(lookup(table, raw, true).is_empty());
            }
        }
        for table in ['q', 't'] {
            assert!(lookup(table, "onr", true).is_empty());
        }
        assert!(nearby(b'f', b'r') && nearby(b'f', b'g') && !nearby(b'f', b'p'));
    }
}
