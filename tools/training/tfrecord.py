"""Reads TFRecord files without TensorFlow."""
import gzip, struct, sys, io, urllib.request, json, collections
def records(raw):
    f=gzip.GzipFile(fileobj=raw) if not isinstance(raw,bytes) else io.BytesIO(gzip.decompress(raw))
    while True:
        h=f.read(12)
        if len(h)<12: return
        n=struct.unpack('<Q',h[:8])[0]
        d=f.read(n); f.read(4)
        if len(d)<n: return
        yield d
def varint(b,i):
    s=r=0
    while True:
        c=b[i]; i+=1; r|=(c&127)<<s; s+=7
        if c<128: return r,i
def fields(b):
    i=0
    while i<len(b):
        k,i=varint(b,i); t=k&7
        if t==0: v,i=varint(b,i)
        elif t==2:
            n,i=varint(b,i); v=b[i:i+n]; i+=n
        elif t==5: v=b[i:i+4]; i+=4
        elif t==1: v=b[i:i+8]; i+=8
        yield k>>3,v
def example(b, skip=(b'image/encoded',)):
    out={}
    for _,feats in fields(b):
        for _,entry in fields(feats):
            e=dict(fields(entry)); name=e[1]
            if name in skip: continue
            for kind,val in fields(e.get(2,b'')):
                if kind==1: out[name.decode()]=[v for _,v in fields(val)]
                elif kind==2:
                    r=[]
                    for _,v in fields(val): r+=list(struct.unpack('<%df'%(len(v)//4),v))
                    out[name.decode()]=r
                else:
                    r=[]
                    for _,v in fields(val):
                        if isinstance(v,int): r.append(v)
                        else:
                            i=0
                            while i<len(v): x,i=varint(v,i); r.append(x)
                    out[name.decode()]=r
    return out
if __name__=='__main__':
    raw=urllib.request.urlopen(sys.argv[1]).read()
    c=collections.Counter(); n=0
    for r in records(raw):
        e=example(r); n+=1
        c[(e['device_type'][0],e['image/height'][0],e['image/width'][0])]+=1
        if n==2:
            print({k:(v[:12] if len(v)>12 else v) for k,v in e.items()})
    print(n,c,len(raw)//2**20,'MB')
