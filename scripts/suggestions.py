"""Build the additive, offline next-word dictionary using pinned public inputs.

Normal builds use data/suggestions.bin. Only this explicit maintenance command
reads source corpora. Pass --download to fetch missing inputs into work/sources.
"""
import argparse
import bz2
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import struct
from urllib.request import urlopen
from zipfile import ZipFile

import lexicon

ROOT = Path(__file__).resolve().parents[1]
DATA = ROOT / 'data'
HK = 'https://raw.githubusercontent.com/rime/rime-cantonese/72d35897ddbec762b29a93065c53817686c79d62/'
SOURCES = {
    'phrase.occ': (
        'https://raw.githubusercontent.com/openvanilla/McBopomofo/be42b296b2c1b1b88af8d5cc16592ea4b02a35c7/Source/Data/phrase.occ',
        '00984578d38b756fa85a7129c545d88dbe5c7ab4f3ae6b1d86cc6722ae2c83cc'),
    'dict.big': (
        'https://raw.githubusercontent.com/fxsjy/jieba/67fa2e36e72f69d9134b8a1037b83fbb070b9775/extra_dict/dict.txt.big',
        'b16011275c42955ccd81fc1adecc93a59dbb7926af69d93fc95d4943d40f6aad'),
    'hk-essay.txt': (HK + 'essay-cantonese.txt',
                     '478ece3986edb1dd07c20709afb6b28eddabfde933973d8984672d3bc98fda44'),
    'hk-words.yaml': (HK + 'jyut6ping3.words.dict.yaml',
                      '4df27a9d9dd0f134224266d3272b7ecc40d9ac25efe60053b70127406e5a6556'),
    'hkcancor.zip': (
        'https://codeload.github.com/fcbond/hkcancor/zip/39aeadf920e0b5ca93d0ad7792c59e740e7bdd65',
        'e1c00d2130d5cc6bc14911c067e6a7bc3efde60af9e80a7121ac3072cb0870c5'),
    'english.bz2': ('https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences_CC0.tsv.bz2',
                    '5f618742ccf2485934b2f56573d6b4f61bc7a6ccc6e87e0c12ddb6a47f554cfa'),
}
HAN = re.compile('[\u3400-\u4dbf\u4e00-\u9fff]+')


def checked_sources(directory, download):
    inputs = {}
    for name, (url, hashcode) in SOURCES.items():
        path = directory / name
        if not path.exists() and download:
            with urlopen(url, timeout=60) as f:
                body = f.read()
            if hashlib.sha256(body).hexdigest() != hashcode:
                raise ValueError(f'Upstream {name} changed. Use the pinned snapshot.')
            directory.mkdir(exist_ok=True, parents=True)
            path.write_bytes(body)
        if hashlib.sha256(path.read_bytes()).hexdigest() != hashcode:
            raise ValueError(f'Unexpected hash for {name}')
        inputs[name] = path
    return inputs


def spoken(path):
    # Keep only repeated whole-word transitions within one tagged utterance.
    counts = Counter()
    with ZipFile(path) as archive:
        for name in sorted(archive.namelist()):
            if '/data/utf8/' not in name or name.endswith('/'):
                continue
            for sentence in re.findall('<sent_tag>(.*?)</sent_tag>', archive.read(name).decode('utf8'), re.S):
                history = []
                for token in sentence.split():
                    parts = token.split('/')
                    word = parts[0]
                    if (len(parts) < 3 or not HAN.fullmatch(word)
                            or parts[1] in ('nr', 'ns', 'nz') or len(word) > 5):
                        history.clear()
                        continue
                    key = ''
                    for last in reversed(history):
                        key = last + key
                        if len(key) > 8:
                            break
                        counts[key, word] += 1
                    history.append(word)
    for (prefix, word), n in counts.items():
        if n >= (3 if len(prefix) < 2 else 2):
            yield prefix, word, n


def english(path, vocabulary):
    counts = defaultdict(Counter)
    skip = set("tom mary john boston alice jackson dan tom's mary's berlin australia".split())
    with bz2.open(path, 'rt', encoding='utf8') as stream:
        for line in stream:
            sentence = line.split('\t')[2].lower().replace('’', "'")
            for chunk in re.split("[^a-z' ]+", sentence):
                past = []
                for word in chunk.split():
                    if word in skip or word not in vocabulary or len(word) == 1 and word not in ('i', 'a'):
                        past.clear()
                        continue
                    for n in range(1, min(len(past), 3) + 1):
                        counts[' '.join(past[-n:])][word] += 1
                    past.append(word)
    for prefix, choices in counts.items():
        yield prefix, [w for w, n in choices.most_common(40) if n >= 2]


def chinese(inputs, mapping):
    # Weight recurring speech and common dictionary words above rare compounds.
    phrases = {}
    def word(phrase, score):
        if 2 <= len(phrase) <= 12 and HAN.fullmatch(phrase):
            phrases[phrase] = max(score, phrases.get(phrase, 0))

    for row in inputs['hk-words.yaml'].read_text(encoding='utf8').splitlines():
        if '\t' in row:
            word(row.split('\t')[0], 1)
    for row in inputs['hk-essay.txt'].read_text(encoding='utf8').splitlines():
        phrase, n = row.split('\t')
        word(phrase, int(n) + 1)
    for row in inputs['phrase.occ'].read_text(encoding='utf8').splitlines():
        phrase, n = row.rsplit(' ', 1)
        word(phrase, 3 + 10 * int(n))

    # Jieba's big list includes both scripts. Keep Traditional forms supported
    # by our other sources. Collapse Simplified duplicates before ranking.
    traditional = {ch for s in phrases for ch in s}
    ambiguous = set(mapping.values())
    accepted = {s.translate(mapping) for s in phrases}
    other = {}
    for row in inputs['dict.big'].read_text(encoding='utf8').splitlines():
        phrase, count, tag = row.split()
        if (tag.startswith('nr') or tag in ('nz', 'ns', 'nt', 'm', 'x')
                or not 2 <= len(phrase) <= 10 or int(count) < 3 or not HAN.fullmatch(phrase)
                or any(ch not in traditional for ch in phrase)):
            continue
        key = phrase.translate(mapping)
        if key in accepted:
            if phrase in phrases:
                word(phrase, 2 * int(count))
            continue
        # Prefer the spelling with evidence of traditional forms when both
        # versions of the same word occur in the source.
        rank = (sum(ord(c) in mapping for c in phrase), -sum(c in ambiguous for c in phrase),
                int(count), phrase)
        if rank > other.get(key, ()):
            other[key] = rank
    for _, _, count, phrase in other.values():
        word(phrase, 2 * count)
    scores = defaultdict(dict)
    def add(prefix, tail, score):
        choices = scores[prefix]
        choices[tail] = max(choices.get(tail, 0), score)

    for phrase, score in phrases.items():
        for i in range(1, len(phrase)):
            if i == 1 and len(phrase) > 6 or len(phrase) - i > 8:
                continue
            add(phrase[:i], phrase[i:], score)
    for prefix, tail, n in spoken(inputs['hkcancor.zip']):
        add(prefix, tail, n * (150 if len(prefix) == 1 else 800))
    return scores


def build(inputs, out):
    mapping, base, english_base, vocabulary = {}, {}, {}, set()
    for key, value in lexicon.read(DATA / 'lexicon.bin'):
        if key[0] == 'S':
            mapping[ord(key[1:])] = value
        elif key[0] == 'H':
            base[key[1:]] = value.split()
        elif key[0] == 'E':
            vocabulary.add(value.split()[0].lower())
        elif key[0] == 'N':
            english_base[key[1:]] = set(value.split())
    rows = {}
    for name, category in [('hong-kong.txt', 'K'), ('phrases.txt', 'L')]:
        for row in (DATA / name).read_text(encoding='utf8').splitlines():
            if not row or row.startswith('#'):
                continue
            key, *choices = row.split('|')
            assert 1 <= len(key) <= 16 and choices and all(choices) and category + key not in rows, key
            assert len(choices) == len(set(choices))
            rows[category + key] = '|'.join(choices)

    # Preserve @ variants for collisions such as 系 and 係. Independent keys
    # in the new collection are always the original spelling of the commit.
    for prefix, choices in chinese(inputs, mapping).items():
        existing = set(base.get('@' + prefix, base.get(prefix.translate(mapping), [])))
        ranked = sorted(choices, key=lambda w: (-choices[w], len(w), w))
        limit = 48 if len(prefix) <= 2 else 32
        extra = [w for w in ranked if w not in existing][:limit]
        if extra:
            rows['X' + prefix] = '|'.join(extra)

    for prefix, choices in english(inputs['english.bz2'], vocabulary):
        more = [w for w in choices if w not in english_base.get(prefix, ())]
        if more:
            rows['N' + prefix] = ' '.join(more)

    # Count unique normalized trigger/continuation pairs. Do not count script
    # variants twice, or count a suffix fallback as an additional association.
    zh = defaultdict(set)
    def measure():
        return dict(chineseContexts=len(zh), chinesePairs=sum(map(len, zh.values())),
                    englishContexts=len(english_base), englishPairs=sum(map(len, english_base.values())))
    for key, words in base.items():
        normalized = key.removeprefix('@').translate(mapping)
        zh[normalized].update(w.translate(mapping) for w in words)
    before = measure()
    for key, value in rows.items():
        if key[0] == 'N':
            english_base.setdefault(key[1:], set()).update(value.split())
        elif not key[1:].isascii():
            zh[key[1:].translate(mapping)].update(w.translate(mapping) for w in value.split('|'))
    after = measure()

    body, offsets = bytearray(), []
    for key in sorted(rows):
        value = rows[key]
        assert not any(c in key + value for c in '\t\r\n\0')
        offsets.append(len(body))
        body.extend((key + '\0' + value).encode('utf8'))
    offsets.append(len(body))
    out.mkdir(exist_ok=True, parents=True)
    data = b'CJFL' + struct.pack(f'<{len(offsets) + 1}I', len(rows), *offsets) + body
    info = dict(rows=len(rows), bytes=len(data), sha256=hashlib.sha256(data).hexdigest(),
                before=before, after=after, hongKongRules=sum(k.startswith('K') for k in rows),
                dailyRules=sum(k.startswith('L') for k in rows))
    (out / 'suggestions.bin').write_bytes(data)
    (out / 'suggestions.json').write_text(json.dumps(info, indent=2) + '\n', encoding='utf8', newline='\n')
    print(json.dumps(info, indent=2))


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--sources', type=Path, default=ROOT / 'work/sources')
    p.add_argument('--out', type=Path, default=DATA)
    p.add_argument('--download', action='store_true')
    args = p.parse_args()
    build(checked_sources(args.sources, args.download), args.out)
