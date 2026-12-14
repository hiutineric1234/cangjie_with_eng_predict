"""
Simple CLI viewer for RIME Cangjie + English-to-Chinese typing stats (`cangjie_stats.tsv`).
Shows:
  - Cangjie vs. English-lookup ratio
  - Top words looked up via English + their Cangjie radicals & keys (your Cangjie study list)
  - Top most-typed Cangjie characters
"""

import argparse
import os
import shutil
from collections import defaultdict

RADICALS = {
    "a": "日", "b": "月", "c": "金", "d": "木", "e": "水",
    "f": "火", "g": "土", "h": "竹", "i": "戈", "j": "十",
    "k": "大", "l": "中", "m": "一", "n": "弓", "o": "人",
    "p": "心", "q": "手", "r": "口", "s": "尸", "t": "廿",
    "u": "山", "v": "女", "w": "田", "x": "難", "y": "卜",
    "z": "重",
}

DEFAULT_STATS_PATH = os.path.join(os.environ.get("APPDATA", ""), "Rime", "cangjie_stats.tsv")
CJ3_DICT_PATH = os.path.abspath(
    os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "rime", "cangjie3_en.dict.yaml")
)


def load_cj3_map(dict_path: str):
    mapping = {}
    if not os.path.exists(dict_path):
        return mapping
    with open(dict_path, "r", encoding="utf-8") as f:
        in_body = False
        for line in f:
            s = line.strip()
            if not in_body:
                if s == "...":
                    in_body = True
                continue
            if not s or s.startswith("#") or "\t" not in s:
                continue
            parts = s.split("\t")
            ch, code = parts[0], parts[1].lower()
            if ch not in mapping:
                mapping[ch] = code
    return mapping


def word_to_cangjie(word: str, cj_map: dict):
    rads = []
    keys = []
    for ch in word:
        code = cj_map.get(ch)
        if code:
            rads.append("".join(RADICALS.get(c, c) for c in code))
            keys.append(code.upper())
        else:
            rads.append("?")
            keys.append("?")
    return " ".join(rads), " ".join(keys)


def load_stats(path: str):
    rows = []
    if not os.path.exists(path):
        return rows
    with open(path, "r", encoding="utf-8") as f:
        for i, line in enumerate(f):
            s = line.rstrip("\r\n")
            if i == 0 and s.startswith("source\t"):
                continue
            parts = s.split("\t")
            if len(parts) != 4:
                continue
            src, key, word, cnt_str = parts
            try:
                cnt = int(cnt_str)
            except ValueError:
                continue
            if cnt > 0:
                rows.append((src, key, word, cnt))
    return rows


def main():
    parser = argparse.ArgumentParser(description="View Cangjie typing statistics and practice list.")
    parser.add_argument("--file", default=DEFAULT_STATS_PATH, help="Path to cangjie_stats.tsv")
    parser.add_argument("--top", type=int, default=20, help="Number of top items to show")
    parser.add_argument("--reset", action="store_true", help="Backup and clear current stats file")
    args = parser.parse_args()

    if args.reset:
        if os.path.exists(args.file):
            bak = args.file + ".bak"
            shutil.copy2(args.file, bak)
            with open(args.file, "w", encoding="utf-8", newline="\n") as f:
                f.write("source\tkey\tword\tcount\n")
            print(f"Stats backed up to {bak} and reset.")
        else:
            print(f"No stats file found at {args.file}.")
        return

    rows = load_stats(args.file)
    if not rows:
        print(f"No typing stats recorded yet at: {args.file}")
        print("Type some Chinese or English words in Weasel first, then re-run this script.")
        return

    totals = defaultdict(int)
    en_by_word = defaultdict(int)
    en_keys_by_word = defaultdict(set)
    cj_rows = []

    for src, key, word, cnt in rows:
        totals[src] += cnt
        if src == "en":
            en_by_word[word] += cnt
            if key != "-":
                en_keys_by_word[word].add(key)
        elif src == "cj":
            cj_rows.append((cnt, key, word))

    total_all = sum(totals.values())
    cj_total = totals["cj"]
    en_total = totals["en"]
    pred_total = totals["pred"]
    cj_pct = (cj_total / (cj_total + en_total) * 100.0) if (cj_total + en_total) > 0 else 0.0

    print("=== Cangjie Typing Summary ===")
    print(f"Stats file           : {args.file}")
    print(f"Total commits        : {total_all:,}")
    print(f"Normal Cangjie (cj)  : {cj_total:,} ({cj_pct:.1f}% vs English lookups)")
    print(f"English -> Chi (en)  : {en_total:,}")
    print(f"Related words (pred) : {pred_total:,}")
    print()

    cj_map = load_cj3_map(CJ3_DICT_PATH)

    if en_by_word:
        print(f"=== Top {args.top} English-Lookup Words to Practice in Cangjie ===")
        top_en = sorted(en_by_word.items(), key=lambda x: (-x[1], x[0]))[: args.top]
        for rank, (word, cnt) in enumerate(top_en, 1):
            rads, keys = word_to_cangjie(word, cj_map)
            en_keys = ", ".join(sorted(en_keys_by_word[word]))
            print(f"{rank:2d}. {word:<8s} x{cnt:<4d}  [{rads} | {keys}]   (via: {en_keys})")
        print()

    if cj_rows:
        print(f"=== Top {args.top} Most-Typed Cangjie Characters ===")
        cj_rows.sort(key=lambda x: (-x[0], x[2]))
        for rank, (cnt, key, word) in enumerate(cj_rows[: args.top], 1):
            rads, keys = word_to_cangjie(word, cj_map)
            print(f"{rank:2d}. {word:<6s} x{cnt:<4d}  [{rads} | {keys}]")


if __name__ == "__main__":
    main()
