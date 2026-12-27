//! Bindings are local to the active TSF keyboard. Never register global
//! shortcuts. The settings window and the engine share these defaults and
//! validation through the preview API. Zero explicitly disables a shortcut.
use crate::{engine::*, tools::Tool};

pub const COUNT: usize = 9;
#[repr(usize)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Menu,
    Clipboard,
    Phrases,
    Emoji,
    Symbols,
    Date,
    Language,
    Script,
    First,
}
pub const COMMANDS: [Command; COUNT] = [
    Command::Menu,
    Command::Clipboard,
    Command::Phrases,
    Command::Emoji,
    Command::Symbols,
    Command::Date,
    Command::Language,
    Command::Script,
    Command::First,
];
pub const TAP_SHIFT: u16 = 0x10;
pub const TAB: u16 = 0x09;
const fn chord(key: u32, mods: u32) -> u16 {
    (key | ((mods & (SHIFT | CTRL | ALT)) << 8)) as u16
}
pub const DEFAULTS: [u16; COUNT] = [
    chord(0xba, CTRL),
    chord(0xba, CTRL | SHIFT),
    chord(0x50, CTRL | ALT),
    chord(0x45, CTRL | ALT),
    chord(0x53, CTRL | ALT),
    chord(0x44, CTRL | ALT),
    TAP_SHIFT,
    chord(0x34, CTRL | SHIFT),
    TAB,
];

impl Command {
    pub fn tool(self) -> Option<Tool> {
        match self {
            Self::Menu => Some(Tool::Home),
            Self::Clipboard => Some(Tool::Clipboard),
            Self::Phrases => Some(Tool::Phrases),
            Self::Emoji => Some(Tool::Emoji),
            Self::Symbols => Some(Tool::Symbols),
            Self::Date => Some(Tool::Date),
            _ => None,
        }
    }
    pub fn accepts(self, binding: u16) -> bool {
        if binding == 0 {
            return true;
        }
        if binding == TAP_SHIFT {
            return self == Self::Language;
        }
        if binding == TAB {
            return self == Self::First;
        }
        let key = (binding & 255) as u32;
        let mods = (binding >> 8) as u32;
        if mods & !(SHIFT | CTRL | ALT) != 0 {
            return false;
        }
        if (0x70..=0x87).contains(&key) {
            // F1–F24, except for the window-close shortcut.
            return !(mods == ALT && key == 0x73);
        }
        if key == 0x20 {
            return mods != 0;
        }
        // Never intercept ordinary letters, numbers, punctuation, or Shift
        // used for capitals. Win-key shortcuts and Alt+Tab stay with Windows.
        mods & (CTRL | ALT) != 0
            && matches!(key,0x30..=0x39|0x41..=0x5a|0x60..=0x6f|0xba..=0xc0|0xdb..=0xde|0xe2)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkeys([u16; COUNT]);
impl Default for Hotkeys {
    fn default() -> Self {
        Self(DEFAULTS)
    }
}
impl Hotkeys {
    pub fn parse(map: [u16; COUNT]) -> Option<Self> {
        for (i, &key) in map.iter().enumerate() {
            if !COMMANDS[i].accepts(key) || key != 0 && map[..i].contains(&key) {
                return None;
            }
        }
        Some(Self(map))
    }
    pub fn tap_shift(&self) -> bool {
        self.0[Command::Language as usize] == TAP_SHIFT
    }
    pub fn resolve(&self, key: u32, flags: u32) -> Option<Command> {
        if key == 0 || key > 255 || flags & (WIN | UP | ALT_GRAPH) != 0 || is_modifier(key) {
            return None;
        }
        let code = chord(key, flags);
        self.0.iter().position(|&k| k == code).map(|i| COMMANDS[i])
    }
}
impl Engine {
    pub fn command(&self, key: u32, flags: u32) -> Option<Command> {
        let cmd = self.hotkeys.resolve(key, flags)?;
        if cmd.tool().is_some()
            && (self.options & NO_TOOLS != 0
                || cmd == Command::Clipboard && self.options & NO_CLIPBOARD != 0)
        {
            return None;
        }
        if cmd == Command::First && self.menu.is_empty() && self.picker.is_none() {
            return None;
        }
        Some(cmd)
    }
    pub(crate) fn run_command(&mut self, cmd: Command) -> Action {
        match cmd {
            Command::Language => self.switch(),
            Command::Script => self.script(),
            Command::First => self.choose(self.page_start()),
            _ => {
                let tool = cmd.tool().unwrap();
                if self.tool() == Some(tool) {
                    self.close_tools();
                    Action {
                        eaten: true,
                        ..Action::default()
                    }
                } else {
                    self.open_tool(tool)
                }
            }
        }
    }
}
