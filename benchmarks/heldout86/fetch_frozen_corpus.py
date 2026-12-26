"""Fetch only the frozen 86 licensed pairs and index; run explicitly if desired.
This script has been syntax-checked, not run as part of bundle preparation.
"""
import argparse, hashlib, json, pathlib, urllib.parse, urllib.request, shutil
root=pathlib.Path(__file__).resolve().parent
parser=argparse.ArgumentParser(); parser.add_argument('--corpus',type=pathlib.Path,required=True)
args=parser.parse_args(); corpus=args.corpus.resolve()
if corpus==root or corpus.is_relative_to(root): raise SystemExit('Choose a corpus directory outside the evidence bundle')
sha=lambda x:hashlib.sha256(x).hexdigest()
manifest_bytes=(root/'selection.json').read_bytes()
assert sha(manifest_bytes)=='3a35ed5024a9ece78a34aef2022c47e989ebd8622c7d74d2fe16c1704ce603cc'
m=json.loads(manifest_bytes); assert m['revision']=='39314a8516bc5f49cafd6972ad603d21ccbf6b17' and len(m['selected'])==86
base='https://huggingface.co/datasets/happendev/office-render-corpus/resolve/'+m['revision']+'/'
# Exact known byte count for index. Its local name follows the executed harness.
jobs=[('index/documents.csv','documents.csv',m['index_sha256'],5543123)]
for r in m['selected']:
    assert r['source']=='minipdf' and r['licence']=='Apache-2.0'
    for k in ('document','pdf'):
        rel=r[k]; assert rel.startswith('documents/docx/minipdf/classic/docx/')
        jobs.append((rel,rel,r[k+'_sha256'],int(r[k+'_bytes'])))
assert len(jobs)==173
for source,rel,digest,size in jobs:
    dst=(corpus/rel).resolve(); assert dst.is_relative_to(corpus)
    if dst.exists():
        data=dst.read_bytes()
        if len(data)!=size or sha(data)!=digest: raise ValueError(f'existing content mismatch: {rel}; not overwritten')
    else:
        req=urllib.request.Request(base+urllib.parse.quote(source,safe='/'),headers={'User-Agent':'Ream-benchmark-reproduction/1.0'})
        with urllib.request.urlopen(req,timeout=60) as response: data=response.read(size+1)
        if len(data)!=size or sha(data)!=digest: raise ValueError(f'download mismatch: {rel}; not stored')
        dst.parent.mkdir(parents=True,exist_ok=True)
        with dst.open('xb') as f:f.write(data)
    print('verified',rel)
# License and upstream attribution travel with the local corpus; preserve originals.
license_hashes=json.loads((root/'availability.json').read_text())['license_notice_sha256']
for rel,digest in license_hashes.items():
    data=(root/'upstream'/rel).read_bytes();assert sha(data)==digest
    dst=(corpus/rel).resolve();assert dst.is_relative_to(corpus)
    dst.parent.mkdir(parents=True,exist_ok=True)
    if dst.exists():assert sha(dst.read_bytes())==digest
    else:
        with dst.open('xb') as f:f.write(data)
print('Verified all 86 pairs and the index; nothing substituted.')
