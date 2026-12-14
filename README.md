# Cangjie with English Word Prediction (`cangjie_with_eng_predict`)

Windows **倉頡 (Cangjie 3 & 5)** + **English → Traditional Chinese word prediction** with live per-character **倉頡碼** hints — available in two formats:

1. **[`rime-weasel/`](rime-weasel/)** — **Native Windows IME Keyboard Layout** for **RIME / 小狼毫 (Weasel)** (`Win + Space`), standard QWERTY Cangjie key positions (`A=日, B=月, C=金...`).
2. **[`floating-bar/`](floating-bar/)** — **Standalone Windows Floating Top Input Bar** (no visual keyboard, zero `pip` dependencies, toggled via `Ctrl + Alt + Space`, plus optional online full-sentence translation via `Ctrl + T`).

---

## Structure

```text
cangjie_with_eng_predict/
├── README.md
├── rime-weasel/
│   ├── README.md
│   ├── rime/                  # RIME runtime schemas, dicts, predict.db & Lua
│   │   ├── cangjie3_en.schema.yaml
│   │   ├── cangjie5_en.schema.yaml
│   │   ├── en_zh_cangjie.schema.yaml
│   │   ├── cangjie3_en.dict.yaml
│   │   ├── en_zh_cangjie.dict.yaml
│   │   ├── predict.db
│   │   ├── rime.lua
│   │   └── lua/
│   │       ├── cangjie_hint.lua
│   │       └── typing_stats.lua
│   └── scripts/               # Installers, dictionary builder & stats viewer
│       ├── install_to_weasel.ps1
│       ├── restart_weasel.bat
│       ├── generate_dicts.py
│       └── view_stats.py
└── floating-bar/              # Standalone Windows floating bar (no Weasel needed)
```

---

## Option 1 (Recommended): Native Windows IME (`rime-weasel/`)

Works natively inside Windows' `Win + Space` language switcher via [RIME Weasel (小狼毫)](https://rime.im/download/).

### Schemas Included (switch with `F4` or `Ctrl + `` ` ``)
- **`倉頡三代·英譯` (`cangjie3_en`)** — Standard QWERTY Cangjie 3 (`oiar` → `倉`, `onf` → `你`, `vnd` → `好`). **Type English words directly** (`apple`, `go`, `do`, `can`, `computer`, `happy`) — or use **`` ` `` + English** (`` `app ``) — to predict Traditional Chinese words **displaying Cangjie radicals** (`蘋果 〔廿卜竹金 田木〕`).
- **`英譯中文·倉頡` (`en_zh_cangjie`)** — Pure English → Traditional Chinese prediction (`apple`, `happy`) with live Cangjie radical hints on every candidate.
- **`倉頡五代·英譯` (`cangjie5_en`)** — Standard QWERTY Cangjie 5 + direct English → Traditional Chinese prediction with Cangjie 5 hints.
- **`F4` Menu Switches**:
  - **`僅倉頡字根 / 倉頡字根+英碼`** (radicals only by default, or include QWERTY keys)
  - **`只出中文字 / 出字帶倉頡碼`** (commit Chinese only or with its Cangjie code)
  - **`關閉聯想 / 開啟聯想`** (Traditional Chinese next-word related-word prediction via `predict.db`, OFF by default while learning)

### Fixed Cangjie + Personal English→Chinese Boost + Learning Stats
- **Normal Cangjie stays 100% fixed** to protect muscle memory.
- **English → Chinese adapts to you**: picking your preferred translation (e.g. `多謝` over `謝謝` for `thanks`) promotes it to `#1` automatically for future English lookups.
- **Simple TSV typing stats**: commits are recorded in `%APPDATA%\Rime\cangjie_stats.tsv`. Run `python rime-weasel\scripts\view_stats.py` to see your Cangjie vs. English ratio and top words to practice in Cangjie.

### Install
```powershell
powershell -ExecutionPolicy Bypass -File .\rime-weasel\scripts\install_to_weasel.ps1
```

---

## Option 2: Standalone Windows Floating Top Bar (`floating-bar/`)

A lightweight always-on-top bar inspired by Gboard's top translate bar (no visual keyboard, Python 3.9+ stdlib only):
- Normal Cangjie 3 & 5 typing + `*` wildcard + next-word phrase prediction
- Live English → Traditional Chinese word prediction + Cangjie codes (`Tab` to toggle)
- Auto Chinese → Cangjie reverse lookup (paste/type any Chinese word)
- Direct Unicode injection into any active Windows app (`Ctrl + Alt + Space` to show/hide)

### Run
Double-click `floating-bar\launch.bat` (or `floating-bar\launch_hidden.vbs` for no console window).

---

## Data Sources
- Cangjie 3 & Cangjie 5 tables (`fcitx-table-extra`)
- Traditional Chinese frequency & phrase lexicon (`rime-essay`)
- English ↔ Traditional Chinese dictionary (`CC-CEDICT`)
- Traditional Chinese related-words prediction library (`kenspc/rime-predict-zh` / `predict-zht.db`, 54,381 entries)
