"""Compile the local keyboard's public dictionaries. Never access a user's keyboard history."""
import argparse
from collections import defaultdict
import hashlib
import json
from pathlib import Path
import re
import sqlite3
import struct

ROOT = Path(__file__).resolve().parents[1]
def build(android, windows):
    out = ROOT/'data'
    out.mkdir(exist_ok=True)
    db = sqlite3.connect(android.resolve().as_uri()+'?mode=ro',uri=True)
    assert db.execute("select value from db_meta where key='version'").fetchone()==('5',)
    rows = {}
    counts = {}
    def put(key, value):
        if value:
            assert '\0' not in key+value and key not in rows, key
            rows[key]=value
    def word_ok(s):
        return all(0x3400 <= ord(c) <= 0x9fff or 0x20000 <= ord(c) <= 0x323af for c in s)
    for table, prefix in [('cangjie3','3'), ('cangjie5','5'), ('quick','q')]:
        words = defaultdict(dict)
        codes = {}
        previews = defaultdict(dict)
        primary = 'is_primary' if prefix!='q' else '0+0'
        for code,ch,p in db.execute(f"select code,ch,{primary} from {table} order by length(code), score desc, ord"):
            if not word_ok(ch) or not re.fullmatch('[a-z]{1,5}',code):continue
            words[code][ch] = None
            if ch not in codes or p:codes[ch] = code
            if prefix!='q' and 0x4e00 <= ord(ch) <= 0x9fff:
                for k in range(1,len(code)):
                    group = previews[code[:k]]
                    if len(group)<24:group.setdefault(ch,code[k:])
        for code,chars in words.items():
            put(prefix+code,''.join(chars))
        for code,group in previews.items():
            put('P'+prefix+code,' '.join(ch+tail for ch,tail in group.items() if ch not in words.get(code,{})))
        if prefix!='q':
            for c,k in codes.items():put('R'+prefix+c,k)
        counts[table] = sum(map(len,words.values()))
    for t,s in db.execute('select trad,simp from trad_simp where length(trad)=1 and length(simp)=1'):
        put("S"+t,s)
    for key,words in db.execute('select prefix,choices from predictions order by prefix'):
        if key.startswith('en:'):put('N'+key[3:],words)
        else:put('H'+key,words)
    counts['phrases'] = sum(k[0] in 'NH' for k in rows)
    translations = defaultdict(dict)
    for line in (windows/'en_zh_cangjie.dict.yaml').read_text('utf8').splitlines():
        fields=line.split('\t')
        if len(fields)!=3:continue
        word,key,score=fields
        if not re.fullmatch('[a-z]{1,50}',key) or not word_ok(word):continue
        group=translations[key]
        group[word] = max(int(score),group.get(word,-1))
    for key,words in translations.items():
        ranked=sorted(words,key=words.get,reverse=True)
        put('T'+key,' '.join(ranked[:128]))
    counts['translationKeys']=len(translations)
    # Store the most useful short completions for each prefix, ranked by weight.
    stem=defaultdict(list)
    for key,words in translations.items():
        score=max(words.values())
        for n in range(2,min(13,len(key))):
            stem[key[:n]].append((score,key))
    for p,group in stem.items():
        ranked=sorted(group,key=lambda it:(-it[0],len(it[1]),it[1]))
        put('U'+p,' '.join(k for _,k in ranked[:8]))
    entries={}
    for k,w,f in db.execute("select key,word,freq from english order by freq desc,key,word"):
        if re.fullmatch("[a-z]{1,40}",k) and re.fullmatch("[A-Za-z']+",w):
            entries.setdefault(k,(w,int(f)))
    starts=defaultdict(list)
    edits=defaultdict(list)
    edges=defaultdict(list)
    for key,(word,freq) in entries.items():
        put('E'+key,word+' '+str(freq))
        if 4<=len(key)<=26:
            edges[key[:2]+key[-2:]].append(key)
        for n in range(1,len(key)):
            b=starts[key[:n]]
            if len(b)<12:b.append(key)
        if 2<=len(key)<=25:
            # Deletion lookup makes correction a handful of binary searches.
            for shorter in set(key[:n]+key[n+1:] for n in range(len(key))):
                if len(edits[shorter])<32:edits[shorter].append(key)
    for k,b in starts.items():put('B'+k,' '.join(b))
    for k,b in edits.items():put('D'+k,' '.join(b))
    for k,b in edges.items():put('F'+k,' '.join(b[:64]))
    counts['english']=len(entries)
    db.close()
    # Offsets into a sorted read-only byte array, embedded in the DLL. Windows
    # demand-pages the rows in use. No startup database or per-process copy.
    records=bytearray()
    offsets=[]
    for key in sorted(rows):
        offsets.append(len(records))
        records.extend((key+'\0'+rows[key]).encode('utf8'))
    offsets.append(len(records))
    header=b'CJFL'+struct.pack('<I',len(rows))+struct.pack('<%dI'%len(offsets),*offsets)
    data=header+records
    (out/'lexicon.bin').write_bytes(data)
    counts.update(rows=len(rows),bytes=len(data),sha256=hashlib.sha256(data).hexdigest())
    (out/'manifest.json').write_text(json.dumps(counts,indent=2)+'\n',encoding='utf-8')
    (out/'attribution.txt').write_text((windows/'lua/prediction_sources.txt').read_text('utf8'),encoding='utf8')
    print(counts)
if __name__=='__main__':
    p=argparse.ArgumentParser()
    p.add_argument('android',type=Path,help='Android version 5 ime_dict.db')
    p.add_argument('windows',type=Path,help='Windows keyboard source rime/ directory')
    args=p.parse_args()
    build(args.android,args.windows)
