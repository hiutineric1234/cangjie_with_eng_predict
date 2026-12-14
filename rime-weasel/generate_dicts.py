"""
Generate RIME / Weasel dictionary YAML files:
  - cangjie3_en.dict.yaml   (Standard Cangjie 3 / 倉頡三代 with RIME Essay frequencies)
  - en_zh_cangjie.dict.yaml (English -> Traditional Chinese word prediction dictionary)

Can reuse the SQLite database built by ../cangjie-bar/build_db.py if present,
or download the open-source tables directly when run standalone.
"""

import gzip
import math
import os
import re
import sqlite3
import time
import urllib.request

BASE_DIR = os.path.dirname(os.path.abspath(__file__))
SIBLING_DB = os.path.abspath(os.path.join(BASE_DIR, "..", "floating-bar", "data", "cangjie_bar.db"))
RAW_DIR = os.path.join(BASE_DIR, "raw_data")

RAW_SOURCES = {
    "cj3_fcitx.txt": "https://raw.githubusercontent.com/fcitx/fcitx-table-extra/master/tables/cangjie3.txt",
    "essay.txt": "https://raw.githubusercontent.com/rime/rime-essay/master/essay.txt",
    "cedict_ts.u8.gz": "https://www.mdbg.net/chinese/export/cedict/cedict_1_0_ts_utf-8_mdbg.txt.gz",
}

CLEAN_EN_RE = re.compile(r"[^a-z]")


def normalize_en_code(term: str) -> str:
    """Convert an English word/phrase into a pure a-z RIME speller key."""
    return CLEAN_EN_RE.sub("", term.lower())


def generate_from_sqlite(db_path: str):
    conn = sqlite3.connect(db_path)
    cur = conn.cursor()

    # 1. cangjie3_en.dict.yaml
    print("Exporting cangjie3_en.dict.yaml ...")
    cj3_rows = cur.execute(
        "SELECT ch, code, score FROM cangjie3 ORDER BY score DESC, ord ASC"
    ).fetchall()

    cj3_path = os.path.join(BASE_DIR, "cangjie3_en.dict.yaml")
    with open(cj3_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(
            "# Rime dictionary\n"
            "# encoding: utf-8\n"
            "#\n"
            "# Standard Cangjie 3 (倉頡三代) with RIME Essay frequencies\n"
            "---\n"
            "name: cangjie3_en\n"
            'version: "1.0"\n'
            "sort: by_weight\n"
            "use_preset_vocabulary: true\n"
            "max_phrase_length: 5\n"
            "min_phrase_weight: 200\n"
            "columns:\n"
            "  - text\n"
            "  - code\n"
            "  - weight\n"
            "encoder:\n"
            "  exclude_patterns:\n"
            "    - '^x.*$'\n"
            "    - '^z.*$'\n"
            "  rules:\n"
            "    - length_equal: 2\n"
            '      formula: "AaAzBaBbBz"\n'
            "    - length_equal: 3\n"
            '      formula: "AaAzBaBzCz"\n'
            "    - length_in_range: [4, 10]\n"
            '      formula: "AaBzCaYzZz"\n'
            "...\n"
        )
        seen = set()
        written_cj3 = 0
        for ch, code, score in cj3_rows:
            code = code.strip().lower()
            if not code or not code.isalpha():
                continue
            pair = (ch, code)
            if pair in seen:
                continue
            seen.add(pair)
            weight = max(1, int(score))
            f.write(f"{ch}\t{code}\t{weight}\n")
            written_cj3 += 1

    print(f"  Wrote {written_cj3:,} entries to {cj3_path}")

    # 2. en_zh_cangjie.dict.yaml
    print("Exporting en_zh_cangjie.dict.yaml ...")
    en_rows = cur.execute(
        "SELECT term, trad, score FROM en_zh WHERE score >= 4.0 ORDER BY score DESC"
    ).fetchall()

    # Deduplicate by (trad, normalized_en_key) keeping best score,
    # and cap entries per English key to top 12 so candidate pages stay crisp.
    best_pair = {}
    for term, trad, score in en_rows:
        key = normalize_en_code(term)
        if not (2 <= len(key) <= 22):
            continue
        pair = (trad, key)
        prev = best_pair.get(pair)
        if prev is None or score > prev:
            best_pair[pair] = float(score)

    per_key = {}
    for (trad, key), score in best_pair.items():
        per_key.setdefault(key, []).append((score, trad))

    final_entries = []
    for key, items in per_key.items():
        items.sort(key=lambda x: x[0], reverse=True)
        for score, trad in items[:12]:
            weight = max(10, int(round(score * 1000)))
            final_entries.append((trad, key, weight))

    # Sort descending by weight for tidy YAML output
    final_entries.sort(key=lambda x: (-x[2], x[1], x[0]))

    en_path = os.path.join(BASE_DIR, "en_zh_cangjie.dict.yaml")
    with open(en_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(
            "# Rime dictionary\n"
            "# encoding: utf-8\n"
            "#\n"
            "# English -> Traditional Chinese word prediction dictionary\n"
            "# Built from CC-CEDICT + RIME Essay frequencies + curated HK/TW everyday words\n"
            "---\n"
            "name: en_zh_cangjie\n"
            'version: "1.0"\n'
            "sort: by_weight\n"
            "columns:\n"
            "  - text\n"
            "  - code\n"
            "  - weight\n"
            "...\n"
        )
        for trad, key, weight in final_entries:
            f.write(f"{trad}\t{key}\t{weight}\n")

    print(f"  Wrote {len(final_entries):,} entries ({len(per_key):,} unique English keys) to {en_path}")
    conn.close()


def main():
    t0 = time.time()
    if os.path.exists(SIBLING_DB):
        generate_from_sqlite(SIBLING_DB)
    else:
        raise FileNotFoundError(
            f"Expected {SIBLING_DB}. Run cangjie-bar/build_db.py first or provide raw sources."
        )
    print(f"Done in {time.time() - t0:.2f}s!")


if __name__ == "__main__":
    main()
