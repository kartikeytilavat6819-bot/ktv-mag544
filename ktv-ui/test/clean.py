# runs the box test and leaves out the moments where the box restarts its own HDMI picture (only happens while the TV is off)
import subprocess,sys,re,os,collections
os.environ['MSYS_NO_PATHCONV']='1'; os.environ['PYTHONHASHSEED']='0'; STB=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','tools','stb.py'); stb=lambda *a:subprocess.run([sys.executable,STB,*a],capture_output=True,text=True,encoding='utf-8',errors='replace').stdout
tot=collections.Counter(); hist=collections.Counter()
for n in range(int(sys.argv[1])):
    out=subprocess.run([sys.executable,'boxrun.py']+(['--keep'] if n or '--keep' in sys.argv else []),capture_output=True,text=True,encoding='utf-8').stdout
    if n==0: print(out[:out.find('total')])
    stb('get','/tmp/ku/log','trace.txt'); d=stb('dmesg | grep "config HPLL done"'); cuts=[float(x)*1000 for x in re.findall(r'\[ *([\d.]+)\]',d)]
    l=[list(map(float,re.findall(r'[\d.]+',x))) for x in open('trace.txt') if 'gap' in x]; t0=l[0][1]; ok=[x for x in l if x[1]>t0+2000 and not any(c-2800<x[1]<c+900 for c in cuts)]
    late=[x for x in ok if x[0]>1]; tot['pictures']+=len(ok); tot['skipped']+=sum(int(x[0])-1 for x in late); tot['left out']+=len(l)-len(ok)
    for i,x in enumerate(l):
        if x in late: hist['first of a movement' if l[i-1][2]>60 or l[i-1][2]>17.5 and i>1 and l[i-2][2]>60 else 'inside a movement']+=1; 
    for x in late[:12]: print('  t+%.1fs beats %d gap %.1f build %.1f draw %.1f swap %.1f'%((x[1]-t0)/1000,*[x[0]],*x[2:]))
print(dict(tot),dict(hist),'build+draw avg %.1f ms, max %.1f'%(sum(x[3]+x[4] for x in ok)/len(ok),max(x[3]+x[4] for x in ok)))
