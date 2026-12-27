# Cangjie Flow · 倉頡

**Windows 11 x64 · v0.2.2 預覽版**　[English](../README.md)　[編譯及測試](build.md)　[實測結果與限制](validation.md)

支援倉頡三代、五代、速成、英譯中文、英文拼字及聯想字。內置離線字典，設有獨立設定介面及安裝程式，毋須安裝小狼毫。

**[下載 CangjieFlow-Setup.exe（27.9 MiB）](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.2.2-preview/CangjieFlow-Setup.exe)**　[核對 SHA-256](https://raw.githubusercontent.com/hiutineric1234/cangjie_with_eng_predict/downloads/v0.2.2-preview/SHA256SUMS.txt)　[上一個版本](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/v0.1.0-preview)

此預覽版**未經數碼簽署**，Windows 可能顯示「未知的發行者」。請先核對來源及[檔案雜湊值](build.md#check-a-download)，再決定是否允許安裝程式取得系統管理員權限。

![輸入設定及繁簡切換](screens/settings-zh.png)

## 安裝及更新

1. 執行 **CangjieFlow-Setup.exe**，選擇「安裝」或「更新」。安裝程式會註冊 32 位元和 64 位元文字服務，並保留原有鍵盤及預設輸入法。
2. 按 **Win + Space**，選擇 **Cangjie Flow · 倉頡**。如清單沒有顯示 Flow，請查看 Windows 的繁體中文語言選項。測試電腦已加入「中文（繁體，香港特別行政區）」。
3. 更新前已開啟的程式可能仍使用舊版，請關閉並重新開啟該程式。Windows 會在下次重新啟動時清理仍在使用的舊檔案。
4. 在開始功能表搜尋 **Cangjie Flow Settings**，左下角可選「繁體中文」。在「試打區」練習不會改變其他程式的輸入模式。

**更新後仍然選錯字？** 在「試打區」切到中文，輸入 `you` 再輕按 Shift。如試打區正確保留 `you`，但其他程式仍選了「你」，請完全退出該程式，包括背景程序，再重新開啟。只開新分頁可能仍然使用舊版。如有多個程式受影響，可先儲存工作，再重新啟動 Windows。亦可[查看程式載入的版本](validation.md#check-for-an-old-copy)。

## 跨程式記住輸入模式

切換至 **EN** 後，從瀏覽器轉到另一個使用 Flow 的文字欄，仍會沿用英文，直至你切回中文。**中** 和 **简** 亦會保留。聯想內容會在離開文字欄時清除。

例如在 **中** 模式誤打了 `you`，輕按一次 **Shift** 即可原樣輸出 `you`，不會加空格，並切換至 **EN**。如要選取中文字，請先按空白鍵或 Tab，再切換模式。按住 Shift 打大寫字母或使用快捷鍵時，模式保持不變。

如某個程式已選擇其他 Windows 鍵盤，可按 **Win + Space** 確認該程式正在使用 Flow。

## 快選工具與自訂快捷鍵

在文字欄按 **Ctrl + ;**，或點選候選視窗右上角的四格圖示，再按數字或英文字母。中英文模式均可直接開啟以下工具。

| 快選工具 | 選單按鍵 | 預設快捷鍵 | 用法 |
| --- | --- | --- | --- |
| 剪貼簿 | 1 或 V | **Ctrl + Shift + ;** | 選取 Windows 剪貼簿文字，貼上時保留換行，亦不會改寫剪貼簿。 |
| 常用語 | 2 或 P | **Ctrl + Alt + P** | 內置 32 句中英常用語，可另存 48 句。輸入 `thanks` 等英文關鍵字搜尋。 |
| 表情符號 | 3 或 E | **Ctrl + Alt + E** | 輸入 `heart` 或 `hk` 搜尋 1,923 個表情符號。按 ← → 切換分類，按 `.` 輪流選擇膚色。 |
| 常用符號 | 4 或 S | **Ctrl + Alt + S** | 選取標點、括號、箭嘴、貨幣和數學符號。 |
| 日期及時間 | 5 或 D | **Ctrl + Alt + D** | 提供十款本機日期、時間及星期格式。 |

**在快選視窗內**，按 1 至 8 或點選項目，Tab 選本頁第一項，空白鍵或 Enter 選反白項目。按 PgUp 和 PgDn 翻頁。退格鍵可刪除搜尋字母，或返回選單。按 Esc 可繼續輸入未完成的倉頡碼。組字期間選取快選項目，Flow 會先完成原有輸入，再插入該項目。

![快選選單](screens/tools.png)
![搜尋表情符號](screens/emoji-search.png)

**修改快捷鍵**　開啟「Cangjie Flow Settings → 快捷鍵」，點選原有按鍵，再按下新組合。按退格鍵或點 × 清除，按 Esc 取消。「還原快捷鍵」可恢復九個預設按鍵。可用 Ctrl 或 Alt 配合字母、數字或標點，也可用功能鍵或組合空白鍵。單按 Shift 用於切換中英，單按 Tab 用於選取本頁第一項。若與 Flow 內其他功能重複，設定頁會提示你。如與另一個程式的快捷鍵重複，可自行修改或清除。返回文字欄後生效。

![九個可自訂快捷鍵](screens/shortcuts-zh.png)

### 自訂常用語

前往「快選工具 → 我的常用語」，每行輸入一句，再按「儲存常用語」或 Ctrl + S。每行最多 120 個 UTF-16 編碼單位。儲存時會移除空白行、首尾空格和重複句子。自訂內容排在中英文清單最前面，保留儲存時的原文。清空文字框再儲存即可刪除。常用語會以純文字存於 Windows 帳戶，請勿儲存密碼或驗證碼。

![快選工具與我的常用語](screens/quick-tools-zh.png)

### 剪貼簿私隱

Flow 只在你開啟快選剪貼簿時要求讀取文字，最多顯示 25 項。超過 16,384 個 UTF-16 編碼單位的內容會略過。單行預覽不會改變實際貼上的文字。若 Windows 剪貼簿記錄已關閉或沒有內容，Flow 可顯示目前的文字，並略過偵測到排除標記的項目。如 Windows 拒絕存取，可按 **Win + V** 使用系統面板。

Flow 不會啟用系統記錄、監聽或改寫剪貼簿，亦不會另存一份記錄。你可以在「快選工具」關閉剪貼簿或整個選單。「試打區」只使用剪貼簿範例及內置常用語。表情符號能否正常顯示取決於程式及 Windows 字型版本。

## 試打例子

| 功能 | 預設操作 | 預期結果 |
| --- | --- | --- |
| 預測倉頡碼 | 輸入 `on` | 「你 ～火」提示餘下的字根 |
| 倉頡一鍵容錯 | `onr` → 2 | 你，旁邊顯示 ≈ 人弓火 ONF |
| 聯想字 | `onf` → 空白鍵 → Tab → Tab | 你好嗎 |
| 廣東話聯想 | `rmmr` → 空白鍵 → Tab → Tab | 唔該晒 |
| 中英夾雜 | `gihab` → 空白鍵 → `hqi` → 空白鍵 → Tab → Tab | 幫我check下 |
| 較長詞組 | `hda` → 空白鍵 → `etcu` → 空白鍵 → 2 → 1 | 香港特別行政區政府 |
| 繁簡轉換 | Ctrl + Shift + 4，然後 `oiar` → 空白鍵 → `grmbc` → 空白鍵 | 仓颉，切回繁體則為倉頡 |
| 速成 | 在設定選「速成」，輸入 `of` 再按空白鍵 | 你 |
| 英譯中文 | 中文模式輸入 `apple` 再按空白鍵 | 蘋果 |
| 誤用中文模式 | 輸入 `you`，輕按 Shift，再輸入 `Tube` 和按 Enter | 保留 `youTube`，下一個文字欄沿用英文 |
| 輸入網址 | 英文模式輸入 `google.com` | 句點緊接在 `google` 後面，游標停在已輸入的文字後方 |
| 保留英文原文 | 英文模式輸入 `git` 再按 Enter | 保留 git，不會變成 got，不加空格，Enter 交回程式 |
| 英文拼字 | 輸入 `simlar` 再按 Tab | similar，後加一個空格 |
| 英文聯想 | 輸入 `good` → 空白鍵 → Tab | good morning，後加一個空格 |

![打錯一碼時顯示正確的倉頡碼](screens/correction.png)
![內置廣東話常用語](screens/phrases.png)

**倉頡一鍵容錯** 預設開啟，適用於三代和五代的 3 至 5 碼輸入。Flow 會嘗試替換一個字母，優先考慮相鄰按鍵。完整碼相符的字仍然排在修正字之前。用數字、滑鼠或選取本頁第一項的快捷鍵確認。空白鍵、Enter 或輕按 Shift 都不會自動選取標有 ≈ 的修正字。在「中文」可分別開關一鍵容錯、香港口語及中英夾雜。

[離線聯想字典](../data/suggestions.json) 收錄 618,563 組中文及 67,349 組英文的上文與建議配對。相同的繁簡組合只計一次。資料來自 [Rime 粵拼](https://github.com/rime/rime-cantonese)、[小麥注音](https://github.com/openvanilla/McBopomofo/tree/master/Source/Data)、[Jieba](https://github.com/fxsjy/jieba)、對話語料及[同系列 Android 鍵盤](https://github.com/hiutineric1234/android_canjie_keyboard_with_english_predict)。

![試打區的倉頡碼預測](screens/practice-zh.png)

## 常用按鍵

- **Shift** 輕按切換中英。按住 Shift 打大寫字母或使用快捷鍵，不會切換模式。
- **Ctrl + Shift + 4** 切換繁體與簡體，兩者使用相同倉頡碼。單字轉換遇到一字多義時，結果可能需要手動修改。
- **Tab** 選本頁第一項。按 **1 至 8** 或用滑鼠選其他候選字。
- **↑ / ↓** 選擇候選字，**PgUp / PgDn** 翻頁，**Esc** 取消輸入或收起建議。
- **空白鍵** 在中文模式確認一般候選字。在英文模式保留原有拼字，加上一個空格。

英文選字後預設加一個空格，中文則不加。可在「英文」關閉自動空格或英文建議。在「外觀」可調整磨砂玻璃、深淺色、字體大小及倉頡碼提示。

英文模式輸入標點時，Flow 會同時輸入剛打的英文字和標點，保留原本的拼字，不加空格。即使某些 Windows 文字欄要等到完成組字才顯示文字，句點仍會跟在 `google` 後面。

## 相容模式、私隱及移除

預設「自動」會因應程式選擇輸入方式。在《英雄聯盟》遊戲程式，或支援插入文字但拒絕顯示組字的文字欄，Flow 可在候選視窗顯示未完成的倉頡碼，選字後才輸入中文。這個模式會直接輸入英文。遊戲必須接受 Windows 文字服務。**未在《英雄聯盟》遊戲聊天中實測。** Flow 不會修改遊戲檔案或 Vanguard。快選工具在遊戲中、已標示的私密欄位及只容許程式自行顯示候選字的環境下停用。

Flow 在本機運作，毋須登入。模式、偏好設定、快捷鍵及手動儲存的常用語位於 `HKCU\Software\CangjieFlow`。離開文字欄後會清除短期聯想內容，不會儲存打字記錄作訓練。

如需移除，先切換至其他鍵盤，再前往 **Windows 設定 → 應用程式 → 已安裝的應用程式 → Cangjie Flow → 解除安裝**。偏好設定及自訂常用語會保留。如需刪除常用語，請在移除前清空並儲存清單。

[字典來源及授權](../notices/Sources.txt)　[聯想字資料來源](../data/attribution.txt)　[舊版小狼毫專案](https://github.com/hiutineric1234/cangjie_with_eng_predict/tree/legacy-weasel)
