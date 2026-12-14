# RIME Cangjie + English-to-Chinese Keyboard Layout (`rime-weasel`)

Native Windows IME keyboard layout schemas for **RIME / 小狼毫 (Weasel)** (`Win + Space`), combining standard QWERTY **倉頡 (Cangjie 3 & 5)** with **English → Traditional Chinese word prediction + per-character Cangjie radical hints**.

## Included Schemas (Switch with `F4` or `Ctrl + `` ` ``)

1. **`倉頡三代·英譯` (`cangjie3_en`)**
   - Standard QWERTY Cangjie 3 (`A=日, B=月, C=金...`) ranked by RIME Essay static frequencies (**100% fixed order** for Cangjie muscle memory).
   - **Type English words directly** (e.g., `apple`, `go`, `do`, `can`, `computer`, `happy`) — or use **`` ` `` + English** (`` `app ``) for English-only mode — to predict Traditional Chinese words **displaying Cangjie radicals** (`蘋果 〔廿卜竹金 田木〕`).
2. **`英譯中文·倉頡` (`en_zh_cangjie`)**
   - Pure English → Traditional Chinese prediction mode (no Cangjie characters mixed in).
   - Every candidate automatically displays its per-character Cangjie 3 radicals (`1. 蘋果 〔廿卜竹金 田木〕`).
3. **`倉頡五代·英譯` (`cangjie5_en`)**
   - Same as `cangjie3_en`, using Cangjie 5.

### `F4` Menu Switches
- **`僅倉頡字根` / `倉頡字根+英碼`**: Default shows Cangjie radicals only (`〔廿卜竹金 田木〕`); toggle to include QWERTY keys (`〔廿卜竹金 田木 | TYHC WD〕`).
- **`只出中文字` / `出字帶倉頡碼`**: Commit the Chinese word alone (`蘋果`) or with its Cangjie code (`蘋果（廿卜竹金 田木）`).
- **`關閉聯想` / `開啟聯想`**: Related-words next-word prediction powered by `predict.db` (54,381 Traditional Chinese associations from `kenspc/rime-predict-zh`). **OFF by default** while learning Cangjie; press `F4` → `開啟聯想` anytime to enable.

## Personal English Boost & Cangjie Practice Stats
- Commits are logged locally to `%APPDATA%\Rime\cangjie_stats.tsv` via `rime/lua/typing_stats.lua` (no LevelDB lock risk).
- **Fixed Cangjie, Adaptive English**: Normal Cangjie order never changes; English → Chinese candidates automatically boost your personally preferred words (e.g. `多謝` over `謝謝`).
- **View your stats & Cangjie practice list**:
  ```powershell
  python .\scripts\view_stats.py
  ```

## Quick Install on Windows (Weasel)

1. Install [RIME Weasel (小狼毫)](https://rime.im/download/) if not already installed.
2. Run:
   ```powershell
   powershell -ExecutionPolicy Bypass -File .\scripts\install_to_weasel.ps1
   ```
3. Press **`Win + Space`** to select **小狼毫 (Weasel)**, then press **`F4`** (or **`Ctrl + `` ` ``**) to choose **`倉頡三代·英譯`** or **`英譯中文·倉頡`**.

## Key Map (Standard QWERTY Cangjie)

`A=日  B=月  C=金  D=木  E=水  F=火  G=土  H=竹  I=戈  J=十  K=大  L=中  M=一`  
`N=弓  O=人  P=心  Q=手  R=口  S=尸  T=廿  U=山  V=女  W=田  X=難  Y=卜  Z=重`
