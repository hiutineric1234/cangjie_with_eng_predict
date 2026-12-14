# Cangjie Bar (倉頡頂欄) — Windows Floating Input Bar

A lightweight, **zero-dependency** Windows floating top input bar (no visual keyboard) inspired by Gboard's top translate bar, built for:

1. **Normal 倉頡 (Cangjie 3 & Cangjie 5)** typing with live radical preview (`oiar` → `人戈日口` → `倉`), `*` wildcard support (`o*r`), and Traditional Chinese next-word phrase prediction (`香` → `港`, `味`, `氣`, `蕉`).
2. **English → Traditional Chinese word prediction + 倉頡碼** — type an English word or prefix (`app`, `apple`, `computer`, `happy`) to instantly predict Traditional Chinese words (`蘋果`, `電腦`, `開心`) **alongside their Cangjie radicals and QWERTY keys**, plus on-demand online full-sentence translation (`Ctrl+T`).
3. **Auto Chinese → 倉頡 lookup** — paste or type any Chinese text in either mode to immediately view and copy each character's Cangjie radicals and keys.
4. **Direct Windows injection** — sends selected Chinese text (or Cangjie codes) directly into your previously active Windows app (Notepad, Chrome, Word, Discord, VS Code, etc.) via Win32 `SendInput` (`KEYEVENTF_UNICODE`) without overwriting your clipboard.

---

## Requirements

- Windows 10 / 11
- Python 3.9+ (uses only Python standard library: `tkinter`, `sqlite3`, `ctypes`, `urllib`) — **no `pip install` needed**.

## Quick Start

```powershell
# 1. Build the local SQLite dictionary (auto-downloads open-source Cangjie 3/5, RIME Essay, and CC-CEDICT)
python build_db.py

# 2. Run the floating top bar
python app.py
```

Or simply double-click **`launch.bat`** (or **`launch_hidden.vbs`** to run with no console window).

---

## Keyboard Shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl + Alt + Space` | Globally show / hide the floating top bar from any Windows app |
| `Tab` | Switch between **倉頡 (Cangjie)** and **英→中 (English → Chinese)** |
| `1` – `9` | Commit candidate #1–#9 directly into the active Windows app |
| `Space` | Commit candidate #1 (in **倉頡** mode) |
| `Enter` | Commit candidate #1 (or copy 倉頡碼 in Chinese lookup mode) |
| `Ctrl + Enter` | Copy candidate #1's **倉頡碼** to clipboard |
| `Ctrl + T` | Online translate full English sentence → Traditional Chinese + 倉頡碼 |
| `-` / `=` or `PgUp` / `PgDn` | Previous / next candidate page |
| `Right-click` on candidate | Copy that candidate's **倉頡碼** to clipboard |
| `Esc` | Clear input (press again to hide the bar) |

---

## How English → Chinese Word Prediction Works

1. **Instant Offline Prediction (~1 ms)**: Powered by [CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cedict) (~225k indexed English → Traditional Chinese pairs), ranked using real Traditional Chinese word frequencies from [RIME Essay](https://github.com/rime/rime-essay) plus curated everyday HK/TW vocabulary. Supports live prefix matching (`app` → `應用程式`, `蘋果`, `應用`).
2. **Optional Online Full-Sentence Fallback (`Ctrl+T`)**: For full English sentences not in the offline dictionary, press `Ctrl+T` to translate to Traditional Chinese and automatically attach every character's Cangjie code.

## Dictionary Data Sources

Automatically downloaded on first run by `build_db.py`:
- Cangjie 3 & Cangjie 5 tables (`fcitx-table-extra`)
- Traditional Chinese frequency & phrase lexicon (`rime-essay`)
- English ↔ Traditional Chinese dictionary (`CC-CEDICT`)
