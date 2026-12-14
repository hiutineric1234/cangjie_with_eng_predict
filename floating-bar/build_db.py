"""
Build the local SQLite database for Cangjie Bar from open-source tables:
  - Cangjie 3 (cj3_fcitx.txt)
  - Cangjie 5 (cj5_fcitx.txt)
  - RIME Essay Traditional Chinese frequency lexicon (essay.txt)
  - CC-CEDICT Traditional Chinese <-> English dictionary (cedict_ts.u8.gz)
"""

import gzip
import math
import os
import re
import sqlite3
import time
import urllib.request

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
RAW_DIR = os.path.join(BASE_DIR, "data", "raw")
DB_PATH = os.path.join(BASE_DIR, "data", "cangjie_bar.db")

RAW_SOURCES = {
    "cj3_fcitx.txt": "https://raw.githubusercontent.com/fcitx/fcitx-table-extra/master/tables/cangjie3.txt",
    "cj5_fcitx.txt": "https://raw.githubusercontent.com/fcitx/fcitx-table-extra/master/tables/cangjie5.txt",
    "essay.txt": "https://raw.githubusercontent.com/rime/rime-essay/master/essay.txt",
    "cedict_ts.u8.gz": "https://www.mdbg.net/chinese/export/cedict/cedict_1_0_ts_utf-8_mdbg.txt.gz",
}


def ensure_raw_files():
    os.makedirs(RAW_DIR, exist_ok=True)
    for filename, url in RAW_SOURCES.items():
        dest = os.path.join(RAW_DIR, filename)
        if os.path.exists(dest) and os.path.getsize(dest) > 1024:
            continue
        print(f"Downloading {filename} ...")
        req = urllib.request.Request(url, headers={"User-Agent": "CangjieBar/1.0"})
        with urllib.request.urlopen(req, timeout=30) as resp, open(dest, "wb") as out:
            out.write(resp.read())
        print(f"  Saved {filename} ({os.path.getsize(dest):,} bytes)")

# Curated high-frequency everyday Traditional Chinese mappings (HK/TW friendly)
# so common English words always rank naturally at the top.
CURATED_EN_ZH = [
    ("hello", "你好", "hello"),
    ("hi", "你好", "hi"),
    ("hey", "嗨", "hey"),
    ("thanks", "謝謝", "thanks"),
    ("thanks", "多謝", "thanks (Cantonese/HK)"),
    ("thank you", "謝謝你", "thank you"),
    ("thank you", "多謝", "thank you (HK)"),
    ("thank", "謝謝", "thank"),
    ("sorry", "對不起", "sorry"),
    ("sorry", "不好意思", "sorry / excuse me"),
    ("excuse me", "不好意思", "excuse me"),
    ("please", "請", "please"),
    ("ok", "好", "ok"),
    ("okay", "好的", "okay"),
    ("yes", "是", "yes"),
    ("yes", "好", "yes / okay"),
    ("no", "不", "no"),
    ("no", "沒有", "no / none"),
    ("good", "好", "good"),
    ("bad", "不好", "bad"),
    ("bad", "壞", "bad"),
    ("morning", "早上", "morning"),
    ("good morning", "早安", "good morning"),
    ("good morning", "早晨", "good morning (HK)"),
    ("good night", "晚安", "good night"),
    ("night", "晚上", "night"),
    ("afternoon", "下午", "afternoon"),
    ("bye", "拜拜", "bye"),
    ("goodbye", "再見", "goodbye"),
    ("happy", "開心", "happy"),
    ("happy", "快樂", "happy"),
    ("sad", "傷心", "sad"),
    ("sad", "難過", "sad"),
    ("angry", "生氣", "angry"),
    ("tired", "累", "tired"),
    ("hungry", "餓", "hungry"),
    ("busy", "忙", "busy"),
    ("love", "愛", "love"),
    ("like", "喜歡", "like"),
    ("want", "想要", "want"),
    ("need", "需要", "need"),
    ("know", "知道", "know"),
    ("think", "想", "think"),
    ("understand", "明白", "understand"),
    ("help", "幫忙", "help"),
    ("help", "幫助", "help"),
    ("eat", "吃", "eat"),
    ("drink", "喝", "drink"),
    ("sleep", "睡覺", "sleep"),
    ("go", "去", "go"),
    ("come", "來", "come"),
    ("see", "看", "see"),
    ("look", "看", "look"),
    ("listen", "聽", "listen"),
    ("say", "說", "say"),
    ("speak", "說", "speak"),
    ("talk", "聊", "talk"),
    ("write", "寫", "write"),
    ("read", "讀", "read"),
    ("buy", "買", "buy"),
    ("sell", "賣", "sell"),
    ("play", "玩", "play"),
    ("work", "工作", "work"),
    ("study", "學習", "study"),
    ("learn", "學習", "learn"),
    ("wait", "等", "wait"),
    ("find", "找", "find"),
    ("give", "給", "give"),
    ("take", "拿", "take"),
    ("make", "做", "make"),
    ("do", "做", "do"),
    ("open", "打開", "open"),
    ("close", "關閉", "close"),
    ("start", "開始", "start"),
    ("stop", "停止", "stop"),
    ("finish", "完成", "finish"),
    ("send", "發送", "send"),
    ("call", "打電話", "call"),
    ("meet", "見面", "meet"),
    ("water", "水", "water"),
    ("tea", "茶", "tea"),
    ("coffee", "咖啡", "coffee"),
    ("milk", "牛奶", "milk"),
    ("food", "食物", "food"),
    ("rice", "飯", "rice"),
    ("noodle", "麵", "noodle"),
    ("bread", "麵包", "bread"),
    ("apple", "蘋果", "apple"),
    ("banana", "香蕉", "banana"),
    ("orange", "橙", "orange"),
    ("chicken", "雞", "chicken"),
    ("beef", "牛肉", "beef"),
    ("pork", "豬肉", "pork"),
    ("fish", "魚", "fish"),
    ("egg", "蛋", "egg"),
    ("computer", "電腦", "computer"),
    ("phone", "手機", "phone"),
    ("phone", "電話", "telephone"),
    ("keyboard", "鍵盤", "keyboard"),
    ("mouse", "滑鼠", "mouse"),
    ("screen", "螢幕", "screen"),
    ("internet", "網絡", "internet"),
    ("wifi", "無線網絡", "wifi"),
    ("email", "電郵", "email"),
    ("message", "訊息", "message"),
    ("file", "檔案", "file"),
    ("folder", "資料夾", "folder"),
    ("app", "應用程式", "app"),
    ("program", "程式", "program"),
    ("code", "程式碼", "code"),
    ("password", "密碼", "password"),
    ("search", "搜尋", "search"),
    ("download", "下載", "download"),
    ("upload", "上傳", "upload"),
    ("save", "儲存", "save"),
    ("delete", "刪除", "delete"),
    ("copy", "複製", "copy"),
    ("paste", "貼上", "paste"),
    ("translate", "翻譯", "translate"),
    ("word", "字", "word"),
    ("words", "詞語", "words"),
    ("sentence", "句子", "sentence"),
    ("language", "語言", "language"),
    ("english", "英文", "English"),
    ("chinese", "中文", "Chinese"),
    ("cangjie", "倉頡", "Cangjie"),
    ("cantonese", "廣東話", "Cantonese"),
    ("mandarin", "普通話", "Mandarin"),
    ("hong kong", "香港", "Hong Kong"),
    ("taiwan", "台灣", "Taiwan"),
    ("china", "中國", "China"),
    ("japan", "日本", "Japan"),
    ("time", "時間", "time"),
    ("today", "今天", "today"),
    ("tomorrow", "明天", "tomorrow"),
    ("yesterday", "昨天", "yesterday"),
    ("now", "現在", "now"),
    ("later", "稍後", "later"),
    ("day", "天", "day"),
    ("week", "星期", "week"),
    ("month", "月", "month"),
    ("year", "年", "year"),
    ("hour", "小時", "hour"),
    ("minute", "分鐘", "minute"),
    ("home", "家", "home"),
    ("house", "房子", "house"),
    ("room", "房間", "room"),
    ("school", "學校", "school"),
    ("office", "辦公室", "office"),
    ("company", "公司", "company"),
    ("shop", "商店", "shop"),
    ("restaurant", "餐廳", "restaurant"),
    ("hospital", "醫院", "hospital"),
    ("station", "車站", "station"),
    ("airport", "機場", "airport"),
    ("car", "車", "car"),
    ("bus", "巴士", "bus"),
    ("train", "火車", "train"),
    ("subway", "地鐵", "subway"),
    ("money", "錢", "money"),
    ("price", "價錢", "price"),
    ("free", "免費", "free"),
    ("cheap", "便宜", "cheap"),
    ("expensive", "貴", "expensive"),
    ("person", "人", "person"),
    ("people", "人們", "people"),
    ("friend", "朋友", "friend"),
    ("family", "家人", "family"),
    ("father", "爸爸", "father"),
    ("mother", "媽媽", "mother"),
    ("teacher", "老師", "teacher"),
    ("student", "學生", "student"),
    ("doctor", "醫生", "doctor"),
    ("boss", "老闆", "boss"),
    ("weather", "天氣", "weather"),
    ("rain", "下雨", "rain"),
    ("sun", "太陽", "sun"),
    ("hot", "熱", "hot"),
    ("cold", "冷", "cold"),
    ("big", "大", "big"),
    ("small", "小", "small"),
    ("new", "新", "new"),
    ("old", "舊", "old"),
    ("fast", "快", "fast"),
    ("slow", "慢", "slow"),
    ("easy", "容易", "easy"),
    ("hard", "困難", "hard"),
    ("important", "重要", "important"),
    ("problem", "問題", "problem"),
    ("question", "問題", "question"),
    ("answer", "答案", "answer"),
    ("idea", "想法", "idea"),
    ("meeting", "會議", "meeting"),
    ("project", "項目", "project"),
    ("report", "報告", "report"),
    ("book", "書", "book"),
    ("music", "音樂", "music"),
    ("movie", "電影", "movie"),
    ("game", "遊戲", "game"),
    ("photo", "照片", "photo"),
    ("video", "影片", "video"),
    ("news", "新聞", "news"),
    ("health", "健康", "health"),
    ("beautiful", "漂亮", "beautiful"),
    ("cute", "可愛", "cute"),
    ("funny", "有趣", "funny"),
    ("delicious", "好吃", "delicious"),
    ("where", "哪裡", "where"),
    ("when", "什麼時候", "when"),
    ("what", "什麼", "what"),
    ("who", "誰", "who"),
    ("why", "為什麼", "why"),
    ("how", "怎麼", "how"),
    ("because", "因為", "because"),
    ("but", "但是", "but"),
    ("and", "和", "and"),
    ("or", "或者", "or"),
    ("very", "非常", "very"),
    ("really", "真的", "really"),
    ("maybe", "可能", "maybe"),
    ("always", "總是", "always"),
    ("never", "從不", "never"),
    ("again", "再次", "again"),
    ("already", "已經", "already"),
    ("still", "仍然", "still"),
    ("here", "這裡", "here"),
    ("there", "那裡", "there"),
    # Core modals, auxiliaries, contractions & irregular/high-frequency verbs
    ("can", "可以", "can"),
    ("can", "能", "can"),
    ("can", "會", "can"),
    ("could", "可以", "could"),
    ("could", "能夠", "could"),
    ("will", "會", "will"),
    ("will", "將", "will"),
    ("would", "會", "would"),
    ("should", "應該", "should"),
    ("must", "必須", "must"),
    ("may", "可能", "may"),
    ("may", "可以", "may"),
    ("might", "可能", "might"),
    ("is", "是", "is"),
    ("am", "是", "am"),
    ("are", "是", "are"),
    ("was", "是", "was"),
    ("was", "曾是", "was"),
    ("were", "是", "were"),
    ("be", "是", "be"),
    ("been", "曾是", "been"),
    ("have", "有", "have"),
    ("has", "有", "has"),
    ("had", "有", "had"),
    ("had", "已經", "had"),
    ("dont", "不要", "don't"),
    ("dont", "不", "don't"),
    ("cant", "不能", "can't"),
    ("cant", "不可以", "can't"),
    ("wont", "不會", "won't"),
    ("didnt", "沒有", "didn't"),
    ("doesnt", "沒有", "doesn't"),
    ("doesnt", "不", "doesn't"),
    ("isnt", "不是", "isn't"),
    ("arent", "不是", "aren't"),
    ("im", "我是", "I'm"),
    ("youre", "你是", "you're"),
    ("its", "這是", "it's"),
    ("its", "它是", "it's"),
    ("go", "去", "go"),
    ("go", "走", "go"),
    ("goes", "去", "goes"),
    ("going", "去", "going"),
    ("going", "正在去", "going"),
    ("went", "去了", "went"),
    ("gone", "走了", "gone"),
    ("do", "做", "do"),
    ("does", "做", "does"),
    ("doing", "正在做", "doing"),
    ("doing", "做", "doing"),
    ("did", "做了", "did"),
    ("done", "完成", "done"),
    ("done", "做好", "done"),
    ("run", "跑", "run"),
    ("run", "跑步", "run"),
    ("runs", "跑", "runs"),
    ("running", "跑步", "running"),
    ("running", "跑", "running"),
    ("ran", "跑了", "ran"),
    ("get", "得到", "get"),
    ("get", "拿", "get"),
    ("gets", "得到", "gets"),
    ("getting", "正在拿", "getting"),
    ("getting", "變得", "getting"),
    ("got", "拿到", "got"),
    ("got", "得到", "got"),
    ("take", "拿", "take"),
    ("take", "帶", "take"),
    ("took", "拿了", "took"),
    ("taken", "拿了", "taken"),
    ("make", "做", "make"),
    ("make", "製作", "make"),
    ("made", "做了", "made"),
    ("made", "製作", "made"),
    ("use", "使用", "use"),
    ("use", "用", "use"),
    ("used", "使用過", "used"),
    ("used", "用過", "used"),
    ("using", "使用中", "using"),
    ("using", "正在用", "using"),
    ("try", "嘗試", "try"),
    ("try", "試", "try"),
    ("tried", "試過", "tried"),
    ("trying", "嘗試", "trying"),
    ("put", "放", "put"),
    ("set", "設定", "set"),
    ("set", "放", "set"),
    ("ask", "問", "ask"),
    ("ask", "請", "ask"),
    ("asked", "問了", "asked"),
    ("tell", "告訴", "tell"),
    ("told", "告訴了", "told"),
    ("give", "給", "give"),
    ("gave", "給了", "gave"),
    ("find", "找到", "find"),
    ("find", "找", "find"),
    ("found", "找到了", "found"),
    ("keep", "保持", "keep"),
    ("keep", "保留", "keep"),
    ("kept", "保留了", "kept"),
    ("let", "讓", "let"),
    ("leave", "離開", "leave"),
    ("left", "離開了", "left"),
    ("left", "左邊", "left"),
    ("ate", "吃了", "ate"),
    ("eating", "正在吃", "eating"),
    ("drank", "喝了", "drank"),
    ("bought", "買了", "bought"),
    ("saw", "看見", "saw"),
    ("saw", "看到", "saw"),
    ("seen", "看過", "seen"),
    ("said", "說了", "said"),
    ("came", "來了", "came"),
    ("knew", "知道", "knew"),
    ("thought", "以為", "thought"),
    ("thought", "想法", "thought"),
    ("feel", "感覺", "feel"),
    ("feel", "覺得", "feel"),
    ("felt", "覺得", "felt"),
    ("needed", "需要", "needed"),
    ("wanted", "想要", "wanted"),
    ("working", "工作中", "working"),
    ("working", "工作", "working"),
    ("worked", "工作了", "worked"),
    ("playing", "正在玩", "playing"),
    ("slept", "睡了", "slept"),
    ("sleeping", "睡覺中", "sleeping"),
]

# Skip obscure/noisy CC-CEDICT gloss prefixes
SKIP_PREFIXES = (
    "surname ",
    "variant of ",
    "old variant of ",
    "archaic variant of ",
    "japanese variant of ",
    "erhua variant of ",
    "see ",
    "also written ",
    "also pr. ",
    "abbr. for ",
    "abbr. to ",
    "used in ",
    "cl:",
    "classifier for ",
    "radical ",
    "kangxi radical ",
    "one of the ",
)

PENALTY_MARKERS = (
    "(archaic)",
    "(literary)",
    "(old)",
    "(dialect)",
    "(slang)",
    "(vulgar)",
    "(derog.)",
    "(jocular)",
    "(euphem.)",
    "(historical)",
    "(botany)",
    "(zoology)",
    "(chemistry)",
    "(medicine)",
    "(idiom)",
    "(proverb)",
    "(fig.)",
)

CJK_RE = re.compile(r"^[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]+$")
PAREN_RE = re.compile(r"\([^)]*\)")
BRACKET_RE = re.compile(r"\[[^\]]*\]")
WS_RE = re.compile(r"\s+")


def load_essay_frequencies():
    path = os.path.join(RAW_DIR, "essay.txt")
    freqs = {}
    phrases = []
    with open(path, "r", encoding="utf-8") as f:
        for line in f:
            parts = line.rstrip("\r\n").split("\t")
            if len(parts) < 2:
                continue
            word = parts[0]
            try:
                freq = int(parts[1])
            except ValueError:
                continue
            if word in freqs:
                if freq > freqs[word]:
                    freqs[word] = freq
            else:
                freqs[word] = freq
            if 2 <= len(word) <= 4 and freq >= 250 and CJK_RE.match(word):
                phrases.append((word, freq))
    return freqs, phrases


def parse_fcitx_cangjie(filename, freqs):
    path = os.path.join(RAW_DIR, filename)
    rows = []
    seen_char = set()
    seen_pair = set()
    in_data = False
    order = 0

    with open(path, "r", encoding="utf-8") as f:
        for raw_line in f:
            line = raw_line.strip()
            if not line:
                continue
            if line == "[数据]":
                in_data = True
                continue
            if not in_data:
                continue
            if line.startswith("&"):
                continue
            parts = line.split(None, 1)
            if len(parts) != 2:
                continue
            code, ch = parts[0].lower(), parts[1].strip()
            if not code or not ch or len(ch) != 1:
                continue
            if not code.isalpha():
                continue
            pair = (code, ch)
            if pair in seen_pair:
                continue
            seen_pair.add(pair)

            is_primary = 0 if ch in seen_char else 1
            seen_char.add(ch)

            # Frequency scoring:
            # Prefer real Traditional Chinese usage frequency from essay.txt,
            # boost common BMP CJK chars over Extension B-G rare glyphs,
            # preserve original table ordering as a tiny tie-breaker.
            base_freq = freqs.get(ch, 0)
            cp = ord(ch)
            is_bmp_cjk = 0x4E00 <= cp <= 0x9FFF
            score = base_freq
            if is_bmp_cjk:
                score += 500
            if is_primary:
                score += 50
            # Keep deterministic tie-break
            order += 1
            rows.append((code, ch, score, is_primary, order))

    return rows


def inflect_english_verb(verb):
    """Generate regular -s, -ed, -ing inflections for a single lowercase English verb."""
    if not re.match(r"^[a-z]{3,15}$", verb):
        return []
    vowels = "aeiou"
    forms = []

    # 3rd-person singular (-s / -es / -ies)
    if verb.endswith("y") and verb[-2] not in vowels:
        forms.append(verb[:-1] + "ies")
    elif verb.endswith(("s", "x", "z", "ch", "sh")):
        forms.append(verb + "es")
    else:
        forms.append(verb + "s")

    # Past (-ed / -d / -ied)
    if verb.endswith("e"):
        forms.append(verb + "d")
    elif verb.endswith("y") and verb[-2] not in vowels:
        forms.append(verb[:-1] + "ied")
    else:
        forms.append(verb + "ed")

    # Present participle (-ing)
    if verb.endswith("e") and not verb.endswith(("ee", "ye", "oe")):
        forms.append(verb[:-1] + "ing")
    else:
        forms.append(verb + "ing")

    return forms


def clean_gloss_to_terms(raw_gloss):
    """Extract clean searchable English terms as (term, display_gloss, bonus_offset) tuples."""
    low_raw = raw_gloss.strip().lower()
    if not low_raw:
        return [], 0.0

    for p in SKIP_PREFIXES:
        if low_raw.startswith(p):
            return [], 0.0

    penalty = 0.0
    for m in PENALTY_MARKERS:
        if m in low_raw:
            penalty -= 2.5

    # Remove parentheticals & bracketed pinyin references
    cleaned = PAREN_RE.sub(" ", raw_gloss)
    cleaned = BRACKET_RE.sub(" ", cleaned)

    terms = []
    for piece in re.split(r"[;,]", cleaned):
        t = WS_RE.sub(" ", piece).strip(" .!?:;'\"/-")
        if not t:
            continue
        t_low = t.lower()
        # Only keep ASCII English terms (letters, spaces, hyphens, apostrophes)
        if not re.match(r"^[a-z][a-z '\-]{0,38}$", t_low):
            continue
        words = t_low.split()
        if len(words) > 4:
            continue
        # Avoid meaningless stop-only terms
        if t_low in ("a", "an", "the", "to", "of", "in", "on", "at", "for", "by"):
            continue
        terms.append((t_low, t, 0.0))
        # Also index bare verb/noun forms ("to eat" -> "eat", "the sun" -> "sun")
        if t_low.startswith("to ") and len(words) >= 2:
            bare = t_low[3:].strip()
            if len(bare) >= 2:
                terms.append((bare, t, 0.0))
                if len(words) == 2:
                    for infl in inflect_english_verb(bare):
                        terms.append((infl, t, -1.5))
        elif t_low.startswith(("a ", "an ", "the ")) and len(words) >= 2:
            bare = t_low.split(" ", 1)[1].strip()
            if len(bare) >= 2:
                terms.append((bare, t, 0.0))

    return terms, penalty


def parse_cedict(freqs):
    path = os.path.join(RAW_DIR, "cedict_ts.u8.gz")
    # Map (term, trad) -> (best_score, best_gloss)
    best = {}

    cedict_re = re.compile(r"^(\S+)\s+(\S+)\s+\[([^\]]+)\]\s+/(.+)/$")

    with gzip.open(path, "rt", encoding="utf-8") as f:
        for line in f:
            if not line or line.startswith("#"):
                continue
            m = cedict_re.match(line.strip())
            if not m:
                continue
            trad = m.group(1)
            if not (1 <= len(trad) <= 6) or not CJK_RE.match(trad):
                continue

            word_freq = freqs.get(trad, 0)
            if word_freq == 0 and len(trad) == 1:
                word_freq = 1
            # For multi-char words not in essay.txt, estimate lightly from char freqs
            if word_freq == 0 and len(trad) > 1:
                char_min = min(freqs.get(c, 0) for c in trad)
                word_freq = max(0, char_min // 200)

            freq_score = math.log10(word_freq + 10.0) * 2.2
            len_bonus = 1.6 if len(trad) <= 2 else (0.7 if len(trad) == 3 else 0.0)

            glosses = m.group(4).split("/")
            for idx, raw_gloss in enumerate(glosses):
                terms, penalty = clean_gloss_to_terms(raw_gloss)
                if not terms:
                    continue
                # First glosses in CC-CEDICT are usually the primary meaning
                pos_bonus = max(0.0, 1.5 - idx * 0.35)
                for term, display_gloss, bonus_offset in terms:
                    word_count = len(term.split())
                    concise_bonus = 2.0 if word_count == 1 else (1.0 if word_count == 2 else 0.2)
                    score = freq_score + len_bonus + pos_bonus + concise_bonus + penalty + bonus_offset
                    key = (term, trad)
                    prev = best.get(key)
                    if prev is None or score > prev[0]:
                        best[key] = (score, display_gloss)

    # Inject curated everyday Traditional Chinese mappings with high priority
    for rank_idx, (term, trad, gloss) in enumerate(CURATED_EN_ZH):
        key = (term.lower(), trad)
        # Preserve curated ordering when multiple words map to the same English term
        score = 50.0 - (rank_idx * 0.001)
        prev = best.get(key)
        if prev is None or score > prev[0]:
            best[key] = (score, gloss)

    rows = [(term, trad, gloss, round(score, 3)) for (term, trad), (score, gloss) in best.items()]
    return rows


def build():
    t0 = time.time()
    ensure_raw_files()
    print("Loading RIME essay frequencies...")
    freqs, phrases = load_essay_frequencies()
    print(f"  Loaded {len(freqs):,} word frequencies and {len(phrases):,} prediction phrases.")

    print("Parsing Cangjie 3 & Cangjie 5 tables...")
    cj3_rows = parse_fcitx_cangjie("cj3_fcitx.txt", freqs)
    cj5_rows = parse_fcitx_cangjie("cj5_fcitx.txt", freqs)
    print(f"  Cangjie 3: {len(cj3_rows):,} mappings | Cangjie 5: {len(cj5_rows):,} mappings.")

    print("Parsing CC-CEDICT English -> Traditional Chinese index...")
    en_zh_rows = parse_cedict(freqs)
    print(f"  Indexed {len(en_zh_rows):,} English -> Traditional Chinese pairs.")

    if os.path.exists(DB_PATH):
        os.remove(DB_PATH)

    conn = sqlite3.connect(DB_PATH)
    cur = conn.cursor()
    cur.execute("PRAGMA journal_mode = OFF;")
    cur.execute("PRAGMA synchronous = OFF;")

    cur.executescript(
        """
        CREATE TABLE cangjie3 (
            code TEXT NOT NULL,
            ch TEXT NOT NULL,
            score INTEGER NOT NULL,
            is_primary INTEGER NOT NULL,
            ord INTEGER NOT NULL
        );

        CREATE TABLE cangjie5 (
            code TEXT NOT NULL,
            ch TEXT NOT NULL,
            score INTEGER NOT NULL,
            is_primary INTEGER NOT NULL,
            ord INTEGER NOT NULL
        );

        CREATE TABLE phrases (
            prefix TEXT NOT NULL,
            word TEXT NOT NULL,
            freq INTEGER NOT NULL
        );

        CREATE TABLE en_zh (
            term TEXT NOT NULL,
            trad TEXT NOT NULL,
            gloss TEXT NOT NULL,
            score REAL NOT NULL
        );
        """
    )

    cur.executemany(
        "INSERT INTO cangjie3 (code, ch, score, is_primary, ord) VALUES (?, ?, ?, ?, ?)",
        cj3_rows,
    )
    cur.executemany(
        "INSERT INTO cangjie5 (code, ch, score, is_primary, ord) VALUES (?, ?, ?, ?, ?)",
        cj5_rows,
    )

    phrase_rows = []
    for word, freq in phrases:
        phrase_rows.append((word[0], word, freq))
        if len(word) >= 3:
            phrase_rows.append((word[:2], word, freq))
    cur.executemany(
        "INSERT INTO phrases (prefix, word, freq) VALUES (?, ?, ?)",
        phrase_rows,
    )

    cur.executemany(
        "INSERT INTO en_zh (term, trad, gloss, score) VALUES (?, ?, ?, ?)",
        en_zh_rows,
    )

    print("Creating indexes...")
    cur.executescript(
        """
        CREATE INDEX idx_cj3_code ON cangjie3(code, score DESC, ord ASC);
        CREATE INDEX idx_cj3_ch ON cangjie3(ch, is_primary DESC, ord ASC);

        CREATE INDEX idx_cj5_code ON cangjie5(code, score DESC, ord ASC);
        CREATE INDEX idx_cj5_ch ON cangjie5(ch, is_primary DESC, ord ASC);

        CREATE INDEX idx_phrases_prefix ON phrases(prefix, freq DESC);

        CREATE INDEX idx_en_zh_term ON en_zh(term, score DESC);
        """
    )

    conn.commit()
    cur.execute("VACUUM;")
    conn.close()

    size_mb = os.path.getsize(DB_PATH) / (1024 * 1024)
    print(f"Done in {time.time() - t0:.2f}s! Database written to {DB_PATH} ({size_mb:.2f} MB)")


if __name__ == "__main__":
    build()
