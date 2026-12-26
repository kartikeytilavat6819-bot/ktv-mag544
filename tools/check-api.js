// api.js send(): retry, give up, timeout, auth, legit null
const fs=require('fs'),assert=require('assert'),vm=require('vm');
let script=[],asked=0,notes=[],timers=[];
class X{get status(){if(this.readyState!=4)throw Error('InvalidStateError');return this.st}open(){this.readyState=1}setRequestHeader(){}abort(){}send(){asked++;const a=script.shift();if(a==='hang')return;this.readyState=4;[this.st,this.responseText]=a;this.onreadystatechange();}} // like the box: no status before the answer
const c={KTV:{portal:''},window:{gSTB:{}},XMLHttpRequest:X,setTimeout:(f,ms)=>{timers.push([ms,f]);return timers.length},clearTimeout:i=>{timers[i-1]=null},console};
vm.createContext(c);vm.runInContext(fs.readFileSync(process.argv[2]||__dirname+'/../home-screen-source/js/api.js','utf8'),c);const api=c.api;api.note=s=>notes.push(s);
function run(sc){script=sc;asked=0;notes=[];timers=[];let got=[];api.load({type:'vod',action:'a'},r=>got.push(r));for(let g=0;g<20;g++){const i=timers.findIndex(t=>t);if(i<0)break;const f=timers[i][1];timers[i]=null;f();}return got;}
const good=[200,'{"js":{"x":1}}'],bad=[0,''],html=[502,'<html>'];
let g=run([good]);assert.equal(g[0].x,1);assert.equal(asked,1);assert.equal(notes.length,0);
g=run([bad,html,good]);assert.equal(g.length,1);assert.equal(g[0].x,1);assert.deepEqual(notes,['a worked on try 3']);assert.equal(api.fails,0);
g=run([bad,bad,bad]);assert.equal(g.length,1);assert.equal(g[0],null);assert.equal(api.fails,1);assert.equal(asked,3);
g=run(['hang',good]);assert.equal(g.length,1);assert.equal(g[0].x,1);assert.equal(asked,2);
g=run(['hang','hang','hang']);assert.deepEqual(g,[null]);assert.equal(asked,3);
g=run([[200,'{"js":false}']]);assert.equal(g[0],false);assert.equal(asked,1);
// Six requests refused at once (token ran out): one sign-in, all six get their answer, nothing counted as failed.
{ let valid='',n=0,q=[]; const c2={KTV:{portal:''},window:{gSTB:new Proxy({hasOwnProperty:()=>false},{get:(o,k)=>k in o?o[k]:()=>''})},setTimeout:(f,ms)=>q.push(f),clearTimeout(){},console,
    XMLHttpRequest:class{open(m,u){this.u=u}setRequestHeader(k,v){if(k=='Authorization')this.t=v.slice(7)}abort(){}send(){const wait=(n%3)+1;let d=()=>{const hs=/handshake/.test(this.u);if(hs)valid='t'+(++n);this.readyState=4;this.status=200;
      this.responseText=hs?JSON.stringify({js:{token:valid}}):this.t!=valid?'Authorization failed.':'{"js":{"status":0}}';this.onreadystatechange()};Q.push([wait,d])}}};
  const Q=[],drain=()=>{for(let g=0;Q.length&&g<500;g++){const x=Q.shift();--x[0]?Q.push(x):x[1]()}};
  vm.createContext(c2);vm.runInContext(fs.readFileSync(process.argv[2]||__dirname+'/../home-screen-source/js/api.js','utf8'),c2);let a=c2.api,got=[];a.login(()=>{});drain();valid='expired';n=1;
  for(let i=0;i<6;i++)a.load({type:'vod',action:'x'},r=>got.push(r));drain();
  assert.equal(got.length,6);assert(got.every(Boolean),JSON.stringify(got));assert.equal(n,2);assert.equal(a.fails,0); }
// A link that isn't there after 2.5 s is asked for again; the newest answer counts.
{ const ans=(l)=>[200,JSON.stringify({js:{cmd:l}})]; const link=(sc,late)=>{script=sc.slice();asked=0;timers=[];let got=[],held=[];const S=X.prototype.send;if(late)X.prototype.send=function(){asked++;held.push(this);};api.link('itv','c','',l=>got.push(l));
    const fire=ms=>{for(let i=0;i<timers.length;i++)if(timers[i]&&timers[i][0]==ms){const f=timers[i][1];timers[i]=null;return f();}};const give=(i,l)=>{const x=held[i];x.readyState=4;[x.st,x.responseText]=ans(l);x.onreadystatechange();};return{got,fire,give,end:()=>{X.prototype.send=S;}};};
  let l=link([ans('a')]);l.fire(2500);assert.deepEqual(l.got,['a']);assert.equal(asked,1);
  l=link(['hang',ans('b')]);assert.deepEqual(l.got,[]);l.fire(2500);assert.deepEqual(l.got,['b']);assert.equal(asked,2);
  l=link([],true);l.fire(2500);l.give(0,'old');assert.deepEqual(l.got,[]);l.give(1,'new');assert.deepEqual(l.got,['new']);l.end();
  l=link([],true);l.fire(2500);l.give(1,'new');l.give(0,'old');assert.deepEqual(l.got,['new']);l.end(); }
console.log('api retry checks passed');
