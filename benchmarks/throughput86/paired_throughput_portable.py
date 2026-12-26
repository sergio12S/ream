"""Frozen 86-case sequential warm CLI throughput. Timing and validation are separate modes."""
import argparse, collections, ctypes, ctypes.wintypes as w, hashlib, json, os, pathlib, platform, re, statistics, subprocess, sys, time
BUNDLE=pathlib.Path(__file__).resolve().parent
parser=argparse.ArgumentParser()
parser.add_argument('mode',choices=('timing','analyze'))
for name in ('quality-bundle','corpus','ream-exe','office2pdf-exe','output'): parser.add_argument('--'+name,required=True,type=pathlib.Path)
parser.add_argument('--quality-font-inventory',type=pathlib.Path,help='Optional local-only inventory from actual quality rerun')
args=parser.parse_args()
ROOT=args.output.resolve(); CORPUS=args.corpus.resolve(); QUALITY=args.quality_bundle.resolve()
assert ROOT!=CORPUS and not ROOT.is_relative_to(CORPUS) and not CORPUS.is_relative_to(ROOT)
assert ROOT!=BUNDLE and not BUNDLE.is_relative_to(ROOT)
M=json.loads((BUNDLE/'manifest.portable.json').read_text(encoding='utf-8'))
CASES={x['id']:dict(x) for x in M['cases']}; ENGINES={k:dict(v) for k,v in M['engines'].items()}
for k,e in ENGINES.items(): e['exe']=str((args.ream_exe if k=='ream' else args.office2pdf_exe).resolve())
for c in CASES.values():
    for k in ('doc','ref'):
        path=(CORPUS/c[k]).resolve();assert path.is_relative_to(CORPUS);c[k]=str(path)
sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
def dump(name,x): (ROOT/name).write_text(json.dumps(x,indent=2,ensure_ascii=False),encoding='utf-8')
def verify():
    for f,k in [('selection.json','source_manifest_sha256'),('availability.json','availability_sha256'),('results/engines.json','quality_engines_sha256')]:
        assert sha(QUALITY/f)==M[k],f
    assert sha(CORPUS/'documents.csv')==M['index_sha256']
    # Original harness and manifest hashes are historical provenance, not portable files.
    assert sha(BUNDLE/'manifest.portable.json')=='d195f18f94c94ba91f7102043f8ffb1c55b542505637478f1c8dab4635826d14'
    assert len(CASES)==86 and len(M['schedule'])==516 and len({(r['case'],r['engine'],r['run']) for r in M['schedule']})==516 and len(M['warmup'])==4
    for e in ENGINES.values():
        p=pathlib.Path(e['exe']);assert p.is_file() and p.stat().st_size==e['bytes'] and sha(p)==e['sha256'],p
    for c in CASES.values():
        for k in ('doc','ref'):
            p=pathlib.Path(c[k]);assert p.is_file() and p.stat().st_size==c[k+'_bytes'] and sha(p)==c[k+'_sha'],p

# Query OS per-process counters after wall timing ends. Never poll during measured conversions.
class PROCESS_MEMORY_COUNTERS_EX(ctypes.Structure):
    _fields_=[('cb',w.DWORD),('PageFaultCount',w.DWORD),('PeakWorkingSetSize',ctypes.c_size_t),('WorkingSetSize',ctypes.c_size_t),('QuotaPeakPagedPoolUsage',ctypes.c_size_t),('QuotaPagedPoolUsage',ctypes.c_size_t),('QuotaPeakNonPagedPoolUsage',ctypes.c_size_t),('QuotaNonPagedPoolUsage',ctypes.c_size_t),('PagefileUsage',ctypes.c_size_t),('PeakPagefileUsage',ctypes.c_size_t),('PrivateUsage',ctypes.c_size_t)]

def get_process_metrics(proc):
    result=dict(cpu_ms=None,cpu_user_ms=None,cpu_kernel_ms=None,peak_working_set_bytes=None,cpu_metric_error=None,memory_metric_error=None)
    try:
        handle=w.HANDLE(int(proc._handle)); kernel=ctypes.WinDLL('kernel32',use_last_error=True); gt=kernel.GetProcessTimes
        gt.argtypes=[w.HANDLE,*([ctypes.POINTER(w.FILETIME)]*4)];gt.restype=w.BOOL
        c,e,k,u=[w.FILETIME() for _ in range(4)]
        if gt(handle,ctypes.byref(c),ctypes.byref(e),ctypes.byref(k),ctypes.byref(u)):
            ms=lambda v:((v.dwHighDateTime<<32)|v.dwLowDateTime)*1e-4
            result.update(cpu_ms=ms(k)+ms(u),cpu_user_ms=ms(u),cpu_kernel_ms=ms(k))
        else: result['cpu_metric_error']=f'Win32 GetProcessTimes error {ctypes.get_last_error()}'
        psapi=ctypes.WinDLL('psapi',use_last_error=True); gm=psapi.GetProcessMemoryInfo; gm.argtypes=[w.HANDLE,ctypes.POINTER(PROCESS_MEMORY_COUNTERS_EX),w.DWORD]; gm.restype=w.BOOL
        mem=PROCESS_MEMORY_COUNTERS_EX();mem.cb=ctypes.sizeof(mem)
        if gm(handle,ctypes.byref(mem),mem.cb):
            if 0<int(mem.PeakWorkingSetSize) and int(mem.PeakWorkingSetSize)>=int(mem.WorkingSetSize):result['peak_working_set_bytes']=int(mem.PeakWorkingSetSize)
            else:result['memory_metric_error']='post-exit API gave zero/implausible peak'
        else:result['memory_metric_error']=f'Win32 GetProcessMemoryInfo error {ctypes.get_last_error()}'
    except Exception as exc:result['metric_exception']=repr(exc)
    return result

def env_for_both():
    env=dict(os.environ)
    for k in M['environment']['remove']:env.pop(k,None)
    env.update(OMP_NUM_THREADS='1',OPENBLAS_NUM_THREADS='1',MKL_NUM_THREADS='1',XDG_CACHE_HOME=str(ROOT/'cache'))
    return env

def invocation(t,out,env):
    e=t['engine'];c=CASES[t['case']];p=ENGINES[e]['exe'];cmd=[p,'convert',c['doc'],str(out)] if e=='ream' else [p,c['doc'],'-o',str(out)]
    proc=None;timeout=False;launch_error=None;stdout=b'';stderr=b'';rc=None
    start=time.perf_counter()
    try:
        proc=subprocess.Popen(cmd,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
        try:stdout,stderr=proc.communicate(timeout=M['timeout_seconds'])
        except subprocess.TimeoutExpired:
            timeout=True;proc.kill();stdout,stderr=proc.communicate()
        rc=proc.returncode
    except Exception as exc:
        launch_error=repr(exc)
        if proc is not None and proc.poll() is None:
            proc.kill();stdout,stderr=proc.communicate();rc=proc.returncode
    wall_ms=(time.perf_counter()-start)*1000
    # Capture counters and hash output after stopping timer. Windows may not expose memory after process exit.
    meters=get_process_metrics(proc) if proc is not None else dict(cpu_ms=None,peak_working_set_bytes=None)
    sout=stdout.decode('utf-8','replace');serr=stderr.decode('utf-8','replace')
    row=dict(**t,wall_ms=wall_ms,rc=rc,timed_out=timeout,launch_error=launch_error,stdout=sout,stderr=serr,partial=('PARTIAL output' in sout or 'PARTIAL output' in serr) if e=='ream' else None,out=str(out),bytes=out.stat().st_size if out.is_file() else None,sha=sha(out) if out.is_file() else None,**meters)
    if e=='ream':
        for k in ('load','parse','layout','subset','write','total'):
            m=re.search(r'\b'+k+r'=([0-9.]+)ms',sout);row[k]=float(m.group(1)) if m else None
        for k in ('pages','skippedTables','skippedImages','uncoveredCodepoints','unsupportedObjects','unsupportedComplexText','revisionParts','dynamicControlParts'):
            m=re.search(r'\b'+k+r'=(\d+)',sout);row[k]=int(m.group(1)) if m else None
    return row

def fonts():
    dirs=[pathlib.Path(os.environ.get('WINDIR','C:/Windows'))/'Fonts',pathlib.Path(os.environ.get('LOCALAPPDATA',''))/'Microsoft/Windows/Fonts'];out=[]
    for directory in dirs:
        if directory.is_dir():
            for f in sorted(directory.iterdir(),key=lambda p:p.name.lower()):
                if f.is_file() and f.suffix.lower() in ('.ttf','.ttc','.otf','.otc'):
                    st=f.stat();out.append(dict(directory=str(directory),name=f.name,bytes=st.st_size,mtime_ns=st.st_mtime_ns))
    return out

def timing():
    verify();ROOT.mkdir(exist_ok=False);out=ROOT/'timed-pdf';out.mkdir(exist_ok=False);env=env_for_both();cache=ROOT/'cache';cache.mkdir(exist_ok=False)
    inv=fonts();dump('font-inventory.json',inv);previous=args.quality_font_inventory;old_inv=json.loads(previous.read_text()) if previous else None
    meta=dict(manifest_sha256=sha(BUNDLE/'manifest.portable.json'),script_sha256=sha(pathlib.Path(__file__)),python=sys.version,platform=platform.platform(),engines=ENGINES,commands=M['command'],timeout_seconds=M['timeout_seconds'],font_inventory_matches_quality=(inv==old_inv) if previous else None,font_inventory_previous_sha=sha(previous) if previous else None,font_inventory_current_sha=sha(ROOT/'font-inventory.json'),environment=M['environment'],start=time.strftime('%Y-%m-%dT%H:%M:%S%z'),warmups=[])
    for t in M['warmup']:
        row=invocation(t,out/f"warm-{t['case']}-{t['engine']}.pdf",env);meta['warmups'].append(row);print('warmup',t['case'],t['engine'],row['rc'],flush=True)
    dump('metadata.json',meta)
    rows=[]
    with (ROOT/'timings.jsonl').open('x',encoding='utf-8') as journal:
        for i,t in enumerate(M['schedule'],1):
            path=out/f"{t['case']}-{t['engine']}-{t['run']}.pdf";row=invocation(t,path,env);rows.append(row);journal.write(json.dumps(row,ensure_ascii=False)+'\n');journal.flush()
            print(f"{i}/516 {t['case']} {t['engine']} run={t['run']} rc={row['rc']} timeout={row['timed_out']} wall={row['wall_ms']:.1f}ms partial={row['partial']}",flush=True)
    assert len(rows)==516;dump('timings.json',rows);meta['end']=time.strftime('%Y-%m-%dT%H:%M:%S%z');dump('metadata.json',meta);verify()
    print('timing complete: 516 attempts, failures/partial retained; run analyze separately',flush=True)
    return 0

def quantile(values,p):
    if not values:return None
    a=sorted(values);pos=(len(a)-1)*p;lo=int(pos);hi=min(lo+1,len(a)-1);return a[lo]+(a[hi]-a[lo])*(pos-lo)
def distribution(rows,key):
    v=[r[key] for r in rows if r.get(key) is not None];return dict(n=len(v),p50=statistics.median(v) if v else None,p95=quantile(v,.95))

def analyze():
    verify(); rows=json.loads((ROOT/'timings.json').read_text());assert len(rows)==516
    import pymupdf
    # Open and enumerate PDFs after all measured attempts; no raster quality rescoring.
    for r in rows:
        r['valid_pdf']=False;r['pages_validated']=None;r['pdf_validation_error']=None
        if r['sha'] is not None:
            try:
                path=pathlib.Path(r['out']);assert sha(path)==r['sha']
                with pymupdf.open(path) as doc:
                    assert doc.is_pdf and len(doc)>0 and not doc.needs_pass
                    # Access each page rectangle, rather than only trusting the header.
                    assert all(p.rect.width>0 and p.rect.height>0 for p in doc)
                    r['pages_validated']=len(doc);r['valid_pdf']=True
            except Exception as exc:r['pdf_validation_error']=repr(exc)
        r['ordinary_valid_output']=r['rc']==0 and not r['timed_out'] and not r['launch_error'] and r['valid_pdf']
        # Office2pdf has no comparable strict known-omission diagnostics; null, not assumed complete.
        r['ream_no_known_omission']=r['ordinary_valid_output'] and not r['partial'] if r['engine']=='ream' else None
    by={(case,e):[r for r in rows if r['case']==case and r['engine']==e] for case in CASES for e in ENGINES}
    summary={};per_case=[]
    for e in ENGINES:
        a=[r for r in rows if r['engine']==e]; ok=[r for r in a if r['ordinary_valid_output']]; no_known=[r for r in a if r['ream_no_known_omission'] is True]; total_s=sum(r['wall_ms'] for r in a)/1000
        summary[e]=dict(binary_bytes=ENGINES[e]['bytes'],attempts=len(a),ordinary_valid_outputs=len(ok),invalid_or_process_failed=len(a)-len(ok),timeouts=sum(r['timed_out'] for r in a),rc_counts=dict(collections.Counter(str(r['rc']) for r in a)),known_partial_attempts=sum(r['partial'] is True for r in a) if e=='ream' else None,known_no_omission_valid_outputs=len(no_known) if e=='ream' else None,aggregate_engine_elapsed_s=total_s,attempts_per_s=len(a)/total_s,ordinary_valid_outputs_per_s=len(ok)/total_s,known_no_omission_valid_outputs_per_s=len(no_known)/total_s if e=='ream' else None,wall_ms_all_attempts=distribution(a,'wall_ms'),wall_ms_ordinary_valid=distribution(ok,'wall_ms'),main_process_cpu_ms_all_available=distribution(a,'cpu_ms'),main_process_cpu_ms_valid_available=distribution(ok,'cpu_ms'),peak_working_set_bytes_all_available=distribution(a,'peak_working_set_bytes'),peak_working_set_bytes_valid_available=distribution(ok,'peak_working_set_bytes'),deterministic_pdf_cases=sum(len([r for r in by[c,e] if r['ordinary_valid_output']])==3 and len({r['sha'] for r in by[c,e]})==1 for c in CASES),partial_note='rc0 and valid PDF is not proof of complete/correct content; Office2pdf comparable strict coverage unknown')
    for case in CASES:
        a={}
        for e in ENGINES:
            rr=by[case,e];a[e]=dict(attempts=3,valid=sum(r['ordinary_valid_output'] for r in rr),rc=[r['rc'] for r in rr],partial=[r['partial'] for r in rr],wall_ms=distribution(rr,'wall_ms'),cpu_ms=distribution(rr,'cpu_ms'),peak_working_set_bytes=distribution(rr,'peak_working_set_bytes'),pdf_sha=[r['sha'] for r in rr],pages=[r['pages_validated'] for r in rr])
        pairs=[]
        for rep in range(3):
            x=next(r for r in by[case,'ream'] if r['run']==rep);y=next(r for r in by[case,'office2pdf'] if r['run']==rep)
            pairs.append(dict(run=rep,both_ordinary_valid=x['ordinary_valid_output'] and y['ordinary_valid_output'],wall_ratio_office2pdf_over_ream=y['wall_ms']/x['wall_ms'] if x['wall_ms']>0 else None))
        per_case.append(dict(case=case,engines=a,pairs=pairs))
    summary['comparison']=dict(median_wall_ratio_office2pdf_over_ream_all=summary['office2pdf']['wall_ms_all_attempts']['p50']/summary['ream']['wall_ms_all_attempts']['p50'],throughput_ratio_ream_over_office2pdf_ordinary_valid=summary['ream']['ordinary_valid_outputs_per_s']/summary['office2pdf']['ordinary_valid_outputs_per_s'] if summary['office2pdf']['ordinary_valid_outputs_per_s']>0 else None,scope='all 516 attempts incl failures; successful-only shown separately; not new blind quality or universal speed claim; measured warm CLI launch+conversion, default fonts, main process counters only; peak working set null if post-exit unsupported; CPU coarsely quantized on Windows',pdf_validation='PyMuPDF opens and enumerates page geometry; not visual/text fidelity',pymupdf=pymupdf.VersionBind)
    dump('validated-attempts.json',rows);dump('per-case.json',per_case);dump('summary.json',summary);print(json.dumps(summary,indent=2,ensure_ascii=False));return 0

if __name__=='__main__':
    sys.exit({'timing':timing,'analyze':analyze}[args.mode]())
