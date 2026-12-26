from pathlib import Path
import json,csv,os,subprocess,hashlib,re,unicodedata,collections,difflib,statistics,random,argparse
import pymupdf as fitz
import numpy as np
root=Path(__file__).resolve().parent
parser=argparse.ArgumentParser(description='Frozen heldout86 quality benchmark; no performance timing')
parser.add_argument('--ream-exe',required=True,type=Path)
parser.add_argument('--ream-sha',required=True)
parser.add_argument('--baseline-exe',type=Path)
parser.add_argument('--baseline-sha')
parser.add_argument('--corpus',required=True,type=Path,help='Downloaded SHA-verified corpus directory')
parser.add_argument('--office2pdf-exe',required=True,type=Path)
parser.add_argument('--output',required=True,type=Path)
args=parser.parse_args()
assert len(args.ream_sha)==64 and bool(args.baseline_exe)==bool(args.baseline_sha)
corpus=args.corpus.resolve()
sel=json.loads((root/'selection.json').read_text(encoding='utf-8'))
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
assert sha(root/'selection.json')=='3a35ed5024a9ece78a34aef2022c47e989ebd8622c7d74d2fe16c1704ce603cc'
assert sha(corpus/'documents.csv')==sel['index_sha256']=='faa70536405eecf09e6e1d1e417939d0d1c27cd0849bf4439c993021af51c2cb'
cases=[]
for r in sel['selected']:
 doc=corpus/r['document'];ref=corpus/r['pdf']
 assert r['source']=='minipdf' and r['licence']=='Apache-2.0'
 assert sha(doc)==r['document_sha256'] and sha(ref)==r['pdf_sha256']
 assert doc.stat().st_size==int(r['document_bytes']) and ref.stat().st_size==int(r['pdf_bytes'])
 cases.append({'id':r['id'],'category':r['category'],'doc':str(doc),'ref':str(ref)})
assert len(cases)==86
engine={
 'ream':args.ream_exe.resolve(),
 'office2pdf':args.office2pdf_exe.resolve(),
}
expected_hash={'ream':args.ream_sha.lower(),'office2pdf':'6e85c5fb5c9b143f78256e1fbf567fb3478e2b09005e8e88a74bd48a7d0f79dc'}
if args.baseline_exe:
 assert len(args.baseline_sha)==64
 engine['ream-baseline']=args.baseline_exe.resolve()
 expected_hash['ream-baseline']=args.baseline_sha.lower()
assert all(sha(engine[k])==v for k,v in expected_hash.items())
env=dict(os.environ)
env['XDG_CACHE_HOME']=str(args.output.resolve()/'cache')
env.pop('REAM_FONT',None);env.pop('REAM_TEST_FONT',None);env.pop('RUST_LOG',None)
env['OMP_NUM_THREADS']='1';env['OPENBLAS_NUM_THREADS']='1';env['MKL_NUM_THREADS']='1'
outroot=args.output.resolve()
assert not outroot.exists(), 'output must be a new directory'
assert not outroot.is_relative_to(corpus), 'keep outputs outside corpus'
assert not corpus.is_relative_to(outroot), 'keep output from being a parent of corpus'
outroot.mkdir(exist_ok=False)
engine_meta={}
font_dirs=[Path(os.environ.get('WINDIR','C:/Windows'))/'Fonts',Path(os.environ.get('LOCALAPPDATA',''))/'Microsoft/Windows/Fonts']
inventory=[]
for directory in font_dirs:
 if directory.is_dir():
  for font in sorted(directory.iterdir(),key=lambda f:f.name.lower()):
   if font.is_file() and font.suffix.lower() in ('.ttf','.ttc','.otf','.otc'):
    st=font.stat();inventory.append({'directory':str(directory),'name':font.name,'bytes':st.st_size,'mtime_ns':st.st_mtime_ns})
(outroot/'font-inventory.local.json').write_text(json.dumps(inventory,indent=2),encoding='utf8')
for k,p in engine.items():
 r=subprocess.run([str(p),'--version'],env=env,capture_output=True,text=True,timeout=30)
 assert r.returncode==0
 engine_meta[k]={'version':r.stdout.strip(),'sha256':sha(p),'binary_bytes':p.stat().st_size}
print('VERIFIED 86 SHA pairs, frozen binaries',json.dumps(engine_meta),flush=True)
(outroot/'engines.json').write_text(json.dumps(engine_meta,indent=2))
def runargs(k,inp,out):
 return [str(engine[k]),'convert',inp,out,'--strict'] if k.startswith('ream') else [str(engine[k]),inp,'-o',out]
results=[]
for ci,c in enumerate(cases,1):
 for k in engine:
  out=outroot/f"{c['id']}.{k}.pdf";log=out.with_suffix('.log')
  r={'case':c['id'],'category':c['category'],'engine':k,'out':out.name,'log':log.name}
  try:
   with log.open('wb') as f:
    try:
     proc=subprocess.run(runargs(k,c['doc'],str(out)),env=env,stdout=f,stderr=subprocess.STDOUT,timeout=120)
     r['rc']=proc.returncode
    except subprocess.TimeoutExpired:r['rc']=-1;r['timed_out']=True
   r['detected_partial']=b'PARTIAL output' in log.read_bytes() if k.startswith('ream') else None
   r['output_bytes']=out.stat().st_size if out.is_file() else 0
   r['output_sha256']=sha(out) if out.is_file() else None
  except Exception as e:r['exception']=type(e).__name__;r['rc']=-2
  results.append(r)
  with (outroot/'conversions.jsonl').open('a',encoding='utf-8') as f:f.write(json.dumps(r)+'\n')
  print('convert',ci,k,c['id'],'rc',r['rc'],'partial',r.get('detected_partial'),'bytes',r.get('output_bytes'),flush=True)
def norm(s):
 s=unicodedata.normalize('NFC',s)
 return ' '.join(s.split())
def doc_text(pdf):
 # preserve extraction order, not spatial sort
 return norm(' '.join(p.get_text('text',sort=False) for p in pdf))
def font_names(pdf):
 return sorted(set(re.sub(r'^[A-Z]{6}\+','',x[3]) for p in pdf for x in p.get_fonts()))
def raster(p):
 x=p.get_pixmap(matrix=fitz.Matrix(150/72,150/72),colorspace=fitz.csGRAY,alpha=False)
 return np.frombuffer(x.samples,dtype=np.uint8).reshape(x.height,x.width)
def pad(a,h,w):
 x=np.full((h,w),255,dtype=np.uint8); x[:a.shape[0],:a.shape[1]]=a;return x
def get_ink_dice(a,b):
 h,w=max(a.shape[0],b.shape[0]),max(a.shape[1],b.shape[1])
 am=pad(a,h,w)<220;bm=pad(b,h,w)<220
 total=am.sum()+bm.sum()
 return float(2*np.logical_and(am,bm).sum()/total) if total else 1.0
def block_ssim(a,b):
 # global origin aligned, unweighted 8x8 windows, no shift tolerance; report separately from foreground dice
 h,w=max(a.shape[0],b.shape[0]),max(a.shape[1],b.shape[1]); h=(h+7)//8*8;w=(w+7)//8*8
 a=pad(a,h,w).astype(np.float32).reshape(h//8,8,w//8,8).transpose(0,2,1,3)
 b=pad(b,h,w).astype(np.float32).reshape(h//8,8,w//8,8).transpose(0,2,1,3)
 mu_a=a.mean(axis=(2,3));mu_b=b.mean(axis=(2,3))
 da=a-mu_a[:,:,None,None];db=b-mu_b[:,:,None,None]
 va=(da**2).mean(axis=(2,3));vb=(db**2).mean(axis=(2,3));cov=(da*db).mean(axis=(2,3))
 c1=(.01*255)**2;c2=(.03*255)**2
 return float(np.mean(((2*mu_a*mu_b+c1)*(2*cov+c2))/((mu_a**2+mu_b**2+c1)*(va+vb+c2))))

metrics=['ink_dice_padded','block_ssim_padded','word_recall','word_precision','word_order_seq_ratio']
m=[]
for c in cases:
 with fitz.open(c['ref']) as ref:
  s=doc_text(ref);rt=s.split();rf=font_names(ref)
  for k in engine:
   r=next(x for x in results if x['case']==c['id'] and x['engine']==k)
   x={'case':c['id'],'category':c['category'],'engine':k,'word_pages':len(ref),'word_tokens':len(rt),'word_fonts':rf,'rc':r['rc'],'detected_partial':r.get('detected_partial'),'output_bytes':r.get('output_bytes',0),'output_sha256':r.get('output_sha256')}
   raw={}
   try:
    with fitz.open(outroot/r['out']) as actual:
     assert len(actual)>0
     raw['pages']=len(actual);raw['page_exact']=len(actual)==len(ref);raw['fonts']=font_names(actual)
     t=doc_text(actual);at=t.split();raw['token_count']=len(at)
     both=sum((collections.Counter(rt)&collections.Counter(at)).values())
     raw['word_recall']=both/max(1,len(rt)) if rt else float(not at)
     raw['word_precision']=both/max(1,len(at)) if at else float(not rt)
     raw['word_order_seq_ratio']=difflib.SequenceMatcher(a=rt,b=at,autojunk=False).ratio()
     ref_chars=''.join(s.split());out_chars=''.join(t.split())
     raw['nonspace_char_recall']=sum((collections.Counter(ref_chars)&collections.Counter(out_chars)).values())/max(1,len(ref_chars)) if ref_chars else float(not out_chars)
     raw['nonspace_char_order']=difflib.SequenceMatcher(a=ref_chars,b=out_chars,autojunk=False).ratio()
     raw['page_dimensions_match']=sum(1 for i in range(min(len(ref),len(actual))) if abs(ref[i].rect.width-actual[i].rect.width)<.5 and abs(ref[i].rect.height-actual[i].rect.height)<.5)
     dr=[];sr=[]
     for i in range(min(len(ref),len(actual))):
      a=raster(ref[i]);b=raster(actual[i]);dr.append(get_ink_dice(a,b));sr.append(block_ssim(a,b))
     raw['per_page_ink_dice']=dr
     raw['per_page_block_ssim']=sr
     raw['ink_dice_padded']=sum(dr)/max(len(ref),len(actual))
     raw['block_ssim_padded']=sum(sr)/max(len(ref),len(actual))
   except Exception as e:x['metric_error']=type(e).__name__
   x['raw_diagnostic']=raw
   x['ok']=r['rc']==0 and r.get('detected_partial') is not True and bool(raw) and all(k in raw for k in metrics)
   x['page_exact']=x['ok'] and raw.get('page_exact',False)
   for metric in metrics:x[metric]=raw.get(metric,0.) if x['ok'] else 0.
   m.append(x)
   print('score',k,c['id'],'ok',x['ok'],'page',raw.get('pages'),'dice',round(x['ink_dice_padded'],4),'recall',round(x['word_recall'],4),flush=True)
(outroot/'metrics.json').write_text(json.dumps(m,indent=2))
s={}
for k in engine:
 rows=[x for x in m if x['engine']==k];good=[x for x in rows if x['ok']]
 o={'attempts':len(rows),'success':len(good),'strict_partial_cases':sum(x.get('detected_partial') is True for x in rows) if k.startswith('ream') else None,'pages_exact':sum(x['page_exact'] for x in rows),'reference_pages':sum(x['word_pages'] for x in rows),'produced_pages_diagnostic':sum(x['raw_diagnostic'].get('pages',0) for x in rows),'output_bytes_all':sum(x['output_bytes'] for x in rows),'output_bytes_successful':sum(x['output_bytes'] for x in good)}
 for metric in metrics:
  o[metric+'_all']=statistics.mean(x[metric] for x in rows)
  o[metric+'_successful']=statistics.mean(x[metric] for x in good) if good else None
  have=[x['raw_diagnostic'][metric] for x in rows if metric in x['raw_diagnostic']]
  o[metric+'_raw_valid_pdfs_diagnostic']=statistics.mean(have) if have else None
 o.update(engine_meta[k]);o['renderer_version']=fitz.VersionBind;o['numpy_version']=np.__version__
 s[k]=o
 print('SUMMARY',k,json.dumps(o),flush=True)
(outroot/'summary.json').write_text(json.dumps(s,indent=2))
category_summary={}
for k in engine:
 category_summary[k]={}
 for category in sorted({r['category'] for r in m}):
  rows=[r for r in m if r['engine']==k and r['category']==category]
  category_summary[k][category]={'attempts':len(rows),'success':sum(r['ok'] for r in rows),'page_exact':sum(r['page_exact'] for r in rows),**{metric:statistics.mean(r[metric] for r in rows) for metric in metrics}}
(outroot/'category-summary.json').write_text(json.dumps(category_summary,indent=2))
