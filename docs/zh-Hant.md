# Cangjie Flow · 倉頡

**Windows 11 x64 · v0.1.0 預覽版**　[English](../README.md)　[編譯及測試](build.md)

支援倉頡三代、五代、速成、英譯中文、英文拼字及聯想字。內置離線字典、獨立設定介面和安裝程式，毋須安裝小狼毫。

**[下載 CangjieFlow-Setup.exe（21.1 MiB）](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.1.0-preview/CangjieFlow-Setup.exe)**　[核對 SHA-256](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.1.0-preview/SHA256SUMS.txt)

![輸入設定及繁簡切換](screens/settings-zh.png)

## 安裝及切換

1. 支援 64 位元 Windows 11，內置 32 位元和 64 位元文字服務。測試電腦已加入「中文（繁體，香港特別行政區）」語言。
2. 此預覽版**未經數碼簽署**，Windows 可能顯示「未知的發行者」。請核對下載來源和 SHA-256，再決定是否授權安裝。
3. 執行 **CangjieFlow-Setup.exe**，選擇「安裝」。Windows 需要系統管理員授權才能註冊輸入法。程式會保留其他鍵盤及原有預設鍵盤。
4. 按 **Win + Space**，選擇 **Cangjie Flow · 倉頡**。在文字欄輕按 **Shift** 切換中英，游標旁會短暫顯示 **中**、**简** 或 **EN**。
5. 在開始功能表搜尋 **Cangjie Flow Settings**，左下角可選「繁體中文」。設定會自動儲存，回到輸入欄即可使用。可在「試打區」練習，試打時切換語言不影響其他程式。

若鍵盤清單沒有顯示 Flow，請查看 Windows 的繁體中文語言選項，並重新開啟需要打字的程式。

## 試打例子

| 功能 | 操作 | 預期結果 |
| --- | --- | --- |
| 預測倉頡碼 | 輸入 `on` | 「你 ～火」提示餘下的字根，完整碼優先 |
| 聯想字 | `onf` → 空白鍵 → Tab → Tab | 你好嗎 |
| 廣東話聯想 | `rmmr` → 空白鍵 → Tab → Tab | 唔該晒 |
| 繁簡轉換 | Ctrl + Shift + 4，然後 `oiar` → 空白鍵 → `grmbc` → 空白鍵 | 仓颉，切回繁體則為倉頡 |
| 速成 | 在設定選「速成」，輸入 `of` 再按空白鍵 | 你 |
| 英譯中文 | 中文模式輸入 `apple` 再按空白鍵 | 蘋果 |
| 保留英文原文 | 英文模式輸入 `git` 再按 Enter | 保留 git，不會變成 got，不加空格，Enter 交回程式 |
| 修正拼字 | 輸入 `simlar` 再按 Tab | similar，後加一個空格 |
| 英文聯想 | 輸入 `good` → 空白鍵 → Tab | good morning，後加一個空格 |

![試打區的倉頡碼預測](screens/practice-zh.png)

## 常用按鍵

- **Shift** 輕按切換中英。按住 Shift 打大寫字母或使用快捷鍵，不會切換模式。
- **Ctrl + Shift + 4** 切換繁體與簡體，兩者使用相同倉頡碼。單字轉換遇到一字多義時，結果可能需要手動修改。
- **Tab** 選本頁第一項。按 **1 至 8** 或用滑鼠選其他候選字。
- **↑ / ↓** 選擇候選字，**PgUp / PgDn** 翻頁，**Esc** 取消輸入或收起建議。
- **空白鍵** 在中文模式確認所選的字。在英文模式保留原有拼字，加上一個空格。
- **Win + V** 使用 Windows 的剪貼簿記錄。Flow 不會讀取剪貼簿。

英文選字後預設加一個空格，中文則不加。可在「英文」關閉自動空格或英文建議。在「外觀」可調整磨砂玻璃、深淺色、字體大小及倉頡碼提示。

## 相容模式及遊戲

預設「自動」會因應程式選擇輸入方式。在《英雄聯盟》遊戲程式，或支援插入文字但拒絕顯示組字的文字欄，Flow 可在候選視窗顯示未完成的倉頡碼，選字後才輸入中文。這個模式會直接輸入英文，不顯示英文建議。

遊戲必須接受 Windows 文字服務。若程式完全封鎖第三方輸入法，Flow 無法在裏面執行。**未在《英雄聯盟》遊戲聊天中實測。** Flow 不會修改遊戲檔案或 Vanguard。

## 私隱及移除

輸入法在本機運作，毋須登入。只儲存模式、偏好設定和介面語言，不會記錄打字內容。用作聯想的短期內容會在離開文字欄時清除。

更新時重新執行安裝程式。如需移除，請先切換至其他鍵盤，再前往 **Windows 設定 → 應用程式 → 已安裝的應用程式 → Cangjie Flow → 解除安裝**。偏好設定會保留。如有使用中的舊檔案，可在重新啟動 Windows 後完成清理。

[字典來源及授權](../notices/Sources.txt)　[聯想字資料來源](../data/attribution.txt)　[舊版小狼毫專案](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/legacy-weasel)
