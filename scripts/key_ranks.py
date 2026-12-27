"""Build an offline one-substitution index from the public Android tables.

The ranks preserve the relative order of all commonness scores and their
threefold nearby-key counterparts. No original frequencies are needed at runtime.
Records sort by 27-ary Cangjie code, then dictionary order for ties.
"""
import argparse
import hashlib
from pathlib import Path
import re
import sqlite3
import struct

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / 'data/key-ranks.bin'
RECORD = struct.Struct('<IIHH')


def encode(table, code):
    key = int(table)
    for ch in code:
        key = key * 27 + ord(ch) - 96
    return key


def build(db_path, output):
    if hashlib.sha256(db_path.read_bytes()).hexdigest() != 'b7924fe8d4449c986dd91c5c56866a3a1b2706549755bb09476387c749f3f922':
        raise ValueError('Expected the stock v5 ime_dict.db from the Android release')
    with sqlite3.connect(db_path.resolve().as_uri() + '?mode=ro', uri=True) as db:
        rows = []
        for table in (3, 5):
            for code, ch, score in db.execute(
                    f'SELECT code,ch,score FROM cangjie{table} ORDER BY code,score DESC,ord'):
                if (re.fullmatch('[a-z]{3,5}', code)
                        and re.fullmatch('[\u3400-\u4dbf\u4e00-\u9fff\U00020000-\U000323af]', ch)):
                    rows.append((encode(table, code), ord(ch), score))
    order = sorted({n * weight for _, _, n in rows for weight in (1, 3)})
    rank = {val: i for i, val in enumerate(order)}
    with output.open('wb') as out:
        for code, ch, n in sorted(rows, key=lambda row: row[0]):
            out.write(RECORD.pack(code, ch, rank[n], rank[3 * n]))


def check(path, export=None):
    data = path.read_bytes()
    last = 0
    for key, ch, basic, nearby in RECORD.iter_unpack(data):
        assert last <= key and basic <= nearby and chr(ch).isprintable()
        last = key
        code = ''
        while key > 5:
            key, letter = divmod(key, 27)
            assert 1 <= letter <= 26
            code = chr(96 + letter) + code
        assert key in (3, 5) and 3 <= len(code) <= 5
        if export:
            print(key, code, chr(ch), basic, nearby, sep='\t', file=export)
    print(len(data) // RECORD.size, 'rows', hashlib.sha256(data).hexdigest())


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--android-db', type=Path, help='Rebuild from the stock, unmodified asset')
    p.add_argument('--output', type=Path, default=OUTPUT)
    p.add_argument('--export', type=Path, help='Write decoded keys and ordinal ranks as TSV')
    args = p.parse_args()
    if args.android_db:
        build(args.android_db, args.output)
    if args.export:
        with args.export.open('x', encoding='utf8', newline='\n') as f:
            check(args.output, f)
    else:
        check(args.output)
