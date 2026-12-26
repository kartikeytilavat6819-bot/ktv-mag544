// Runs the real app.js + api.js against a fake box, provider and remote: what happens when a stream breaks, ends or is closed.
// node tools/check-player.js [app.js]
const fs = require('fs'), vm = require('vm'), path = require('path');
const SRC = path.join(__dirname, '../home-screen-source/js/'), APP = process.argv[2] || SRC + 'app.js';
let failed = 0;
function check(name, ok, got) { if (!ok) failed++; console.log((ok ? 'ok    ' : 'FAIL  ') + name + (ok ? '' : '   got ' + JSON.stringify(got))); }

function box(opt) {
  opt = opt || {};
  let T = 1.8e12, q = [], id = 0;
  const film = { key: 'v1', id: '1', cat: '15', title: 'Film', kind: 'movie', pos: 3805, len: 8800, t: T, cmd: '/media/file_10.mpg', alts: [], vers: [{ cmd: '/media/file_10.mpg', n: '4K' }, { cmd: '/media/file_11.mpg', n: '1080p' }], ver: '' };
  const show = { key: 'v2', id: '2', cat: '6', title: 'Show', kind: 'series', season: { id: 's1', num: 1, name: 'S1' }, ep: { id: 'e1', num: 1, name: 'One' }, pos: 600, len: 2400, t: T - 1, cmd: '/media/file_20.mpg', alts: [], vers: [{ cmd: '/media/file_20.mpg', n: 'x' }], ver: '' };
  const files = { 'glasshome.json': JSON.stringify({ resume: opt.show ? [show, film] : [film, show], cats: [{ id: '15', title: 'Telugu Movies' }, { id: '6', title: 'Hindi Series' }] }) };
  if (opt.tmdb) files['glasshome-keys.json'] = '{"tmdb":"k"}';
  const pics = [], wants = [];
  const pl = { pos: 0, len: 0, plays: [], stops: 0 };
  const D = class extends Date { constructor(...a) { a.length ? super(...a) : super(T); } static now() { return T; } };
  const later = (f, ms, every) => { q.push({ id: ++id, at: T + (ms || 0), f, every }); return id; };
  const clear = i => { q = q.filter(x => x.id != i); };
  function el() {
    const ctx = new Proxy({}, { get: (o, k) => k in o ? o[k] : () => ({ addColorStop() {} }) });
    const e = { style: {}, className: '', innerHTML: '', textContent: '', kids: [], getContext: () => ctx, addEventListener() {},
      appendChild(c) { if (!e.kids.includes(c)) e.kids.push(c); c.parentNode = e; }, removeChild(c) { e.kids = e.kids.filter(x => x != c); } };
    Object.defineProperty(e, 'firstChild', { get: () => e.kids[0] });
    return e;
  }
  const els = {}, doc = { getElementById: i => els[i] || (els[i] = el()), createElement: el, addEventListener(n, f) { doc.key = f; } };
  const channels = [1, 2, 3].map(n => ({ id: 'c' + n, number: n, name: 'Ch' + n, cmd: 'ch' + n, tv_genre_id: '1', censored: 0 }));
  function reply(u) {
    const p = Object.fromEntries(u.split('?')[1].split('&').map(x => [x.split('=')[0], decodeURIComponent(x.split('=')[1] || '')]));
    if (p.action == 'handshake') return { token: 't' };
    if (p.action == 'get_profile') return { status: 0 };
    if (p.action == 'get_categories') return [{ id: '15', title: 'Telugu Movies' }, { id: '6', title: 'Hindi Series' }];
    if (p.action == 'get_genres') return [{ id: '1', title: 'All' }];
    if (p.action == 'get_all_channels') return { data: channels };
    if (p.action == 'get_epg_info') return { data: {} };
    if (p.action == 'create_link') return { cmd: 'ffmpeg http://s/' + p.cmd + (opt.m3u8 && (p.type == 'itv' || opt.m3u8 == 'film') ? '/index.m3u8?token=x' : ''), error: '' };
    if (p.search == 'Show') return { data: [{ id: '2', name: 'Show', year: '2026', is_series: 1, category_id: '6' }], total_items: 1 };
    if (p.search) return { data: [{ id: 'P' + p.search, name: decodeURIComponent(p.search), year: '2026', is_series: 0, category_id: '15' }], total_items: 1 };
    if (p.movie_id == '2' && p.episode_id != '0') return { data: [{ id: '2' + p.episode_id, is_file: true, name: 'x' }], total_items: 1 };
    if (p.movie_id == '2' && p.season_id == '0') return { data: [{ id: 's1', is_season: true, season_number: 1, season_series: 2, name: 'S1' }], total_items: 1 };
    if (p.movie_id == '2' && p.season_id == 's1') return { data: ['e1', 'e2'].map((e, i) => ({ id: e, is_episode: true, series_number: i + 1, name: e })), total_items: 2, max_page_items: 14 };
    if (opt.posters && p.category == '15') return { data: [1, 2].map(n => ({ id: 'q' + n, name: 'Q' + n, screenshot_uri: '/q' + n + '.jpg' })), total_items: 2, max_page_items: 14 };
    return { data: [], total_items: 0 };
  }
  // A small TMDB: every list holds ten comedies and ten dramas; the provider has whatever is searched for.
  const title = (n, kind) => ({ id: n, title: 'T ' + n, name: 'T ' + n, release_date: '2026-01-01', first_air_date: '2026-01-01', genre_ids: [n % 2 ? 35 : 18], original_language: 'te', vote_average: 7, vote_count: 100, media_type: kind });
  function tmdb(u) {
    const q = decodeURIComponent((/query=([^&]*)/.exec(u) || [])[1] || ''), kind = /\/tv/.test(u) ? 'tv' : 'movie';
    if (/search/.test(u)) return { results: [Object.assign(title(q == 'Film' ? 9001 : 9003, kind), { title: q, name: q })] };
    if (/recommendations/.test(u)) return { results: [1, 2, 3, 4, 5].map(n => title(700 + n, kind)) };
    let h = 0; for (const c of u) h = (h * 31 + c.charCodeAt(0)) % 500;
    return { results: Array.from({ length: 20 }, (_, i) => title(1000 + h * 20 + i, kind)) };
  }
  // ktv-ui: keeps what the page says, like the real one. opt.gx = { boot: '1' } is running; delete boot and it is gone; another boot = started afresh.
  const say = body => { const g = opt.gx; if (!g || !g.boot) return ''; if (g.has != g.boot) { g.has = g.boot; g.m = {}; } const m = JSON.parse(body); g.posts = (g.posts || 0) + (Object.keys(m).length ? 1 : 0); g.last = m; Object.assign(g.m, m); return JSON.stringify({ boot: g.boot, shown: true }); };
  class X { open(m, u) { this.u = u; } setRequestHeader() {} abort() {}
    send(body) {
      if (/:8097\//.test(this.u)) return later(() => { this.readyState = 4; this.responseText = say(body); this.status = this.responseText ? 200 : 0; this.onreadystatechange(); }, 3);
      if (/127\.0\.0\.1\/wait/.test(this.u)) { // ktv-stream phone: answers when there is a new command, or empty after 6 s
        const last = this.u.split('?')[1], end = T + 6000, t = () => files['glasshome-typed'] || '', id = () => (t().trim().split('\n').pop() || '').split(' ')[0];
        const look = () => { if (last !== undefined && id() == last && T < end) return later(look, 20); this.readyState = 4; this.status = 200; this.responseText = t(); this.onreadystatechange(); };
        return later(look, 5);
      }
      if (/8098\/want/.test(this.u)) wants.push(decodeURIComponent(this.u.split('u=')[1]));
      later(() => { this.readyState = 4; const ours = /load\.php/.test(this.u); const down = opt.bad && opt.rnd(100) < opt.bad * 100; this.status = down ? 0 : ours ? 200 : 404; this.responseText = ours && !down ? JSON.stringify({ js: reply(this.u) }) : ''; if (opt.relay && /8098\/(?!want)(\w+)/.test(this.u)) { const k = RegExp.$1; B.relay.push(this.u); this.status = 200; this.responseText = JSON.stringify(k == 'open' ? { id: 7 } : k == 'stat' ? { id: 7, dead: !!opt.dead, got: 1e8, secs: 100, retries: 2 } : {}); if (k == 'renew') opt.dead = false; } if (opt.live && /8099\/(\w+)/.test(this.u)) { B.relay.push(this.u); this.status = 200; const k = RegExp.$1; this.responseText = JSON.stringify(k == 'open' ? { id: ++B.lives } : k == 'stat' ? { id: B.lives, dead: !!opt.dead, got: 1e8, secs: 100, retries: 2 } : {}); if (k == 'renew') opt.dead = false; } if (opt.tmdb && !down && /themoviedb/.test(this.u)) { B.asked++; this.status = 200; this.responseText = JSON.stringify(tmdb(this.u)); } this.onreadystatechange(); }, 50); } }
  const stb = new Proxy({ LoadUserData: f => files[f] || '', SaveUserData: (f, s) => { files[f] = s; }, RDir: () => '', GetVolume: () => 50, Version: () => '1',
    GetPosTime: () => pl.pos, GetMediaLen: () => pl.len, Play: u => { pl.plays.push(u); pl.pos = opt.noPos ? 0 : +(/ position:(\d+)/.exec(u) || [0, 0])[1]; pl.len = 0; }, Stop: () => { pl.stops++; pl.pos = 0; }, SetPosTime: s => { pl.jump = s; later(() => { pl.pos = s; }, 1500); },
    SupportedStandByModes: [1], StandByMode: 1, GetStandByStatus: () => false, GetMute: () => 0 }, { get: (o, k) => k in o ? o[k] : () => '' , set: (o, k, v) => (o[k] = v, true) });
  const c = { gSTB: stb, document: doc, Date: D, setTimeout: (f, ms) => later(f, ms), setInterval: (f, ms) => later(f, ms, ms), clearTimeout: clear, clearInterval: clear, XMLHttpRequest: X, Image: class { set src(v) { pics.push(v); const f = opt.noPics && /8098/.test(v) ? 'onerror' : 'onload'; later(() => this[f] && this[f](), 10); } }, WALLPAPERS: [{ file: 'nature-01.jpg', title: 'Lake', author: 'Someone' }], console: { log() {} }, location: { reload() {}, pathname: '/mnt/K%20TV/index.html' } };
  c.window = c; c.KTV = { portal: 'http://portal.example', tv: '' }; vm.createContext(c);
  for (const f of [SRC + 'api.js', APP]) vm.runInContext(fs.readFileSync(f, 'utf8'), c, { filename: f });
  const B = {
    pl, els, files, pics, wants, gx: opt.gx, asked: 0, lives: 0, relay: [],
    run(ms) { const end = T + ms; for (;;) { const n = q.filter(x => x.at <= end).sort((a, b) => a.at - b.at || a.id - b.id)[0]; if (!n) break; T = Math.max(T, n.at); if (n.every) n.at = T + n.every; else clear(n.id); n.f(); } T = end; },
    key(k) { doc.key({ keyCode: k, preventDefault() {} }); B.run(50); },
    raw(k) { doc.key({ keyCode: k, preventDefault() {} }); }, // no time passes
    ev(n) { c.stbEvent.onEvent(n); },
    start(len) { pl.len = len; B.ev(4); B.run(3000); }, // the player opened the stream; any jump to your place lands
    watch(to) { pl.pos = to - 2; B.run(1000); pl.pos = to; B.run(1000); },
    cut() { pl.pos = 0; B.ev(1); }, // break or end of the stream
    get rec() { return n => JSON.parse(files['glasshome.json']).resume.find(r => r.id == n); },
    get playing() { return opt.gx && opt.gx.on !== false && opt.gx.boot ? opt.gx.m.v === 'play' && els.ss.className != 'on' : els.ui.className == 'hidden'; }, get toast() { return els.toast.textContent; }
  };
  B.run(8000);
  return B;
}
const OK = 13, BACK = 8, UP = 38, RIGHT = 39, N2 = 50;
let b, n;

b = box(); b.key(OK); b.run(1000); n = b.pl.plays.length;
b.pl.len = 8800; b.ev(4); b.run(600); b.key(BACK);
check('closing a film before the jump to your place lands keeps the place', b.rec(1).pos == 3805, b.rec(1));

for (const noPos of [false, true]) {
  b = box({ noPos }); b.key(OK); b.run(1000); b.start(8800);
  check('resume lands at your place' + (noPos ? ', also when the player ignores position:' : ''), Math.abs(b.pl.pos - 3805) < 5 && (b.pl.jump > 0) == noPos, [b.pl.pos, b.pl.jump]);
}
b = box(); b.key(OK); b.run(1000); b.start(8800); b.watch(4000); n = b.pl.plays.length; b.cut(); b.run(3000);
check('film cut off in the middle: still in Continue Watching at the same spot', b.rec(1) && Math.abs(b.rec(1).pos - 4000) < 20, b.rec(1));
check('film cut off in the middle: opens again', b.playing && b.pl.plays.length == n + 1, [b.playing, b.pl.plays.length - n]);
b.start(8800); check('... and jumps to where it stopped', Math.abs(b.pl.pos - 4000) < 5, b.pl.pos);

b = box(); b.key(OK); b.run(1000); b.start(8800); b.watch(4000);
for (let i = 0; i < 12 && b.playing; i++) { b.cut(); b.run(9000); if (b.playing) b.start(8800); }
check('film that keeps breaking at one spot: gives up, place saved', !b.playing && b.rec(1) && Math.abs(b.rec(1).pos - 4000) < 20, [b.playing, b.rec(1) && b.rec(1).pos]);

b = box(); b.key(OK); b.run(1000); b.start(8800); b.watch(4000); n = b.pl.plays.length; b.cut(); b.key(BACK); b.run(20000);
check('Back while reconnecting: stays closed', !b.playing && b.pl.plays.length == n, [b.playing, b.pl.plays.length - n]);

b = box(); b.key(OK); b.run(1000); b.start(8800); b.watch(8790); b.cut(); b.run(3000);
check('film really over: leaves Continue Watching', !b.playing && !b.rec(1), [b.playing, b.rec(1)]);

b = box({ show: true }); b.key(OK); b.run(1000); b.start(2400); b.watch(900); b.cut(); b.run(3000);
check('episode cut off: not marked finished, no Up Next', b.playing && b.els.upnext.className != 'on' && Math.abs(b.rec(2).pos - 900) < 20 && b.rec(2).ep.id == 'e1', [b.els.upnext.className, b.rec(2).pos]);

b = box({ show: true }); b.key(OK); b.run(1000); b.start(2400); b.watch(2395); b.cut(); b.run(1000);
check('episode over: Up Next shows', b.els.upnext.className == 'on', b.els.upnext.className);
b.key(BACK); check('Back on Up Next: episode stays finished', b.rec(2).pos > 2300, b.rec(2).pos);

b = box({ show: true }); b.key(OK); b.run(1000); b.start(2400); b.watch(2395); b.cut(); b.run(1000); b.key(OK); b.run(3000); b.start(2400);
check('OK on Up Next: next episode plays', b.playing && b.rec(2).ep.id == 'e2', b.rec(2).ep);

b = box(); b.key(N2); b.run(3000); b.start(0); n = b.pl.plays.length; b.cut(); b.run(3000);
check('channel hiccup: stays on the channel and reconnects', b.playing && b.pl.plays.length == n + 1 && /ch2/.test(b.pl.plays[n]), [b.playing, b.pl.plays.slice(n)]);
b.start(0); b.run(120000); n = b.pl.plays.length; b.cut(); b.key(UP); b.run(8000);
check('changing channel while reconnecting: only the new channel opens', b.pl.plays.slice(n).every(u => /ch3/.test(u)) && b.playing, b.pl.plays.slice(n));

b = box(); b.key(N2); b.run(3000); b.start(0); for (let i = 0; i < 12 && b.playing; i++) { b.ev(5); b.run(9000); }
check('dead channel: gives up with a message', !b.playing, b.playing);
b = box(); b.key(N2); b.run(3000); n = b.pl.plays.length; b.ev(5); b.run(5000); b.ev(5); b.run(5000);
check('channel that never opens: one more try, then the message', !b.playing && b.pl.plays.length == n + 1, [b.playing, b.pl.plays.length - n]);

b = box({ tmdb: true }); b.run(3 * 60e3);
let ts = JSON.parse(b.files['glasshome-taste.json'] || '{"items":[]}'), asked = b.asked;
check('Made for You: fills from what was watched, each with a reason', ts.items.length == 20 && ts.items.every(x => x.why) && ts.items.filter(x => /^Because you watched/.test(x.why)).length <= 4, [ts.items.length, ts.items[0]]);
for (let i = 0; i < 9; i++) { b.key(122); b.run(20e3); }
check('... and does not ask again all day', b.asked == asked, b.asked - asked);
b = box({ tmdb: true }); b.key(OK); b.run(1000); b.start(8800); n = b.asked; b.run(120e3);
check('... and waits while a film plays', b.asked - n <= 1, b.asked - n);
b = box({ tmdb: true }); b.run(3 * 60e3); b.key(40); for (let i = 0; i < 9 && !/^(Because|You often)/.test(b.els['bb-prog'].innerHTML); i++) { b.key(40); b.run(400); }
const why = b.els['bb-prog'].innerHTML; b.key(OK); b.run(500); b.key(RIGHT); b.key(RIGHT);
const no = /Not for me/.test(b.els['dt-btns'].innerHTML); b.key(OK); b.run(500);
check('Not for me: on the page of a pick, and remembered', /^(Because|You often)/.test(why) && no && JSON.parse(b.files['glasshome.json']).no.length == 1, [why, no]);

b = box(); b.key(N2); b.run(3000); b.raw(UP); b.raw(UP); b.run(3000);
check('two quick channel presses: two channels on', /ch1/.test(b.pl.plays[b.pl.plays.length - 1]), b.pl.plays);
b = box({ noPos: true }); b.key(OK); b.run(1000); b.key(37); b.start(8800);
check('Left before the jump to your place lands: 10 s back from there, not 0:00', Math.abs(b.pl.pos - 3795) < 5, b.pl.pos);
b = box({ show: true }); b.key(OK); b.run(1000); b.start(2400); b.watch(2390); n = b.pl.plays.length; b.pl.pos = 0; b.run(20000); b.ev(1); b.run(3000);
check('the player says 0:00 before it reports the end: Up Next, not the same episode again', b.els.upnext.className == 'on' && b.pl.plays.length == n, [b.els.upnext.className, b.pl.plays.slice(n)]);
b = box({ show: true }); b.key(OK); b.run(1000); b.start(2400); b.watch(2395); n = b.pl.plays.length; b.raw(0); b.ev(1); b.ev(1); b.run(3000);
check('end reported twice: Up Next, not the same episode again', b.els.upnext.className == 'on' && b.pl.plays.length == n, [b.els.upnext.className, b.pl.plays.slice(n)]);
b = box(); b.key(OK); b.run(1000); b.start(0); b.ev(1); b.run(3000);
check('film of unknown length stops: stays in Continue Watching', !!b.rec(1), b.rec(1));
b = box(); b.key(OK); b.run(1000); b.start(8800); b.watch(4000); b.key(OK); b.run(1000); n = b.files['glasshome.json']; b.pl.pos = 4001; b.run(60000);
check('paused: nothing is written', b.files['glasshome.json'] == n && b.playing);

b = box(); b.key(OK); b.run(1000); b.start(8800); b.watch(4000);
b.files['glasshome-typed'] = '1-1 item%3Aconstructor\n1-2 ch%3Aconstructor\n'; b.run(3000);
check('phone: an unknown title or channel changes nothing', b.playing && b.pl.stops == 0, [b.playing, b.pl.stops]);
n = 'తెలుగు'.repeat(5); b.files['glasshome-typed'] += '1-3 ' + encodeURIComponent('q:' + n).slice(0, 400) + '\n'; b.run(3000);
check('phone: a 30-letter Telugu search arrives', b.els['sr-q'] ? b.els['sr-q'].innerHTML.includes(n) || b.els['sr-q'].textContent.includes(n) : JSON.stringify(Object.values(b.els).map(e => e.innerHTML + e.textContent)).includes(n), 0);

b = box(); b.key(OK); b.run(1000); b.start(8800); b.pl.pos = 4000; n = 0; { const s = b.pl; let j; Object.defineProperty(s, 'jump', { get: () => j, set: v => { j = v; n++; } }); }
for (let i = 0; i < 5; i++) { b.raw(RIGHT); b.run(100); } b.run(3000); check('five quick presses: 2:30 ahead, in two jumps', Math.abs(b.pl.pos - 4150) < 5 && n == 2, [b.pl.pos, n]);
b.raw(RIGHT); b.run(600); b.raw(RIGHT); b.run(600); b.raw(37); b.run(3000); check('... presses while a jump still lands count too', Math.abs(b.pl.pos - 4200) < 5, b.pl.pos);
b.pl.pos += 7; b.run(7000); b.raw(RIGHT); b.run(3000); check('... and later ones from where it plays', Math.abs(b.pl.pos - 4237) < 6, b.pl.pos);
b.raw(RIGHT); b.run(50); b.raw(RIGHT); b.raw(BACK); n = 0; b.run(3000); check('... closing the film cancels a waiting jump', n == 0 && Math.abs(b.rec(1).pos - 4297) < 8, [n, b.rec(1).pos]);

const last = () => b.pl.plays[b.pl.plays.length - 1];
b = box({ relay: true }); b.key(OK); b.run(1000); b.start(8800);
check('film goes through the helper, at your place', /^ffmpeg http:\/\/127\.0\.0\.1:8098\/7\.mpg position:3805$/.test(last()) && b.relay[0].endsWith('open?u=http%3A%2F%2Fs%2F%2Fmedia%2Ffile_10.mpg'), [last(), b.relay[0]]);
for (let i = 0; i < 90; i++) { b.pl.pos += (i > 40 && i < 50) ? 0 : 1; b.run(1000); } b.key(BACK); b.run(500);
check('... one line about it in the log, and the helper lets go', /watched 2 min of ."Film." from s: opened in [\d.]+ s, stood still 1 times, (9|10) s; helper 8 Mbps/.test(b.files['glasshome-events.json']) && b.relay.some(u => /close\/7$/.test(u)), [b.files['glasshome-events.json'].slice(-300)]);
b = box({ relay: true }); b.key(39); b.key(37); b.run(3000); n = b.relay.filter(u => /open/.test(u)).length; b.key(OK); b.run(20);
check('Continue Watching gets the film ready first: Play starts it at once, without asking again', n == 1 && b.pl.plays.length == 1 && b.relay.filter(u => /open/.test(u)).length == 1 && / position:3805$/.test(last()), [n, b.pl.plays]);
const page = () => { b.files['glasshome-typed'] = '1 q%3AShow\n'; b.run(4000); b.files['glasshome-typed'] += '2 item%3A2\n'; b.run(6000); b.key(RIGHT); b.key(RIGHT); b.key(RIGHT); b.key(RIGHT); }; // the show's page, in its episode list
const opens = () => b.relay.filter(u => /open/.test(u));
b = box({ show: true, relay: true }); b.key(OK); b.run(1000); b.start(2400); b.watch(2395); b.cut(); b.run(1000); b.key(BACK); b.run(6e5); b.key(RIGHT); b.key(RIGHT); b.key(37); b.key(37); b.run(5000); n = b.pl.plays.length; let was = opens().length; b.key(OK); b.run(20);
check('next episode in Continue Watching is got ready too: starts at once', b.rec(2).ep.id == 'e2' && b.pl.plays.length == n + 1 && opens().length == was && /file_2e2/.test(opens()[was - 1]), [b.rec(2).ep, b.pl.plays.slice(n), opens().slice(-2)]);
b = box({ show: true, relay: true }); page(); b.key(40); b.run(4000); n = opens().length; b.key(OK); b.run(20);
check('episode picked from the list: ready before OK, one link only', b.pl.plays.length == 1 && opens().length == n && /file_2e2/.test(opens()[n - 1]), [b.pl.plays, opens()]);
b = box({ show: true, relay: true }); page(); b.key(40); b.run(640); n = opens().length; b.key(OK); b.run(6000);
check('... and OK pressed before it is ready still asks for one link only', b.pl.plays.length == 1 && opens().length == n + 1, [b.pl.plays, opens().slice(n)]);
b = box({ relay: true }); b.key(OK); b.run(1000); b.start(8800); for (let i = 0; i < 90; i++) { b.pl.pos++; b.run(1000); }
b.files['glasshome-typed'] = '1 hi\n2 ch%3Ac2\n'; b.run(3000);
check('phone: from a film to a channel, the film is closed properly', /ch2/.test(last()) && /close\/7$/.test(b.relay[b.relay.length - 1]) && /watched/.test(b.files['glasshome-events.json']), [last(), b.relay.slice(-1)]);
let ro = { relay: true }; b = box(ro); b.key(OK); b.run(1000); b.start(8800); n = b.pl.plays.length; ro.dead = true; b.pl.pos = 3900; b.run(8000);
check('link expires in a long film: a new one is handed over, the film goes on', b.playing && b.relay.some(u => /renew/.test(u)) && b.pl.plays.length == n, [b.playing, b.relay.slice(-3)]);
b = box({ relay: true }); b.key(OK); b.run(1000); b.ev(5); b.run(1000);
check('helper cannot open a film: the player gets the link itself', b.playing && /^ffmpeg http:\/\/s\//.test(last()), last());

// Random remote keys mixed with stream events and failing requests: nothing may crash, and what's on screen must match the player.
(function fuzz() {
  let seed = 7, crash = '', wrong = '', plays = 0, odd = ''; const rnd = n => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
  const keys = [37, 38, 39, 40, 40, 39, 13, 13, 13, 8, 27, 122, 33, 34, 121, 119, 112, 9, 1009, 2082, 2083, 2066, 2070, 2089, 107, 109, 48, 49, 50, 51];
  for (let r = 0; r < +(process.env.ROUNDS || 20) && !crash; r++) {
    const b = box({ show: r % 2, bad: r % 3 ? 0.15 : 0, rnd, tmdb: r % 4 > 1, relay: r % 5 > 1, gx: r % 2 ? { boot: '1' } : null }), g = b.gx, log = [];
    try {
      for (let i = 0; i < 1500; i++) {
        const x = rnd(20);
        if (x < 15) { const k = keys[rnd(keys.length)]; log.push(k); b.key(k); } else if (x == 15) { log.push('cut'); b.cut(); } else if (x == 16) { log.push('ev5'); b.ev(5); }
        else if (x == 17) { log.push('start'); if (b.pl.plays.length) b.start(rnd(2) ? 2400 : 0); } else { log.push('wait'); b.run(rnd(9000)); }
        if (g && rnd(60) == 0) { log.push('engine ' + (g.boot ? 'dies' : 'starts')); g.boot = g.boot ? '' : 'b' + i; }
        if (rnd(8) == 0 && b.pl.len) b.pl.pos = rnd(2400);
      }
      if (g) { // what the engine was told must fit together: every row there, the focus on a poster that exists
        if (!g.boot) g.boot = 'end'; b.run(3000); b.key(122); b.run(9000); const m = g.m, len = k => { let n = 0; for (let i = 0; m[k + ':' + i]; i += 20) n += m[k + ':' + i].length; return n; };
        if (['osd', 'sk', 'un', 'mg', 'tr', 'num', 'pin'].some(k => m[k])) odd = odd || 'a panel left behind: ' + JSON.stringify(m).slice(0, 300) + ' after ' + log.slice(-12);
        if (m.v != 'home' || m.rows.length != b.els.rows.kids[0].kids.length || m.rows.some(x => !m[x.k + ':0']) || m.rows.length && (m.f.r >= m.rows.length || (m.f.x[m.rows[m.f.r].k] || [])[0] >= Math.max(1, len(m.rows[m.f.r].k)))) odd = odd || JSON.stringify([m.v, m.rows, m.f]) + ' after ' + log.slice(-12);
      }
      b.key(122); b.run(200000); // Home, then leave it alone: nothing may start playing by itself
      if (b.playing && !wrong) wrong = 'round ' + r + ': playing after Home; ' + log.slice(-12);
      plays += b.pl.plays.length;
    } catch (e) { crash = String(e.stack).split('\n').slice(0, 4).join(' | ') + ' after ' + log.slice(-12); }
  }
  check('random keys, stream breaks and failed requests: no crash (' + plays + ' plays)', !crash, crash);
  check('... and nothing starts by itself after Home', !wrong, wrong);
  check('... and the graphics program always knows a screen that fits together, however often it dies', !odd, odd);
})();

const PICS = 'http%3A%2F%2Fportal.example%2Fq1.jpg', art = b => JSON.stringify(b.els.rows.kids.map(s => s.kids.map(r => (r.kids[1] || { kids: [] }).kids.map(c => c.style.backgroundImage))));
b = box({ posters: true });
check('posters come through the helper', art(b).includes('8098/img?u=' + PICS) && !art(b).includes('portal.example/q1'), art(b));
check('... and a new row is asked for ahead, once', b.wants.length == 1 && b.wants[0] == 'http://portal.example/q1.jpg\nhttp://portal.example/q2.jpg', b.wants);
b = box({ posters: true, noPics: true });
check('... without the helper the server is asked directly', art(b).includes('http://portal.example/q1.jpg') && !art(b).includes('8098'), art(b));
b = box(); b.files['glasshome-typed'] = '5 ch%3Ac2\n'; b.run(120);
check('phone: a press is carried out at once', /channel|ch2/i.test(b.els['osd-title'].textContent + b.pl.plays.join()) || b.playing, [b.playing, b.pl.plays]);
b = box({ posters: true }); b.key(OK); b.run(1000); b.start(8800); b.watch(4000);
b.files['glasshome-typed'] = '7 lib%3A15%3A0%3A1%3A\n8 lib%3A15%26x%3D1%3A0%3A1%3A\n9 lib%3A*%3A0%3A1%3AFilm\n'; b.run(3000); n = JSON.parse(b.files['glasshome-phone.json'] || '{}');
check('phone: browsing and searching leave the film alone', b.playing && b.pl.stops == 0 && Object.keys(n.libs || {}).join() == '15:0:1:,*:0:1:Film' && n.libs['15:0:1:'].items.length == 2 && n.libs['*:0:1:Film'].items[0].t == 'Film', n.libs);
check('phone: movie and series categories, kept apart', JSON.stringify(n.cats) == '{"m":[["15","Telugu Movies"]],"s":[["6","Hindi Series"]],"l":[["1","All"]]}', n.cats);
b.files['glasshome-typed'] += '10 item%3Aq2\n'; b.run(1500); n = JSON.parse(b.files['glasshome-phone.json']);
check('phone: a title from such a list opens', n.dt && n.dt.id == 'q2' && !n.play, [n.dt, n.play]);

// The screens drawn by ktv-ui
let g = { boot: '1' }; b = box({ gx: g }); const cards = b => b.els.rows.kids.reduce((n, s) => n + s.kids.reduce((n, r) => n + (r.kids[1] ? r.kids[1].kids.length : 0), 0), 0);
check('graphics program: Home with its rows and titles', g.m.v == 'home' && g.m.rows[0].k == 'cw' && g.m['cw:0'].length == 2 && g.m['cw:0'][0][1] == 'Film' && Math.round(g.m['cw:0'][0][2]) == 43 && g.m.nav.t.length > 4, [g.m.v, g.m.rows, g.m['cw:0']]);
check('... and the browser draws nothing meanwhile', b.els.ui.className == 'hidden' && !cards(b), [b.els.ui.className, cards(b)]);
n = g.posts; b.raw(RIGHT); b.run(20); check('... one key is one small message, sent at once', g.posts == n + 1 && g.m.f.x.cw[0] == 1 && JSON.stringify(g.last).length < 200, [g.posts - n, g.last]);
b.run(300); check('... and the title follows', g.m.bb.t == 'Show' && /S1 E1/.test(g.m.bb.s) && g.m.bb.m, g.m.bb);
b.key(OK); b.run(1500); check('... a film: only the panels, over it', b.pl.plays.length == 1 && g.m.v == 'play', g.m.v); b.start(2400);
const panels = b => ['osd', 'skip', 'upnext', 'mg', 'tracks', 'toast', 'remind', 'num', 'pin'].filter(k => (b.els[k] || {}).className); b.run(9000); check('... none of them while the film just plays', !g.m.osd && !g.m.tr && !panels(b).length, [g.m.osd, g.m.tr, panels(b)]);
b.key(OK); b.run(50); check('... pause shows how far it is', g.m.osd && g.m.osd.t && g.m.osd.n == 'Paused' && !panels(b).length, [g.m.osd, panels(b)]); b.key(OK); b.run(9000); check('... and it goes away by itself', !g.m.osd, g.m.osd);
b.key(UP); b.run(50); check('... audio and subtitles', g.m.tr && g.m.tr.r.length > 3 && g.m.tr.r[0][0] == 'h' && !panels(b).length, [g.m.tr, panels(b)]);
g.boot = ''; b.run(4000); check('... the program gone: the browser shows the same panel', b.els.tracks.className == 'on', b.els.tracks.className); g.boot = '1b'; b.run(3000); check('... and gives it back', b.els.tracks.className == '' && g.m.v == 'play' && g.m.tr, [b.els.tracks.className, g.m.v, g.m.tr]);
b.key(BACK); b.run(300); check('... closed', !g.m.tr && g.m.v == 'play', [g.m.tr, g.m.v]); b.key(BACK); b.run(500); b.key(BACK); b.run(500); check('... and it is back after the film', g.m.v == 'home' || g.m.v == 'dt', g.m.v);
b.key(122); b.run(500); g.boot = '2'; b.run(2500); check('... started afresh, it gets everything again', g.m.v == 'home' && g.m.rows && g.m['cw:0'] && g.m.nav && g.m.f && g.m.clk, Object.keys(g.m));
g.boot = ''; b.run(4000); check('... gone: the browser draws by itself, on the same spot', b.els.ui.className == '' && cards(b) > 1, [b.els.ui.className, cards(b)]);
b.key(RIGHT); b.run(500); check('... and the remote works there', /Show|Film/.test(b.els['bb-title'].textContent), b.els['bb-title'].textContent);
g.boot = '3'; b.run(3000); check('... back again: it takes over', b.els.ui.className == 'hidden' && g.m.v == 'home' && g.m['cw:0'], [b.els.ui.className, g.m.v]);
b.run(320000); check('... the screensaver: a photo, its name', !b.els.ss.className && g.m.v == 'ss' && g.m.ss.u == '/mnt/K TV/wallpapers/nature-01.jpg' && /Lake.*Someone/.test(g.m.ss.c), [b.els.ss.className, g.m.v, g.m.ss]);
g.boot = ''; b.run(4000); check('... the program gone meanwhile: the browser shows it', b.els.ss.className == 'on', b.els.ss.className); g.boot = '4'; b.run(3000); check('... and gives it back', !b.els.ss.className && g.m.v == 'ss' && g.m.ss.u, [b.els.ss.className, g.m.v]); b.key(RIGHT); b.run(300); check('... and back after it', g.m.v == 'home', g.m.v);
for (const [t, v] of [[1, 'live'], [2, 'guide'], [3, 'lib'], [4, 'lib'], [5, 'search']]) { b.key(122); b.run(200); b.key(UP); b.run(100); for (let i = 0; i < t; i++) b.key(RIGHT); b.key(OK); b.run(1500); check('... tab ' + t + ' shows ' + v, g.m.v == v && g.m[{ live: 'lv', guide: 'gd', lib: 'lib', search: 'sr' }[v]], g.m.v); b.key(40); b.key(40); b.key(RIGHT); b.run(300); }

for (const live of [true, false]) {
  b = box({ live, m3u8: true }); b.key(N2); b.run(4000); b.start(0); const via = i => live ? 'ffmpeg http://127.0.0.1:8099/' + i + '.m3u8' : 'ffmpeg http://s/ch2/index.m3u8?token=x';
  check('channel ' + (live ? 'goes through the channel helper' : 'without the helper: the link itself'), last() == via(1), b.pl.plays);
  b.run(5000); b.cut(); b.run(2500); check('... breaks once: opens again the same way', last() == via(2) && b.pl.plays.length == 2, b.pl.plays);
  b.cut(); b.run(4000); check('... breaks again: the link itself', /^ffmpeg http:\/\/s\/ch2/.test(last()) && b.pl.plays.length == 3, b.pl.plays);
  b.start(0); b.raw(UP); b.raw(UP); b.run(2000); check('... two quick zaps: only the last channel is opened', b.pl.plays.length == 4 && /ch1/.test(live ? decodeURIComponent(b.relay.filter(u => /open/.test(u)).pop()) : last()), [b.pl.plays, b.relay.slice(-3)]);
}

// Films that come as a list of pieces go through the channel helper too, with their place, a new link when the old one runs out, and a goodbye.
{ const o = { live: true, relay: true, m3u8: 'film' }; b = box(o); b.key(OK); b.run(1000); const to = b.lives; b.start(8800);
  check('film in pieces goes through the channel helper, at your place', last() == 'ffmpeg http://127.0.0.1:8099/' + to + '.m3u8 position:3805' && b.relay.some(u => /8099\/open\/3805\?u=/.test(u)) && !b.relay.some(u => /8098\/open/.test(u)), [last(), b.relay]);
  o.dead = true; b.pl.pos = 3900; b.run(8000); check('... its link runs out: a new one is handed over', b.relay.some(u => /8099\/renew\?u=/.test(u)) && b.playing, b.relay.slice(-3));
  b.key(BACK); b.run(500); check('... and it lets go afterwards', b.relay.some(u => u.endsWith('8099/close/' + to)), b.relay.slice(-3));
  b = box({ live: true, relay: true, m3u8: 'film' }); b.key(OK); b.run(1000); b.ev(5); b.run(1000); check('... it can\'t open it: the player gets the link itself', b.playing && /^ffmpeg http:\/\/s\//.test(last()), last()); }

const helper = b => b.relay.filter(u => /8099\/(open|close)/.test(u)).map(u => /open/.test(u) ? 'open' : 'close').join();
b = box({ live: true, m3u8: true }); b.key(N2); b.run(4000); b.start(0); b.run(3000); b.key(BACK); b.run(300); b.key(BACK); b.run(2000); check('leaving a channel tells the helper', /open.*close$/.test(helper(b)), helper(b));
b = box({ live: true, m3u8: true }); b.key(122); b.run(200); b.key(UP); b.run(100); b.key(RIGHT); b.key(OK); b.run(2500); n = b.pl.plays.length; check('preview goes through the channel helper', n == 1 && /8099/.test(last()), b.pl.plays);
b.ev(5); b.run(1000); check('... it doesn\'t open: once more, the link itself', b.pl.plays.length == 2 && /^ffmpeg http:\/\/s\//.test(last()), b.pl.plays); b.ev(5); b.run(3000); check('... that fails too: it stops trying', b.pl.plays.length == 2, b.pl.plays);

console.log(failed ? failed + ' FAILED' : 'all player checks passed'); process.exit(failed ? 1 : 0);
