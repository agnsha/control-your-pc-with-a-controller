"""Gets real taps from Google's "Android in the Wild" (CC BY 4.0).

Usage: python3 fetch_taps.py OUT.jsonl.gz

Reads some of the files at gs://gresearch/android-in-the-wild, which Google
Research publishes, straight from its storage. Pictures and words are thrown
away at once: only the boxes on each screen, their kind, and the place of the
tap are kept. About 13 GB pass through, 14 MB stay.
"""
import gzip
import json
import random
import sys
import time
import urllib.request

from tfrecord import example, records
from concurrent.futures import ProcessPoolExecutor
def listing(prefix):
    tok=''; out=[]
    while True:
        u="https://storage.googleapis.com/storage/v1/b/gresearch/o?prefix=android-in-the-wild/%s/&maxResults=1000&fields=nextPageToken,items(name,size)%s"%(prefix,'&pageToken='+tok if tok else '')
        d=json.load(urllib.request.urlopen(u,timeout=60)); out+=d.get('items',[]); tok=d.get('nextPageToken')
        if not tok: return [(i['name'],int(i['size'])) for i in out if int(i['size'])>1000]
def one(name):
    try: raw=urllib.request.urlopen("https://storage.googleapis.com/gresearch/"+name,timeout=300).read()
    except Exception as e: return name,[],0
    rows=[]
    try:
        for r in records(raw):
            e=example(r); g=lambda k,d=None:e.get(k,[d])
            if g('results/action_type')[0]!=4: continue
            t,l=g('results/yx_touch'),g('results/yx_lift')
            if len(t)<2 or len(l)<2: continue
            tap=((t[0]-l[0])**2+(t[1]-l[1])**2)**.5<=0.04
            if not tap: continue
            p=[round(v,4) for v in e.get('image/ui_annotations_positions',[])]
            text=e.get('image/ui_annotations_text',[]); ty=e.get('image/ui_annotations_ui_types',[])
            rows.append(dict(ep=g('episode_id',b'')[0].decode(),st=g('step_id',0)[0],dev=g('device_type',b'')[0].decode(),wh=[g('image/width',0)[0],g('image/height',0)[0]],act=g('current_activity',b'')[0].decode().split('/')[0],tap=[round(v,4) for v in t],box=p,len=[len(x.decode('utf8','ignore')) for x in text],ty=[x.decode()[:20] for x in ty]))
    except Exception as e: pass
    return name,rows,len(raw)
if __name__=='__main__':
    want={'general':321,'web_shopping':90,'install':90,'single':60,'google_apps':60}
    random.seed(5); jobs=[]
    for k,n in want.items():
        l=[x for x in listing(k) if x[1]<80e6]; random.shuffle(l); jobs+=[(k,x[0]) for x in l[:n]]
        print(k,len(l),flush=True)
    random.shuffle(jobs); total=0; bytes_=0; t0=time.time()
    with ProcessPoolExecutor(5) as ex, gzip.open(sys.argv[1],'wt') as f:
        for (k,_),(name,rows,b) in zip(jobs,ex.map(one,[j[1] for j in jobs])):
            for r in rows: r['set']=k; f.write(json.dumps(r)+'\n')
            total+=len(rows); bytes_+=b
            print(name.split('/')[-1],len(rows),total,b>>20,bytes_>>20,int(time.time()-t0),flush=True)
