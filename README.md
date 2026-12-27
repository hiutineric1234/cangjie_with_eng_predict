# Cangjie Flow · 倉頡

**Windows 11 x64 · v0.2.2 Preview**  |  [繁體中文](docs/zh-Hant.md)  |  [Build and test](docs/build.md)  |  [Checks and limitations](docs/validation.md)

Type Traditional or Simplified Chinese with Cangjie 3, Cangjie 5 or Quick (速成). Tap **Shift** for English. The keyboard runs locally and includes its own settings app, installer and offline dictionaries. No Weasel installation is required.

**[Download CangjieFlow-Setup.exe · 27.9 MiB](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.2.2-preview/CangjieFlow-Setup.exe)**  ·  [SHA-256](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.2.2-preview/SHA256SUMS.txt)  ·  [Previous preview](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/v0.1.0-preview)

This preview is **unsigned**. Review the source and [check the file hash](docs/build.md#check-a-download) before granting Windows administrator approval.

![Cangjie Flow settings with the input method, character set and language controls](docs/screens/settings.png)

## Install or update

1. Run **CangjieFlow-Setup.exe** and select **Install** or **Update**. Setup registers both 32-bit and 64-bit text services and adds Flow to your keyboard list. It keeps the default keyboard and other input methods.
2. Press **Win + Space** and select **Cangjie Flow · 倉頡**. If it is missing, check your Windows Traditional Chinese language options. Testing used Chinese (Traditional, Hong Kong SAR).
3. Reopen apps that were running during the update. A running app can keep the old keyboard loaded. Windows may finish removing those files at the next restart.
4. Open **Cangjie Flow Settings** from Start. **Try typing** uses a private practice area. Select **Shortcuts** to change the keys or **Quick tools** to save your own phrases.

**Still seeing the old behavior?** In the practice area, type `you` in Chinese mode and tap Shift. If Flow keeps `you` there but an older app picks 你, fully exit that app, including its background process, and reopen it. Opening another tab can reuse the same process. Save your work before restarting Windows if several apps are affected. Developers can [check which version each app has loaded](docs/validation.md#check-for-an-old-copy).

## Keep your language between apps

Choose **EN**, then move from a browser to another text field that uses Flow. It stays in English until you switch back. The same applies to **中** and **简**. Only the language and script follow you. A new field starts with a fresh suggestion history.

If you start typing `you` while the badge says **中**, tap **Shift** once. Flow writes exactly `you`, adds no space and changes to **EN**. To accept a Chinese candidate, use Space or Tab before switching. Holding Shift for a capital or shortcut keeps your current language.

Flow cannot select itself in an app that uses a different Windows keyboard. Check **Win + Space** in that app.

## Quick tools and editable shortcuts

In a text field, press **Ctrl + ;** or click the four squares on the candidate window. Press a number or letter to open a tool. The direct shortcuts also work in English mode.

| Tool | Menu key | Direct shortcut | What you can do |
| --- | --- | --- | --- |
| Clipboard | 1 or V | **Ctrl + Shift + ;** | Choose a Windows clipboard text entry and insert it without replacing the current clipboard. |
| Phrases | 2 or P | **Ctrl + Alt + P** | Choose from 32 built-in replies or up to 48 personal entries. Type a keyword such as `thanks`. |
| Emoji | 3 or E | **Ctrl + Alt + E** | Search 1,923 emoji by English keyword. Try `heart` or `hk`. Use ← → to browse groups and `.` to cycle skin tones. |
| Symbols | 4 or S | **Ctrl + Alt + S** | Insert punctuation, brackets, arrows, currency and mathematical symbols. |
| Date and time | 5 or D | **Ctrl + Alt + D** | Choose a local date, time or weekday in one of ten formats. |

**Inside a picker**, use 1–8 or click a row. Tab picks the first visible entry. Space or Enter picks the highlighted entry. PgUp and PgDn turn pages. Backspace removes a search letter or returns to the menu. Esc restores an unfinished word. If you select an entry while composing, Flow finishes the word and inserts the entry.

![Quick tools menu](docs/screens/tools.png)
![Colour emoji picker](docs/screens/emoji.png)

**Change a shortcut** in **Cangjie Flow Settings → Shortcuts**. Click the binding and press your new combination. Backspace or × clears it, Esc cancels, and **Reset shortcuts** restores all nine defaults. Use Ctrl or Alt with a letter, number or punctuation key, a function key, or a modified Space. A single Shift is reserved for language switching and plain Tab for first-choice selection. Flow detects duplicate bindings inside the IME. If an app uses the same keys, change or clear the Flow binding. Settings apply when you return to a text field.

![Shortcut editor showing all nine defaults](docs/screens/shortcuts.png)

<details>
<summary>Personal phrases and clipboard privacy</summary>

Open **Quick tools → My phrases**. Enter one phrase per line, then click **Save phrases** or press Ctrl + S. Each line can contain up to 120 UTF-16 code units. Blank lines, leading and trailing spaces and duplicates are removed. Personal entries appear first in both languages, preserving the saved spelling. Clear the box and save to remove them. The entries are stored as plain text in your Windows account. Keep passwords and verification codes out of this list.

**Clipboard** requests text only when you open that picker. It can display up to 25 Windows history items. Entries larger than 16,384 UTF-16 code units are skipped. The one-line preview does not change the inserted text. With history disabled or empty, Flow can show the current text unless it detects an exclusion marker. If access is denied, use **Win + V** to open the Windows panel. Flow never enables history, changes the clipboard, installs a listener or saves a separate clipboard history. You can turn off the clipboard picker or all quick tools.

Practice uses synthetic clipboard entries and built-in phrases. Emoji appearance depends on the app and the Windows font version.

![Quick tools settings with a personal phrase editor](docs/screens/quick-tools.png)
![Sample clipboard entries in practice](docs/screens/clipboard.png)
![Built-in Cantonese responses](docs/screens/phrases.png)

</details>

## Try typing

| Goal | Default keys | Result |
| --- | --- | --- |
| Complete a partial code | `on` | Find 你 with the remaining radical ～火. |
| Recover one incorrect key | `onr`, then 2 | 你. The ≈ 人弓火 ONF hint shows the corrected code. |
| Continue a phrase | `onf`, Space, Tab, Tab | 你好嗎 |
| Cantonese | `rmmr`, Space, Tab, Tab | 唔該晒 |
| Mix Cantonese and English | `gihab`, Space, `hqi`, Space, Tab, Tab | 幫我check下 |
| Use a longer context | `hda`, Space, `etcu`, Space, 2, 1 | 香港特別行政區政府 |
| Change script | Ctrl + Shift + 4, then `oiar`, Space, `grmbc`, Space | 仓颉. Repeat the shortcut for 倉頡. |
| Translate in Chinese mode | `apple`, Space | 蘋果. Use a backtick first for translation only. |
| Try Quick | Select Quick and type `of`, Space | 你 |
| Started in Chinese by mistake | Type `you`, tap Shift, type `Tube`, press Enter | `youTube` and the next field stays in EN. |
| Type a web address | In EN, type `google.com` | The period stays after `google`. The caret stays after the text you typed. |
| Keep an English word | Switch to EN, type `git`, Enter | The app receives Enter. The word stays `git` with no added space. |
| Select an English correction | `simlar`, Tab | `similar` followed by one space |
| Continue an English phrase | `good`, Space, Tab | `good morning` followed by one space |

![One-key correction with code hints](docs/screens/correction.png)
![English suggestion for simlar](docs/screens/english.png)

**One-key correction** is enabled for 3–5 letter codes in Cangjie 3 and 5. It looks for a single substitution and gives nearby keys extra weight. All exact matches stay ahead of corrections. Choose a marked fix explicitly by number, click or the first-item shortcut. Space, Enter and tapping Shift never accept a marked fix. In **Chinese**, you can turn off one-key correction, Hong Kong conversation or mixed English suggestions individually.

The expanded [offline index](data/suggestions.json) contains 618,563 distinct Chinese context and suggestion pairs and 67,349 English pairs. Script variants are counted once. It combines [Rime Cantonese](https://github.com/rime/rime-cantonese), [McBopomofo](https://github.com/openvanilla/McBopomofo/tree/master/Source/Data), [Jieba](https://github.com/fxsjy/jieba), conversation data and rules from the [companion Android keyboard](https://github.com/hiutineric1234/android_canjie_keyboard_with_english_predict). See the [credits](notices/Sources.txt) and [build notes](docs/build.md).

## Everyday controls

| Default key | Action |
| --- | --- |
| **Shift** | Switch between Chinese and English on release. Holding Shift for a capital, selection or shortcut keeps your language. |
| **Ctrl + Shift + 4** | Switch between Traditional and Simplified Chinese. |
| **Tab** | Choose the first item on the current page when a menu is visible. |
| **1–8** or click | Choose a specific suggestion. |
| **↑ / ↓** and **PgUp / PgDn** | Move the highlight or change pages. |
| **Space** | In Chinese, accept an ordinary highlighted candidate. In English, keep your spelling and insert a space. |
| **Enter** | Outside the pickers, finish the literal input and pass Enter through to the app. |
| **Esc** | Cancel a composition or dismiss suggestions. |

In English, Flow inserts a pending word and its punctuation in the same edit. This keeps the period after `google` even in Windows text fields that display the word only when it is complete. Typing punctuation preserves the letters you entered and adds no space. Selecting an English word normally adds one trailing space. Chinese choices add none.

**Appearance** controls the glass effect, theme, text size and hints. The mode badge normally closes after about 650 ms. You can type immediately.

## Compatibility, privacy and removal

**Automatic** uses standard Windows composition in most apps. In the League of Legends game executable or an editor that refuses inline composition, Flow can keep unfinished Chinese codes in its own candidate window and insert completed text. English keys then pass directly to the app. The host must support Windows text services. **In-game League chat remains unverified.** Quick tools are disabled in the game, in secure or private fields identified by Windows, and in hosts requiring their own candidate UI. Flow does not change game files or Vanguard.

<details>
<summary>View compatibility settings</summary>

![Compatibility settings](docs/screens/compatibility.png)

</details>

The Rust keyboard runs inside Windows Text Services Framework (TSF) hosts. It has no background server, account, online dictionary, telemetry, global keyboard hook or automatic updater. Leaving the field clears the short suggestion context. Flow stores preferences, mode, shortcuts and explicitly saved phrases under `HKCU\Software\CangjieFlow`. It does not save typed words for training. Simplified output uses character mappings and can require manual correction in ambiguous contexts.

To remove Flow, switch to another keyboard, then choose **Windows Settings → Apps → Installed apps → Cangjie Flow → Uninstall**. Settings and saved phrases remain for reinstalling. To remove personal phrases first, clear the phrase editor and save.

[Source](native) · [Settings and installer](app) · [Build scripts](scripts) · [Data licences](notices/Sources.txt) · [Earlier predictions](data/attribution.txt) · [Previous Weasel version](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/legacy-weasel) · [Separate floating-bar utility](floating-bar)
