"""Makes the recordings of the instruments of the ambience (src-tauri/instruments).

The notes come from free libraries (CC0): VCSL (piano, harp), Karoryfer (emily,
a soft electric guitar, and cello) and FreePats (nylon, a Spanish guitar). Each
instrument is one file with its notes in slots of the same length.

    python scripts/instruments.py <folder of the samples> <folder for the result>
"""
import json
import numpy as np, subprocess, glob, os, re, sys, wave
SR=44100; S=sys.argv[1]; OUT=sys.argv[2]
N={'c':0,'d':2,'e':4,'f':5,'g':7,'a':9,'b':11}
def load(p):
    b=subprocess.run(['ffmpeg','-v','error','-i',p,'-f','f32le','-ac','2','-ar',str(SR),'-'],capture_output=True).stdout
    return np.frombuffer(b,np.float32).reshape(-1,2).astype(np.float64)
def midi(name):
    m=re.match(r'([a-gA-G])([#sb]?)(\d)$',name); return N[m[1].lower()]+{'':0,'#':1,'s':1,'b':-1}[m[2]]+12*(int(m[3])+1)
def pitch(x,guess):
    a=x[int(.15*SR):int(.15*SR)+32768].mean(1); a=a*np.hanning(len(a)); f=np.abs(np.fft.rfft(a,1<<18)); fr=np.fft.rfftfreq(1<<18,1/SR)
    best=[]
    for m in np.arange(guess-13,guess+13.01,.05):
        h=440*2**((m-69)/12); best.append((sum(np.log(1e-6+f[min(len(f)-1,int(round(h*k/fr[1])))]) /k**.5 for k in range(1,6)),m))
    return max(best)[1]
def bank(files,trim=True):
    b={}
    for p,n in files:
        x=load(p); e=np.abs(x).max(1); i=np.argmax(e>e.max()*.04); x=x[max(0,i-60):]; x=x/np.sqrt((x[:SR]**2).mean())*.1
        b[midi(n)]=x
    return b
def f(pre): return [(p,os.path.basename(p)[len(pre)+1:-4]) for p in glob.glob(f'{S}/smp/{pre}_*.wav')]
B={k:bank(f(k)) for k in('piano','emily','cello','harp')}
B['nylon']=bank([(p,os.path.basename(p)[:-5]) for p in glob.glob(f'{S}/nylon/*/samples/*.flac')])
OFF={}
for k,b in B.items():
    d=[pitch(x,m)-m for m,x in sorted(b.items())]; o=int(round(np.median(d)/12)*12); OFF[k]=o
    print(k,'offset',o,'deviation',[round(v-o,2) for v in d])
    B[k]={m+o:x for m,x in b.items()}

# Seconds of each note, and whether it keeps its two sides. The ambience is
# soft: nothing above 12 kHz is heard, and half the rate is half the memory.
SLOTS={'nylon':(5,1),'piano':(8,2),'emily':(7,1),'cello':(6,1),'harp':(4,1)}
index={}
for k,(sec,ch) in SLOTS.items():
    n=int(sec*SR); parts=[]; notes=sorted(B[k])
    if k=='nylon': notes=[m for m in notes if 38<=m<=79][::2]
    for m in notes:
        x=B[k][m][:n]; x=x if ch==2 else x.mean(1,keepdims=True)
        y=np.zeros((n,ch)); a=min(int(1.2*SR),len(x)//2); x=x.copy(); x[-a:]*=(np.cos(np.linspace(0,np.pi,a))*.5+.5)[:,None]; y[:len(x)]=x; parts.append(y)
    y=np.concatenate(parts); peak=np.abs(y).max(); y=y/peak*.89; raw=f'{OUT}/{k}.f32'; y.astype(np.float32).tofile(raw)
    subprocess.run(['ffmpeg','-v','error','-y','-f','f32le','-ar',str(SR),'-ac',str(ch),'-i',raw,'-ar','24000','-c:a','libvorbis','-q:a','5',f'{OUT}/{k}.ogg'],check=True); os.remove(raw)
    index[k]=dict(notes=notes,slot=sec,channels=ch,gain=round(float(peak),3))
print(json.dumps(index))
