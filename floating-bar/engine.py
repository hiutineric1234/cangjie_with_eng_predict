"""
Fast local lookup engine for Cangjie Bar:
  - Normal Cangjie 3 / Cangjie 5 character input (with * wildcard + live prefix preview)
  - Traditional Chinese next-word phrase prediction
  - English -> Traditional Chinese word prediction (exact + live prefix) with Cangjie codes
  - Chinese -> Cangjie reverse lookup (radicals + QWERTY keys)
  - Optional online phrase translation fallback (non-blocking / on-demand)
"""

import json
import os
import re
import sqlite3
import urllib.parse
import urllib.request
from dataclasses import dataclass
from typing import List, Optional, Tuple

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
DB_PATH = os.path.join(BASE_DIR, "data", "cangjie_bar.db")

CANGJIE_KEY_MAP = {
    "a": "日",
    "b": "月",
    "c": "金",
    "d": "木",
    "e": "水",
    "f": "火",
    "g": "土",
    "h": "竹",
    "i": "戈",
    "j": "十",
    "k": "大",
    "l": "中",
    "m": "一",
    "n": "弓",
    "o": "人",
    "p": "心",
    "q": "手",
    "r": "口",
    "s": "尸",
    "t": "廿",
    "u": "山",
    "v": "女",
    "w": "田",
    "x": "難",
    "y": "卜",
    "z": "重",
}

CJK_CHAR_RE = re.compile(r"[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff]")


def code_to_radicals(code: str) -> str:
    return "".join(CANGJIE_KEY_MAP.get(ch.lower(), ch) for ch in code)


def contains_cjk(text: str) -> bool:
    return bool(CJK_CHAR_RE.search(text))


@dataclass
class Candidate:
    text: str            # Chinese character or word to commit
    code: str            # Cangjie key code(s), e.g. "TCMC WD"
    radicals: str        # Cangjie radical(s), e.g. "廿金一金 田木"
    hint: str = ""       # Optional English gloss or extra info
    is_exact: bool = True


class CangjieEngine:
    def __init__(self, db_path: str = DB_PATH, version: int = 3):
        if not os.path.exists(db_path):
            raise FileNotFoundError(
                f"Dictionary database not found at {db_path}. Run build_db.py first."
            )
        self.db_path = db_path
        self.version = 3 if version == 3 else 5
        self.conn = sqlite3.connect(db_path, check_same_thread=False)
        self.conn.row_factory = sqlite3.Row
        self._char_code_cache = {3: {}, 5: {}}

    def close(self):
        try:
            self.conn.close()
        except Exception:
            pass

    def set_version(self, version: int):
        self.version = 3 if version == 3 else 5

    def _table(self, version: Optional[int] = None) -> str:
        v = self.version if version is None else version
        return "cangjie3" if v == 3 else "cangjie5"

    def get_char_code(self, ch: str, version: Optional[int] = None) -> str:
        """Return primary Cangjie code for a single Chinese character."""
        v = self.version if version is None else version
        cache = self._char_code_cache[v]
        if ch in cache:
            return cache[ch]

        cur = self.conn.cursor()
        row = cur.execute(
            f"SELECT code FROM {self._table(v)} WHERE ch = ? ORDER BY is_primary DESC, ord ASC LIMIT 1",
            (ch,),
        ).fetchone()
        if row is None and v == 3:
            # Fallback to Cangjie 5 for characters outside Cangjie 3 table
            row = cur.execute(
                "SELECT code FROM cangjie5 WHERE ch = ? ORDER BY is_primary DESC, ord ASC LIMIT 1",
                (ch,),
            ).fetchone()
        code = row["code"] if row else ""
        cache[ch] = code
        return code

    def word_to_cangjie(self, word: str, version: Optional[int] = None) -> Tuple[str, str]:
        """Convert a Chinese word into (UPPER_KEYS, RADICALS) separated by spaces."""
        codes = []
        rads = []
        for ch in word:
            if CJK_CHAR_RE.match(ch):
                c = self.get_char_code(ch, version=version)
                if c:
                    codes.append(c.upper())
                    rads.append(code_to_radicals(c))
                else:
                    codes.append("?")
                    rads.append("?")
        return " ".join(codes), " ".join(rads)

    def lookup_cangjie(self, raw_code: str, limit: int = 45) -> List[Candidate]:
        """
        Normal Cangjie lookup:
          - Exact code matches come first, ranked by Traditional Chinese frequency.
          - Supports '*' wildcard (e.g., 'o*r' matches Cangjie codes starting with 'o' and ending with 'r').
          - If no exact match exists yet while typing, returns top prefix matches as live preview.
        """
        q = raw_code.strip().lower()
        if not q:
            return []

        table = self._table()
        cur = self.conn.cursor()
        results: List[Candidate] = []
        seen = set()

        if "*" in q:
            pattern = re.sub(r"[^a-z*]", "", q).replace("*", "%")
            if not pattern or pattern == "%":
                return []
            rows = cur.execute(
                f"""
                SELECT code, ch, score FROM {table}
                WHERE code LIKE ?
                ORDER BY length(code) ASC, score DESC, ord ASC
                LIMIT ?
                """,
                (pattern, limit * 2),
            ).fetchall()
            for r in rows:
                ch = r["ch"]
                if ch in seen:
                    continue
                seen.add(ch)
                c = r["code"]
                results.append(
                    Candidate(
                        text=ch,
                        code=c.upper(),
                        radicals=code_to_radicals(c),
                        is_exact=True,
                    )
                )
                if len(results) >= limit:
                    break
            return results

        q_clean = re.sub(r"[^a-z]", "", q)
        if not q_clean:
            return []

        # 1. Exact matches
        exact_rows = cur.execute(
            f"""
            SELECT code, ch FROM {table}
            WHERE code = ?
            ORDER BY score DESC, ord ASC
            LIMIT ?
            """,
            (q_clean, limit),
        ).fetchall()

        for r in exact_rows:
            ch = r["ch"]
            if ch in seen:
                continue
            seen.add(ch)
            c = r["code"]
            results.append(
                Candidate(
                    text=ch,
                    code=c.upper(),
                    radicals=code_to_radicals(c),
                    is_exact=True,
                )
            )

        # 2. If user is mid-typing (no exact match yet or very few), offer live prefix completions
        if len(results) < 9 and len(q_clean) < 5:
            upper_bound = q_clean[:-1] + chr(ord(q_clean[-1]) + 1)
            need = max(18, limit - len(results))
            prefix_rows = cur.execute(
                f"""
                SELECT code, ch FROM {table}
                WHERE code > ? AND code < ?
                ORDER BY score DESC, length(code) ASC, ord ASC
                LIMIT ?
                """,
                (q_clean, upper_bound, need * 2),
            ).fetchall()
            for r in prefix_rows:
                ch = r["ch"]
                if ch in seen:
                    continue
                seen.add(ch)
                c = r["code"]
                results.append(
                    Candidate(
                        text=ch,
                        code=c.upper(),
                        radicals=code_to_radicals(c),
                        hint=f"+{code_to_radicals(c[len(q_clean):])}",
                        is_exact=False,
                    )
                )
                if len(results) >= limit:
                    break

        return results

    def predict_next_words(self, context: str, limit: int = 18) -> List[Candidate]:
        """Predict follow-up Traditional Chinese characters/words after a committed character."""
        ctx = context.strip()
        if not ctx:
            return []

        cur = self.conn.cursor()
        prefixes = []
        if len(ctx) >= 2:
            prefixes.append(ctx[-2:])
        prefixes.append(ctx[-1])

        seen = set()
        results: List[Candidate] = []

        for pref in prefixes:
            rows = cur.execute(
                """
                SELECT word, freq FROM phrases
                WHERE prefix = ?
                ORDER BY freq DESC
                LIMIT ?
                """,
                (pref, limit * 2),
            ).fetchall()
            for r in rows:
                word = r["word"]
                rest = word[len(pref):]
                if not rest or rest in seen:
                    continue
                seen.add(rest)
                code, rads = self.word_to_cangjie(rest)
                results.append(
                    Candidate(
                        text=rest,
                        code=code,
                        radicals=rads,
                        hint=word,
                        is_exact=True,
                    )
                )
                if len(results) >= limit:
                    return results

        return results

    def lookup_english(self, raw_query: str, limit: int = 27) -> List[Candidate]:
        """
        Predict Traditional Chinese words from an English word/prefix,
        attaching each word's normal Cangjie code + radicals.
        """
        q = re.sub(r"\s+", " ", raw_query.strip().lower())
        if not q:
            return []

        cur = self.conn.cursor()
        scored = {}

        # 1. Exact English matches (highest priority)
        exact_rows = cur.execute(
            """
            SELECT term, trad, gloss, score FROM en_zh
            WHERE term = ?
            ORDER BY score DESC
            LIMIT 40
            """,
            (q,),
        ).fetchall()
        for r in exact_rows:
            trad = r["trad"]
            boosted = float(r["score"]) + 20.0
            if trad not in scored or boosted > scored[trad][0]:
                scored[trad] = (boosted, r["gloss"], True)

        # 2. Fast prefix range scan (term LIKE 'q%')
        if len(q) >= 1:
            upper_bound = q[:-1] + chr(ord(q[-1]) + 1)
            prefix_rows = cur.execute(
                """
                SELECT term, trad, gloss, score FROM en_zh
                WHERE term > ? AND term < ?
                ORDER BY score DESC
                LIMIT 120
                """,
                (q, upper_bound),
            ).fetchall()
            for r in prefix_rows:
                trad = r["trad"]
                term = r["term"]
                # Slightly favor shorter completions closer to what the user typed
                length_penalty = (len(term) - len(q)) * 0.35
                # Favor word-boundary match ("apple pie" vs "application")
                boundary_bonus = 2.0 if term.startswith(q + " ") else 0.0
                s = float(r["score"]) + boundary_bonus - length_penalty
                if trad not in scored or s > scored[trad][0]:
                    scored[trad] = (s, r["gloss"], False)

        # 3. If user typed multiple English words and no direct phrase matched,
        #    also offer the last word's predictions so typing stays fluid.
        if not scored and " " in q:
            last_word = q.rsplit(" ", 1)[-1]
            if len(last_word) >= 2:
                return self.lookup_english(last_word, limit=limit)

        ordered = sorted(scored.items(), key=lambda kv: kv[1][0], reverse=True)[:limit]
        results: List[Candidate] = []
        for trad, (_, gloss, is_exact) in ordered:
            code, rads = self.word_to_cangjie(trad)
            results.append(
                Candidate(
                    text=trad,
                    code=code,
                    radicals=rads,
                    hint=gloss,
                    is_exact=is_exact,
                )
            )
        return results

    def lookup_chinese_to_cangjie(self, text: str) -> List[Tuple[str, str, str]]:
        """Return list of (char, UPPER_CODE, RADICALS) for each Chinese char in text."""
        out = []
        for ch in text:
            if CJK_CHAR_RE.match(ch):
                c = self.get_char_code(ch)
                out.append((ch, c.upper() if c else "?", code_to_radicals(c) if c else "?"))
        return out

    def translate_english_online(self, text: str, timeout: float = 3.0) -> Optional[Candidate]:
        """Optional lightweight online translation (English -> Traditional Chinese) for full sentences."""
        q = text.strip()
        if not q:
            return None
        try:
            url = (
                "https://translate.googleapis.com/translate_a/single?"
                + urllib.parse.urlencode(
                    {
                        "client": "gtx",
                        "sl": "en",
                        "tl": "zh-TW",
                        "dt": "t",
                        "q": q,
                    }
                )
            )
            req = urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"})
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                data = json.loads(resp.read().decode("utf-8"))
            translated = "".join(part[0] for part in data[0] if part and part[0]).strip()
            if not translated:
                return None
            code, rads = self.word_to_cangjie(translated)
            return Candidate(
                text=translated,
                code=code,
                radicals=rads,
                hint="線上翻譯",
                is_exact=True,
            )
        except Exception:
            return None
