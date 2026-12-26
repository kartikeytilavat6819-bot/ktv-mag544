# how long the graphics chip needs per picture, screen by screen: python gpu.py <engine for the box> ...   (boxrun.py --make first; ktv-ui stopped)
import subprocess,sys,os,re
os.environ['MSYS_NO_PATHCONV']='1'; STB=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','tools','stb.py'); stb=lambda *a:subprocess.run([sys.executable,STB,*a],capture_output=True,text=True,encoding='utf-8',errors='replace').stdout
if 'on' == subprocess.run([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','tools','stb.py'),'cat /mnt/Userfs/data/glasshome-power'],env=dict(os.environ,MSYS_NO_PATHCONV='1'),capture_output=True,text=True).stdout.strip() and '--anyway' not in sys.argv: sys.exit('the box is on: somebody may be watching')
open('feed/gpu.sh','w',newline='\n').write(r'''cd /tmp/ku; export XDG_RUNTIME_DIR=/run WAYLAND_DISPLAY=infomir-shell MALLOC_ARENA_MAX=2; killall ktv-ui 2>/dev/null; sleep .3
KTV_TRACE=2 ./$1 > log 2>&1 & P=$!; sleep 1; T=$(printf '\t'); : > marks
while IFS="$T" read -r w j; do case "$j" in '#'*) echo "$(cut -d' ' -f1 /proc/uptime) ${j#?}" >> marks;; *) printf %s "$j" | curl -s -o /dev/null --data-binary @- http://127.0.0.1:8097/; sleep $w;; esac; done < run.txt
kill $P; cat marks; echo ==; grep chip log''')
stb('put','feed/run.txt','/tmp/ku/run.txt'); stb('put','feed/gpu.sh','/tmp/ku/gpu.sh'); R={}
for n,f in enumerate(sys.argv[1:]):
    stb('put',f,'/tmp/ku/e%d'%n); a,b=stb('chmod +x /tmp/ku/e%d; sh /tmp/ku/gpu.sh e%d'%(n,n)).split('==')
    M=[(float(l.split(' ',1)[0])*1000,l.split(' ',1)[1]) for l in a.strip().splitlines()]; L=[tuple(map(float,x.split()[1:3])) for x in b.strip().splitlines()]
    for i,(t,name) in enumerate(M):
        end=M[i+1][0] if i+1<len(M) else 1e18; v=sorted(g for u,g in L if t<=u<end)
        if v: R.setdefault(name,[]).append('%5.1f %5.1f %5.1f'%(sum(v)/len(v),v[int(len(v)*.9)],v[-1]))
print('%-30s'%'ms per picture: avg, 9 of 10, max',*[os.path.basename(f)[-16:].rjust(20) for f in sys.argv[1:]])
for k,v in R.items(): print('%-34s'%k,*['  '+x+' ' for x in v])
