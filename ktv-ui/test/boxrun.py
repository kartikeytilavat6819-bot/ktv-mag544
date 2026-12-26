# makes a list of "seconds to wait <tab> message" for every screen, runs it on the box, prints what each screen cost
import json, subprocess, sys, os
PY=sys.executable; STB=os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','tools','stb.py')
A=json.load(open('feed/a.json',encoding='utf-8'))
src=open('feed2.py',encoding='utf-8').read(); out=[]; name=['start']
pics=[]
def walk(o):
    if isinstance(o,str) and (o.startswith('http') or '/wallpapers/' in o) and o not in pics: pics.append(o)
    elif isinstance(o,dict): [walk(v) for v in o.values()]
    elif isinstance(o,list): [walk(v) for v in o]
walk(A); print(len(pics),'pictures')
N=len(pics)
it=lambda n:[pics[n%N] if n%11!=5 else '','Title number %d'%n,40 if n%5==1 else 0,'S1 E%d'%n if n%6==2 else 'New episode' if n%6==4 else '',1 if n%6==4 else 0,'CAM' if n%4==1 else '4K' if n%4==3 else '',1 if n%9==8 else 0]
def m(w,o): out.append('%s\t%s'%(w,json.dumps(o)))
def sec(n): out.append('0\t#'+n)
nav={'t':[['Home',''],['Live TV',''],['Guide',''],['Movies',''],['Series',''],['Search','search'],['Sleep','moon']],'c':0,'f':-1}
rows=[{'k':k,'t':t,'h':h} for k,t,h in (('cw','Continue Watching','Remove'),('mylist','My List','Remove'),('trend','Trending Now',''),('c1','Telugu Movies',''),('c2','Hindi Series',''))]
b={'nav':nav,'clk':'1:18 AM','rows':rows,'f':{'r':0,'on':True,'x':{'cw':[0,0]}},'bg':{'u':pics[0],'m':'b'},'bb':{'t':'A film with a name','m':{'q':'CAM','i':'7.4','x':'2026'},'p':43,'s':'1:52:10 left','d':'A long description that goes over two lines so we can see how the text wraps here and whether the end of it is cut off cleanly with three dots.'},'v':'home'}
for r in rows: b[r['k']+':0']=[it(i+hash(r['k'])%7) for i in range(20)]
m(5,b); sec('home: along a row')
for i in range(1,12): m(.13,{'f':{'r':0,'on':True,'x':{'cw':[i,max(0,i-1)]}}})
m(1,{'bg':{'u':pics[3],'m':'b'}}); sec('home: down the rows')
for i in (1,2,3,4,3,2,1,0): m(.22,{'f':{'r':i,'on':True,'x':{'cw':[11,10],'c1':[i,0]}}})
m(1,{}); sec('tabs: focus along the bar')
for i in (0,1,2,3,4,5,6,5,4,3,2,1,0): m(.13,{'nav':dict(nav,f=i),'f':{'r':0,'on':False,'x':{'cw':[11,10]}}})
m(.8,{}); sec('message out of the bar'); m(1,{'nav':nav,'toast':'Added to My List'}); m(.8,{'toast':None})
sec('Movies opens'); nav=dict(nav,c=3)
lib={'k':'m1','cats':['Sort: Newest']+['Category %d'%i for i in range(1,30)],'li':3,'cat':2,'cs':0,'area':'grid','top':0,'fi':0,'n':60,'lbl':'Telugu Movies','t':'Some film title','m':{'q':'4K','i':'8.1','x':'2025'}}
m(3,{'nav':nav,'lib':lib,'L:0':[it(i) for i in range(20)],'L:20':[it(i) for i in range(20,40)],'L:40':[it(i) for i in range(40,59)],'bg':{'u':pics[5],'m':'d'},'v':'lib'}); sec('Movies: through the posters')
for i in (1,2,3,4,5,11,17,23,29,28,27,21,15,9,3): m(.15,{'lib':dict(lib,fi=i,top=max(0,i//6-1))})
m(.8,{}); sec('Movies: down the categories')
for i in range(3,11): m(.13,{'lib':dict(lib,area='cats',li=i)})
m(.8,{'lib':dict(lib,fi=7)}); sec('film page opens and closes')
dt={'t':'The Long Name of a Film Page That Wraps','m':{'q':'CAM','i':'7.4','x':'2026'},'d':'Text of the film. '*24,'c':'Starring Somebody One, Somebody Two','b':[['Resume 1:03:20','play'],['Start Over',''],['My List','plus'],['4K',''],['Not for me','']],'f':0,'ser':1}
eps={'k':'s1','s':'Season 1','sn':1,'sf':0,'n':19,'ei':0,'top':0,'on':False}
m(1.5,{'dt':dt,'eps':eps,'E:0':[['%d.  Episode name %d'%(i+1,i+1),'45m',30 if i==2 else 0] for i in range(19)],'bg':{'u':pics[2],'m':'a'},'v':'dt'}); m(1,{'v':'lib'}); m(1,{'v':'dt'}); sec('film page: buttons')
for i in (1,2,3,4,3,2,1,0): m(.14,{'dt':dict(dt,f=i)})
m(.8,{'dt':dict(dt,f=-1)}); sec('film page: episodes')
for i in range(0,14): m(.14,{'eps':dict(eps,on=True,ei=i,top=max(0,i-5))})
m(.6,{'v':'lib'}); sec('PIN, number, reminder'); m(1,{'pin':{'n':0,'t':'Enter your parental PIN'},'num':{'d':'215','n':'Star Maa HD'},'rem':{'l':'STARTING NOW','t':'India v Australia','c':'Star Sports 1'}})
for i in range(1,5): m(.15,{'pin':{'n':i,'t':'Enter your parental PIN'}})
m(.6,{'pin':None,'num':None,'rem':None}); nav=dict(nav,c=1); sec('Live TV')
lv={'g':['Favourites','All channels']+['Genre %d'%i for i in range(1,25)],'gi':1,'gs':0,'area':'list','k':'all','ci':0,'cs':0,'from':0,'empty':'','i':{'t':'Evening News','tm':'7:00 PM – 8:00 PM','none':0,'p':40,'d':'What happened today.','nt':'Late Film','ntm':'8:00 PM – 10:00 PM','fav':'Red button: add to Favourites'}}
R=[[str(100+i),'Channel name %d'%i,i%3==0,'Programme on now %d'%i,(i*13)%100,i==4] for i in range(60)]
for i in range(0,16): cs=max(0,i-7); fr=max(0,cs-9); m(.8 if i==0 else .13,{'nav':nav,'lv':dict(lv,ci=i,cs=cs,r=R[fr:cs+18],**{'from':fr}),'bg':{'u':'','m':'d'},'v':'live'})
m(.6,{}); sec('Guide'); nav=dict(nav,c=2); T=72000
rng=lambda i:[[T-1800+j*2400+(i%3)*600,T-1800+(j+1)*2400+(i%3)*600,'Programme %d-%d'%(i,j),'7:00 – 7:40 PM',1 if j==1 else 0,0] for j in range(4)]
G=[{'n':str(100+i),'t':'Channel %d'%i,'p':rng(i)} for i in range(40)]
for i in range(0,14): rs=max(0,i-7); fr=max(0,rs-8); m(.8 if i==0 else .14,{'nav':nav,'gd':{'day':'Today','ask':'','start':T,'ri':i,'rs':rs,'from':fr,'fi':1+i%2,'ruler':[[T+k*1800,'%d:00 PM'%(8+k)] for k in range(-1,6)],'r':G[fr:rs+16],'now':T+1500},'v':'guide'})
m(.6,{}); sec('Search'); nav=dict(nav,c=5); sr={'q':'star','area':'kb','ki':0,'foc':-1,'ch':[['215','Star Maa HD'],['216','Star Plus']],'st':'14','rs':0,'k':'star','more':'','hint':[]}
m(1.5,{'nav':nav,'sr':sr,'S:0':[it(i) for i in range(14)],'v':'search'})
for i in (1,2,8,14,15,16,17): m(.13,{'sr':dict(sr,ki=i)})
for i in (0,1,2,3,4,5,6): m(.15,{'sr':dict(sr,area='res',foc=i)})
m(.8,{'v':'dt'}); sec('film starts'); osd={'t':'A film','s':'S1:E1  ·  Its name','f':35,'p':'12:04','l':'−24:10','n':'','k':'▲  audio & subtitles     ◀ ▶  back 10 s / ahead 30 s     0  start over','live':0}
m(1.2,{'v':'play','osd':osd,'toast':'Resumed at 12:04'}); sec('film: jumps')
for i in range(8): m(.3,{'toast':None,'osd':dict(osd,f=35+i*4)})
m(1,{'osd':None,'mg':dict(lv,r=R[:16],n=60,h='OK watch')}); sec('film: channel list')
for i in range(1,12): cs=max(0,i-6); fr=max(0,cs-7); m(.14,{'mg':dict(lv,ci=i,cs=cs,r=R[fr:cs+14],n=60,h='OK watch',**{'from':fr})})
TR=[['h','Audio',0],['','English',1],['','Hindi',0],['','Volume boost: Off',0],['h','Subtitles',0],['','Off',1]]+[['','Language %d'%i,0] for i in range(12)]
m(.8,{'mg':None,'tr':{'r':TR,'i':1}}); sec('film: sound and subtitles')
for i in list(range(1,4))+list(range(5,17)): m(.13,{'tr':{'r':TR,'i':i}})
m(1,{'tr':None}); sec('back to its page'); m(1,{'v':'dt'}); sec('closed'); m(1.5,{'v':''}); sec('end')
open('feed/run.txt','w',encoding='utf-8',newline='\n').write('\n'.join(out)+'\n')
open('feed/run.sh','w',newline='\n').write(r'''cd /tmp/ku; export XDG_RUNTIME_DIR=/run WAYLAND_DISPLAY=infomir-shell MALLOC_ARENA_MAX=2; killall ktv-ui 2>/dev/null; sleep .3
KTV_TRACE=1 ./ktv-ui > log 2>&1 & P=$!; sleep 1; T=$(printf '\t'); N=start; U=http://127.0.0.1:8097; S=0; C=0
( while sleep .1; do cat /sys/class/mpgpu/utilization; done ) > gpu.txt 2>/dev/null & Q=$!
cpu() { awk '{print $14+$15}' /proc/$P/stat; }
C=$(cpu); B=$(cut -d. -f1 /proc/uptime)
while IFS="$T" read -r w j; do case "$j" in
 '#'*) X=$(cpu); echo "$N|$(curl -s $U/stat)|$((X-C))|$(awk '{gsub("%","");s+=$1;n++;if($1>m)m=$1}END{if(n)printf "%d %d",s/n,m}' gpu.txt)|$(awk '/VmRSS/{print $2}' /proc/$P/status)"; C=$X; : > gpu.txt; N=${j#?} ;;
 *) printf %s "$j" | curl -s -o /dev/null --data-binary @- $U/; sleep $w ;; esac; done < run.txt
kill $Q $P; grep -v gap log
''')
if '--make' in sys.argv: sys.exit()
if 'on' == subprocess.run([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','..','tools','stb.py'),'cat /mnt/Userfs/data/glasshome-power'],env=dict(os.environ,MSYS_NO_PATHCONV='1'),capture_output=True,text=True).stdout.strip() and '--anyway' not in sys.argv: sys.exit('the box is on: somebody may be watching')
env=dict(os.environ,MSYS_NO_PATHCONV='1')
r=lambda *a:subprocess.run([PY,STB,*a],env=env,capture_output=True,text=True,encoding='utf-8')
r('killall ktv-ui')
for l,rm in (('../ktv-ui','/tmp/ku/ktv-ui'),('feed/run.txt','/tmp/ku/run.txt'),('feed/run.sh','/tmp/ku/run.sh')):
    if '--keep' not in sys.argv or not rm.endswith('ktv-ui'): print(r('put',l,rm).stderr[-200:],end='')
o=r('chmod +x /tmp/ku/ktv-ui; sh /tmp/ku/run.sh'); tot=[0,0]
for l in o.stdout.splitlines():
    p=l.split('|')
    if len(p)<5: print(l); continue
    try: s=json.loads(p[1])
    except Exception: print(l); continue
    tot[0]+=s['frames']; tot[1]+=s['late']
    print('%-28s frames %4d  late %3d  worst %5.1f ms  cpu/frame %.1f (max %.1f)  proc %3d0ms  gpu avg/max %s  mem %d MB  pics %.1f MB'%(p[0],s['frames'],s['late'],s['worst'],s['cpu'],s['cpu_max'],int(p[2]),p[3],int(p[4])//1024,s['pictures']/1e6))
print('total',tot); print(o.stderr[-300:])
