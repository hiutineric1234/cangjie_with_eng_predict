"""Validate or round-trip the standalone, length-indexed CJFL data collection."""
import argparse
import hashlib
import json
from pathlib import Path
import struct

DEFAULT = Path(__file__).resolve().parents[1] / 'data' / 'lexicon.bin'


def read(path):
    data = path.read_bytes()
    if data[:4] != b'CJFL' or len(data) < 12:
        raise ValueError('Not a Cangjie Flow dictionary')
    n, = struct.unpack_from('<I', data, 4)
    base = 12 + 4*n
    if base > len(data):
        raise ValueError('Invalid offset table')
    offsets = struct.unpack_from(f'<{n+1}I', data, 8)
    if offsets[0] or offsets[-1] + base != len(data):
        raise ValueError('Malformed dictionary length')
    last = b''
    for a, b in zip(offsets, offsets[1:]):
        if a >= b or base + b > len(data):
            raise ValueError('Invalid boundary')
        row = data[base+a:base+b]
        if row.count(b'\x00') != 1 or any(c in row for c in (b'\n', b'\r', b'\t')):
            raise ValueError('Invalid key or value')
        key, value = row.split(b'\x00', 1)
        if key <= last or not value:
            raise ValueError('Unsorted or empty entry')
        last = key
        yield key.decode('utf-8'), value.decode('utf-8')


def pack(text, output):
    offsets = []
    payload = bytearray()
    last = b''
    with text.open(encoding='utf-8') as lines:
        for line in lines:
            key, value = line.rstrip('\n').split('\t')
            k = key.encode('utf-8')
            if k <= last or not value or '\0' in line:
                raise ValueError(f'Invalid row or ordering at {key!r}')
            last = k
            offsets.append(len(payload))
            payload.extend(k+b'\0'+value.encode('utf-8'))
    offsets.append(len(payload))
    header = b'CJFL'+struct.pack('<I', len(offsets)-1)+struct.pack(f'<{len(offsets)}I', *offsets)
    with output.open('xb') as f:
        f.write(header)
        f.write(payload)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', choices=['check', 'export', 'pack'])
    parser.add_argument('--binary', type=Path, default=DEFAULT)
    parser.add_argument('--tsv', type=Path)
    args = parser.parse_args()
    if args.command != 'check' and not args.tsv:
        parser.error('--tsv is required here')
    if args.command == 'export':
        with args.tsv.open('x', encoding='utf-8', newline='\n') as out:
            for key, value in read(args.binary):
                out.write(key+'\t'+value+'\n')
    elif args.command == 'pack':
        pack(args.tsv, args.binary)
    else:
        n = sum(1 for _ in read(args.binary))
        digest = hashlib.sha256(args.binary.read_bytes()).hexdigest()
        manifest = {DEFAULT:'manifest.json', DEFAULT.with_name('suggestions.bin'):'suggestions.json'}
        if args.binary.resolve() in manifest:
            info = json.loads(DEFAULT.with_name(manifest[args.binary.resolve()]).read_text())
            if info['rows'] != n or info['sha256'] != digest:
                raise ValueError(f'Unexpected rows or digest for {args.binary.name}')
        print(f'Validated {n:,} entries ({digest})')
