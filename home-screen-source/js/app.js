// K TV: dark streaming home for the MAG544 (1920 x 1080 UI, scaled 2x to 4K by the box).
// Tabs: Home, Live TV, Guide, Movies, Series, Search. Continue Watching, channel numbers, screensaver.
// ES5 only (QtWebKit 538). Poster rows are built once; moving focus only toggles classes and transforms.
(function () {
  var stb = window.gSTB;
  var HOST = KTV.portal; // js/config.js; no link to the provider's classic portal: it has no way back to this page
  var STORE = 'glasshome.json', CH_STORE = 'glasshome-ch.json'; // gSTB.SaveUserData -> /mnt/Userfs/data/
  var SERIES_RE = /series|show/i; // "Anime English" is animated films, "Anime Series" is shows
  var IDLE_MS = 5 * 60 * 1000;
  var K = { OK: 13, BACK: 8, EXIT: 27, MENU: 122, UP: 38, DOWN: 40, LEFT: 37, RIGHT: 39, CH_UP: 9, CH_DOWN: 1009,
    PG_UP: 33, PG_DOWN: 34, PLAY: 2082, STOP: 2083, REW: 2066, FFWD: 2070, INFO: 2089, POWER: 2085,
    VOL_UP: 107, VOL_DOWN: 109, MUTE: 2192, TV: 121, EPG: 119, RED: 112, NUM0: 48 };
  var ICON = {
    play: '<svg width="26" height="26" viewBox="0 0 24 24"><path fill="currentColor" d="M7 4.5v15a1 1 0 0 0 1.5.86l12.5-7.5a1 1 0 0 0 0-1.72L8.5 3.64A1 1 0 0 0 7 4.5z"/></svg>',
    search: '<svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.6" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><line x1="16.5" y1="16.5" x2="21" y2="21"/></svg>',
    moon: '<svg width="26" height="26" viewBox="0 0 24 24"><path fill="currentColor" d="M20.5 14.6A8.5 8.5 0 0 1 9.4 3.5a8.5 8.5 0 1 0 11.1 11.1z"/></svg>',
    plus: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>',
    check: '<svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round"><polyline points="4.5 12.5 9.5 17.5 19.5 6.5"/></svg>'
  };

  // ---------- small helpers ----------
  function $(id) { return document.getElementById(id); }
  function div(cls) { var d = document.createElement('div'); d.className = cls; return d; }
  function esc(s) { return String(s == null ? '' : s).replace(/[&<>"]/g, function (c) { return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]; }); }
  function trim(s) { return String(s == null ? '' : s).replace(/^\s+|\s+$/g, ''); }
  function pic(u) { return !u ? '' : u.charAt(0) == '/' ? HOST + u : u; }
  function pad(n) { return (n < 10 ? '0' : '') + n; }
  function fmt(sec) {
    sec = Math.max(0, Math.floor(sec || 0));
    var h = Math.floor(sec / 3600), m = Math.floor(sec % 3600 / 60);
    return (h ? h + ':' + pad(m) : m) + ':' + pad(sec % 60);
  }
  function clock(d) { var h = d.getHours(); return ((h % 12) || 12) + ':' + pad(d.getMinutes()) + (h < 12 ? ' AM' : ' PM'); }
  function hm(ts) { return clock(new Date(ts * 1000)); }
  // Provider names: "TV-SHOWS (HINDI)" -> "TV-Shows (Hindi)"; mixed-case names are left alone.
  function nice(s) {
    s = trim(s);
    if (/[a-z]/.test(s) && /[A-Z]/.test(s)) return s; // only ALL CAPS or all lower case get fixed
    return s.toLowerCase().replace(/(^|[\s(\/&-])([a-z])/g, function (m, a, b) { return a + b.toUpperCase(); })
      .replace(/\b(Tv|Hd|Uhd|Fhd|Uk|Usa|Us|Ipl|Wwe|Ufc|Nba|Nfl|Bbc|Ptc|Psl|Bpl|Cpl|T20|Odi)\b/g, function (w) { return w.toUpperCase(); });
  }
  // "Tum Mere Ho (Cam)" -> "Tum Mere Ho": the CAM badge already says it.
  function dispTitle(s) { return trim(String(s == null ? '' : s).replace(/\s*[\(\[]\s*(hd[\s-]?)?(cam|camrip|ts|telesync)\s*[\)\]]/ig, '')); }
  function clamp(v, a, b) { return Math.max(a, Math.min(b, v)); }
  function now() { return Date.now() / 1000; }
  function readJSON(f) { try { return JSON.parse(stb.LoadUserData(f) || 'null'); } catch (e) { return null; } }
  function writeJSON(f, o) { stb.SaveUserData(f, JSON.stringify(o)); }
  function getJSON(url, cb, body, text) { // outside services (AniList, AniSkip): cb(json or null, http status); body = POST it as JSON; text = plain text
    var x = new XMLHttpRequest(), done = false;
    function end(r, st) { if (!done) { done = true; cb(r, st); } }
    x.open(body ? 'POST' : 'GET', url, true);
    if (body) x.setRequestHeader('Content-Type', 'application/json');
    x.onreadystatechange = function () { if (x.readyState == 4) { var r = null; try { r = text ? x.responseText : JSON.parse(x.responseText); } catch (e) {} end(x.status == 200 ? r : null, x.status); } };
    setTimeout(function () { try { x.abort(); } catch (e) {} end(null, 0); }, 8000);
    x.send(body ? JSON.stringify(body) : null);
  }
  // ---------- the screens, drawn by the graphics chip ----------
  // ktv-ui (our program on this box) draws and animates every screen; this page only tells it what changed, as named parts.
  // When it doesn't answer, the page draws itself as before, and asks again every 2 s.
  var GX = { on: false, boot: '', all: {}, dirty: {}, busy: false, timer: 0, lib: null, vod: null, eps: null, n: 0 };
  var GXV = { home: 'home', movies: 'lib', series: 'lib', detail: 'dt', live: 'live', guide: 'guide', search: 'search', player: 'play' }; // play = only the panels, over the film; ss = the screensaver
  function gx(k, o) {
    if (!GX.on) return;
    var j = JSON.stringify(o);
    if (GX.all[k] === j) return;
    GX.all[k] = j; GX.dirty[k] = 1;
    if (!GX.timer) GX.timer = setTimeout(gxSend, 0); // everything one key changes goes in one message
  }
  function gxList(k, n, f, from) { // a list in pieces of 20, so only the pieces that changed are sent; a shorter piece is the end
    var i = from ? from - from % 20 : 0, l, j;
    for (; i <= n; i += 20) { for (l = [], j = i; j < Math.min(n, i + 20); j++) l.push(f(j)); gx(k + ':' + i, l); }
    for (; GX.all[k + ':' + i]; i += 20) { delete GX.all[k + ':' + i]; delete GX.dirty[k + ':' + i]; }
  }
  function gxPost(body, ms, cb) {
    var x = new XMLHttpRequest(), done = false, t = setTimeout(function () { end(null); try { x.abort(); } catch (e) {} }, ms);
    function end(r) { if (!done) { done = true; clearTimeout(t); cb(r); } }
    x.onreadystatechange = function () { if (x.readyState == 4) { var r = null; try { r = x.status == 200 ? JSON.parse(x.responseText) : null; } catch (e) {} end(r); } };
    x.open('POST', 'http://127.0.0.1:8097/', true); x.send(body);
  }
  function gxSend() {
    clearTimeout(GX.timer); GX.timer = 0;
    if (GX.busy) return; // one at a time; what changes meanwhile goes in the next one
    var l = [], k;
    for (k in GX.dirty) l.push(JSON.stringify(k) + ':' + GX.all[k]);
    GX.dirty = {}; GX.busy = true;
    gxPost('{' + l.join(',') + '}', 3000, function (r) {
      GX.busy = false;
      if (!r) return gxSet(false);
      var again = r.boot != GX.boot; GX.boot = r.boot;
      if (!GX.on) return gxSet(true);
      if (again) for (k in GX.all) GX.dirty[k] = 1; // it was started afresh: it knows nothing yet
      for (k in GX.dirty) return gxSend();
    });
  }
  function gxSet(on) { // the other one draws from now on
    if (on == GX.on) return;
    GX.on = on; GX.all = {}; GX.dirty = {}; GX.lib = GX.vod = GX.eps = null; BG.mode = '';
    note('screens: ' + (on ? 'graphics chip' : 'browser'));
    if (BR.home) BR.home.rows.forEach(function (r) { if (on) gxRow(r); else dress(r); });
    tick(); show(view);
    if (view == 'detail') { drawInfo(); renderDetail(); backdrop(BG.u, 'dt'); }
    if (SS.on) ssShow();
    overAll();
  }
  function gxView() { gx('v', standby ? '' : SS.on ? 'ss' : GXV[view]); }
  // The panels on top of a screen, a film or a channel: what each shows now (null = nothing). This page draws them only when ktv-ui isn't there.
  var OV = {}, OVK = { osd: 'osd', skip: 'sk', upnext: 'un', mg: 'mg', tracks: 'tr', toast: 'toast', remind: 'rem', num: 'num', pin: 'pin' };
  function over(id, d) {
    OV[id] = d;
    $(id).className = d && !GX.on ? 'on' + (d.live ? ' live' : '') : '';
    gx(OVK[id], d || null);
  }
  function overAll() { for (var id in OV) over(id, OV[id]); }
  function gxMeta(name, year, genres, mins, imdb) { return { q: quality(name), i: +imdb > 0 ? (+imdb).toFixed(1) : '', x: metaParts(year, genres, mins).join('  ·  ') }; }
  function gxItem(it, cw) { // a poster: picture, title, seen %, label, label is new, quality, locked
    var rec = cw ? it : findResume('v' + it.id), next = cw && it.next;
    return [it.pic || pic(it.screenshot_uri), dispTitle(it.title || it.name), rec && rec.len && !next ? pct(rec) : 0,
      cw && it.kind == 'series' ? (next ? (next.fresh ? 'New episode' : 'Next: E' + next.ep.num) : 'S' + it.season.num + ' E' + it.ep.num) : '', next ? 1 : 0, quality(it.title || it.name), +it.censored == 1 ? 1 : 0];
  }
  function gxRow(r) { gxList(r.k, r.items.length, function (i) { return gxItem(r.items[i], r.d.src == 'cw'); }); }
  function gxHome(b) {
    var x = {};
    b.rows.forEach(function (r) { x[r.k] = [r.idx, r.off]; });
    gx('rows', b.rows.map(function (r) { return { k: r.k, t: r.t, h: r.h }; }));
    gx('f', { r: b.ri, on: !navFocus, x: x });
  }
  var toastTimer;
  function toast(msg, ms) {
    $('toast').textContent = msg; over('toast', msg);
    clearTimeout(toastTimer); toastTimer = setTimeout(function () { over('toast', null); }, ms || 2500);
  }

  // ---------- saved state ----------
  var store = readJSON(STORE) || readJSON('glasshome-backup.json') || {}; // the backup is from the last daily refresh, in case a power cut damaged the file
  store.resume = store.resume || []; store.recent = store.recent || [];
  store.hist = store.hist && store.hist.length ? store.hist : store.resume.map(function (r) { return { id: r.id, cat: r.cat, g: r.genres || '', title: r.title, t: r.t }; });
  // ^ what you played, newest first: {id, cat, g (genres), title, t}; drives the suggestions (first run: seeded from Continue Watching)
  store.no = store.no || [];       // titles you marked "Not for me"
  store.list = store.list || [];   // My List: slim catalogue items
  store.fav = store.fav || [];     // favourite channel ids
  store.skip = store.skip || {};   // show id -> where you usually skip the recap to (seconds)
  store.mal = store.mal || {};     // anime show id:season -> MyAnimeList id (0 = not found)
  store.rem = store.rem || [];     // Guide reminders: {ch, s, e, t (title)}
  function persist() { writeJSON(STORE, store); }
  function findResume(key) { for (var i = 0; i < store.resume.length; i++) if (store.resume[i].key == key) return store.resume[i]; return null; }
  function dropResume(key) { store.resume = store.resume.filter(function (r) { return r.key != key; }); }
  function putResume(rec) { dropResume(rec.key); rec.t = Date.now(); store.resume.unshift(rec); store.resume = store.resume.slice(0, 30); }
  function pct(r) { return r.len ? clamp(Math.round(r.pos / r.len * 100), 2, 100) : 0; }

  // ---------- catalogue data ----------
  // Channels are kept on flash (slim) so Live TV, Guide, numbers and channel search work instantly at start-up.
  var D = { cats: store.cats || null, genres: null, ch: [], byNum: {}, byId: {}, epg: {}, epgT: 0 };
  function setChannels(list) {
    D.ch = list.slice().sort(function (a, b) { return a.number - b.number; }); // adult channels included; playing them asks for the PIN
    D.byNum = {}; D.byId = {};
    for (var i = 0; i < D.ch.length; i++) { D.byNum[D.ch[i].number] = D.ch[i]; D.byId[D.ch[i].id] = D.ch[i]; }
  }
  var chCache = readJSON(CH_STORE);
  if (chCache && chCache.list) setChannels(chCache.list);
  if (chCache && chCache.list && chCache.list[0] && !('arc' in chCache.list[0])) chCache.t = 0; // older cache without the catch-up flag: refetch
  // Loads wait for sign-in (ready); start() re-enters the current view once it succeeds.
  function slimCh(c) {
    return { id: c.id, number: +c.number || 0, name: trim(c.name), cmd: c.cmd, logo: c.logo || '', g: c.tv_genre_id, censored: +c.censored, arc: +c.tv_archive || 0 };
  }
  // The portal leaves censored channels out of get_all_channels (2003 of 2031 here), so the
  // genres it marks censored are paged in with get_ordered_list and merged; playing one asks for the PIN.
  function loadCensored() {
    if (!ready || D.censored) return;
    D.censored = true;
    loadGenres(function () {
      if (!D.genres) { D.censored = false; return; } // couldn't ask: try again next time
      var bad = (D.genres || []).filter(function (g) { return g.censored; }), got = [], gi = 0;
      function merge() {
        var add = got.filter(function (c) { return c.id && !D.byId[c.id]; });
        if (!add.length) return logEv('censored channels: none');
        setChannels(D.ch.concat(add));
        // Do not cache a list that holds only these (the full list lands separately and
        // keeps them); any other time the merge makes the cache complete.
        if (D.ch.length > add.length) { chCache = { t: Date.now(), list: D.ch }; writeJSON(CH_STORE, chCache); }
        logEv('censored channels ' + add.length);
        refresh();
      }
      (function next() {
        if (gi >= bad.length) return merge();
        var g = bad[gi++], all = [];
        (function page(p) {
          api.load({ type: 'itv', action: 'get_ordered_list', genre: g.id, p: p, sortby: 'number' }, function (r) {
            var d = (r && r.data) || [], total = r ? +r.total_items || 0 : 0;
            all = all.concat(d.map(slimCh));
            if (d.length && all.length < total && p < 10) page(p + 1); else { got = got.concat(all); next(); }
          });
        })(1);
      })();
    });
  }
  function loadChannels() {
    if (!ready) return;
    loadCensored();
    if (chCache && Date.now() - chCache.t < 12 * 3600e3 && D.ch.length) return;
    api.load({ type: 'itv', action: 'get_all_channels' }, function (r) {
      var d = r && r.data;
      if (!d || !d.length) return;
      var slim = d.map(slimCh);
      D.base = true;
      logEv('channels ' + slim.length + ', with catch-up ' + slim.filter(function (c) { return c.arc; }).length);
      // keep censored channels already merged in this run
      var keep = D.ch.filter(function (c) { return c.censored == 1 && !slim.some(function (x) { return x.id == c.id; }); });
      setChannels(slim.concat(keep));
      chCache = { t: Date.now(), list: D.ch }; writeJSON(CH_STORE, chCache);
      refresh();
    });
  }
  function loadEpg(cb) {
    if (!ready || Date.now() - D.epgT < 20 * 60e3 || D.epgLoading) return cb && cb();
    D.epgLoading = true;
    api.load({ type: 'itv', action: 'get_epg_info', period: 4 }, function (r) {
      D.epgLoading = false;
      var data = r && r.data;
      if (data) {
        var m = {};
        for (var id in data) m[id] = (data[id] || []).map(function (p) { return { s: +p.start_timestamp, e: +p.stop_timestamp, t: trim(p.name), d: trim(p.descr) }; });
        D.epg = m; D.epgT = Date.now(); fillEpg();
      }
      if (cb) cb(); else refresh();
    });
  }
  // Channels the provider has no guide for: ktv-epg.sh cuts them out of a free Indian guide, by name. Both sides must build the same name.
  // Only exact names count (a US feed keeps its "us" and finds nothing): no guide is better than a wrong one.
  var GUIDE_AS = { geminitelugu: 'gemini', zeecinematelugu: 'zeecinemalu', sakshitelugu: 'sakshi', svbctelugu: 'svbc', bhaktitelugu: 'bhakti', tnewstelugu: 'tnews', '10telugu': '10', abnnewstelugu: 'abnandhrajyothy' };
  function guideName(s) {
    var n = lc(s).replace(/\s-\s*\d+(?=\s*(\(|$))/, ' ').replace(/\bhd\s+\d\s*$/, ' ').replace(/&/g, ' and ').replace(/[^a-z0-9]+/g, ' ').split(' ').map(function (w) { return w.replace(/^(\d+)tv$/, '$1'); })
      .filter(function (w) { return !/^(fhd|uhd|hd|sd|4k|hevc|in|channel|tv)$/.test(w); }).join('');
    return GUIDE_AS[n] || n;
  }
  function fillEpg(again) {
    var f = (readJSON('glasshome-epgfill.json') || {}).p || {}, want = {}, n = 0, w;
    D.ch.forEach(function (c) {
      if (c.censored == 1 || progs(c.id).length) return;
      var k = guideName(c.name);
      if (k) want[k] = 1;
      if (f[k]) { n++; D.epg[c.id] = f[k].map(function (p) { return { s: p[0], e: p[1], t: p[2], d: '' }; }); }
    });
    if (again) return refresh();
    w = Object.keys(want).sort().join('\n') + '\n';
    if (w != stb.LoadUserData('glasshome-epgwant')) { stb.SaveUserData('glasshome-epgwant', w); setTimeout(function () { fillEpg(true); }, 180e3); } // new names: the script needs a minute or two
    logEv('guide: provider ' + Object.keys(D.epg).length + ' channels with ours, ' + n + ' filled in');
  }
  function progs(chId) { return D.epg[chId] || []; }
  function nowNext(chId) {
    var t = now(), p = progs(chId);
    for (var i = 0; i < p.length; i++) if (p[i].s <= t && p[i].e > t) return [p[i], p[i + 1] || null];
    return [null, p.filter(function (x) { return x.s > t; })[0] || null]; // a gap in the guide: still say what's next
  }
  function loadCats(cb) {
    api.load({ type: 'vod', action: 'get_categories' }, function (r) {
      if (r && r.length) {
        D.cats = r.filter(function (c) { return c.id != '*'; }).map(function (c) { return { id: c.id, title: trim(c.title) }; }); // censored categories too: their titles ask for the PIN
        store.cats = D.cats; persist();
      }
      if (cb) cb();
    });
  }
  function movieCats() { return (D.cats || []).filter(function (c) { return !SERIES_RE.test(c.title); }); }
  function seriesCats() { return (D.cats || []).filter(function (c) { return SERIES_RE.test(c.title); }); }
  function loadGenres(cb) {
    if (D.genres || !ready) return cb();
    api.load({ type: 'itv', action: 'get_genres' }, function (r) {
      if (r) D.genres = r.map(function (g) { return { id: g.id, title: nice(g.title), censored: g.censored == 1 }; });
      cb();
    });
  }
  function chList(genreId) {
    if (!genreId || genreId == '*') return D.ch;
    if (genreId == 'fav') return store.fav.map(function (id) { return D.byId[id]; }).filter(Boolean);
    return D.ch.filter(function (c) { return c.g == genreId; });
  }

  // ---------- views + nav ----------
  var TABS = [{ id: 'home', label: 'Home' }, { id: 'live', label: 'Live TV' }, { id: 'guide', label: 'Guide' }, { id: 'movies', label: 'Movies' },
    { id: 'series', label: 'Series' }, { id: 'search', label: ICON.search + ' Search' }, { id: 'sleep', label: ICON.moon, minor: true }];
  var tab = 'home', view = 'home', navFocus = false, navIdx = 0, standby = false, ready = false;
  function renderNav() {
    if (GX.on) {
      var cur = -1;
      TABS.forEach(function (t, i) { if (t.id == tab) cur = i; });
      return gx('nav', { t: TABS.map(function (t) { return t.id == 'search' ? ['Search', 'search'] : t.id == 'sleep' ? [SLEEP.at ? 'Off at ' + clock(new Date(SLEEP.at)) : 'Sleep', 'moon'] : [t.label, '']; }), c: cur, f: navFocus ? navIdx : -1 });
    }
    $('tabs').innerHTML = TABS.map(function (t, i) {
      var label = t.id == 'sleep' ? t.label + (SLEEP.at ? ' Off at ' + clock(new Date(SLEEP.at)) : ' Sleep') : t.label;
      return '<div class="tab' + (t.minor ? ' minor' : '') + (t.id == tab ? ' active' : '') + (navFocus && i == navIdx ? ' focus' : '') + '">' + label + '</div>';
    }).join('');
  }
  // Sleep timer: OK on the moon tab cycles off -> 30 -> 60 -> 90 min; the box then sleeps, which also turns the TV off (CEC).
  var SLEEP = { step: 0, at: 0, warned: false }, SLEEP_MIN = [0, 30, 60, 90];
  function sleepCycle() {
    SLEEP.step = (SLEEP.step + 1) % SLEEP_MIN.length; SLEEP.warned = false;
    SLEEP.at = SLEEP.step ? Date.now() + SLEEP_MIN[SLEEP.step] * 60e3 : 0;
    toast(SLEEP.at ? 'TV turns off in ' + SLEEP_MIN[SLEEP.step] + ' minutes' : 'Sleep timer off');
    renderNav();
  }
  function sleepOff() { SLEEP.step = 0; SLEEP.at = 0; SLEEP.warned = false; renderNav(); }
  setInterval(function () {
    if (!SLEEP.at || standby) return;
    var left = SLEEP.at - Date.now();
    if (left <= 0) { sleepOff(); return setPower(true); }
    if (left < 60e3 && !SLEEP.warned) { SLEEP.warned = true; toast('Turning off in 1 minute. Press any button to keep watching.', 10000); }
  }, 5000);
  function show(v) {
    view = v;
    clearTimeout(bbTimer); clearTimeout(LB.bg); // a background still on its way belongs to the screen you left
    var vid = v == 'home' ? 'browse' : v == 'movies' || v == 'series' ? 'lib' : v;
    var ids = ['browse', 'lib', 'detail', 'live', 'guide', 'search'];
    for (var i = 0; i < ids.length; i++) $(ids[i]).className = 'view' + (ids[i] == vid ? ' on' : '');
    $('nav').style.display = v == 'detail' || v == 'player' ? 'none' : 'block';
    $('ui').className = v == 'player' || GX.on ? 'hidden' : v == 'live' ? 'see' : '';
    gxView();
    if (v != 'live' && v != 'player') previewStop();
    renderNav();
    if (vid == 'browse') enterBrowse(v);
    else if (vid == 'lib') enterLib(v);
    else if (v == 'live') enterLive();
    else if (v == 'guide') { backdrop(BG.u, 'dim'); enterGuide(); }
    else if (v == 'search') { backdrop(BG.u, 'dim'); renderSearch(); }
  }
  function openTab(id) {
    if (id == 'sleep') return sleepCycle();
    tab = id; navFocus = false; show(id);
  }
  function refresh() { // data arrived: redraw whatever is on screen
    if (view == 'live') renderLive();
    else if (view == 'guide') renderGuide();
    else if (view == 'search') renderSearch();
    else if (view == 'home' && BR.home) { syncLocalRows(BR.home); paintFocus(BR.home); }
  }
  // HIG focus-and-selection: focusing a tab doesn't switch views; OK does.
  function navKey(c) {
    if (c == K.LEFT) navIdx = Math.max(0, navIdx - 1);
    else if (c == K.RIGHT) navIdx = Math.min(TABS.length - 1, navIdx + 1);
    else if (c == K.OK) return openTab(TABS[navIdx].id);
    else if (c == K.DOWN || ((c == K.BACK || c == K.EXIT) && tab == 'home')) { navFocus = false; renderNav(); return focusChanged(); }
    else if (c == K.BACK || c == K.EXIT) return openTab('home');
    renderNav();
  }
  function toNav() { navFocus = true; for (var i = 0; i < TABS.length; i++) if (TABS[i].id == tab) navIdx = i; renderNav(); focusChanged(); }
  function focusChanged() {
    if (view == 'home') paintFocus(BR.home);
    else if (view == 'movies' || view == 'series') renderLib();
    else if (view == 'live') renderLive();
    else if (view == 'guide') renderGuide();
    else if (view == 'search') renderSearch();
  }

  // ---------- Home: billboard + rows ----------
  var BR = {}, ROW_H = 392, PITCH = { poster: 234, wide: 354 }, SHOWN = { poster: 8, wide: 5 };
  // Category rows (Continue Watching etc. are added by syncLocalRows). Categories you watch most come first.
  function rowDefs() {
    var m = movieCats(), s = seriesCats(), mixed = [], i;
    for (i = 0; i < Math.max(m.length, s.length); i++) { if (s[i]) mixed.push(s[i]); if (m[i]) mixed.push(m[i]); }
    return byTaste(mixed).slice(0, 8).map(catDef);
  }
  function catDef(c) { return { kind: 'poster', title: nice(c.title), src: 'cat', cat: c.id }; }
  function localItems(src) {
    if (src == 'cw') return store.resume.slice(0, 15);
    if (src == 'mylist') return store.list;
    if (src == 'trend') return TREND.items;
    if (src == 'trendte') return TREND.te || [];
    if (src == 'trendhi') return TREND.hi || [];
    if (src == 'foryou') return TS.items.length ? tasteItems() : PK.foryou; // the simple version until the learner has run
    if (src == 'because') return PK.because;
    return store.recent.map(function (id) { return D.byId[id]; }).filter(Boolean).slice(0, 12);
  }

  // ---------- suggestions, worked out on the box from what you play ----------
  // Taste = categories and genres you played, recent plays count more (half-life two weeks).
  function genreList(s) { return String(s || '').toLowerCase().split(/\s*[,\/|]\s*/).filter(Boolean); }
  function taste() {
    var cat = {}, gen = {}, t = Date.now();
    store.hist.forEach(function (h) {
      var w = Math.pow(0.5, (t - h.t) / (14 * 864e5));
      cat[h.cat] = (cat[h.cat] || 0) + w;
      genreList(h.g).forEach(function (g) { gen[g] = (gen[g] || 0) + w; });
    });
    return { cat: cat, gen: gen };
  }
  function byTaste(cats) {
    var w = taste().cat;
    return cats.map(function (c, i) { return { c: c, i: i }; })
      .sort(function (a, b) { return (w[b.c.id] || 0) - (w[a.c.id] || 0) || a.i - b.i; }).map(function (x) { return x.c; });
  }
  function noteWatched(rec) { // y = year, s = a series, p = how much of it you saw (0 to 1)
    var old = store.hist.filter(function (h) { return h.id == rec.id; })[0] || {};
    store.hist = [{ id: rec.id, cat: rec.cat, g: rec.genres || '', title: rec.title, t: Date.now(), y: rec.year, s: rec.kind == 'series', p: old.p }]
      .concat(store.hist.filter(function (h) { return h.id != rec.id; })).slice(0, 60);
  }
  var PK = { key: '', foryou: [], because: [], from: '' };
  function pickKey() { var h = store.hist[0]; return h ? h.id + ':' + store.hist.length : ''; }
  // "Because you watched X": newest titles in X's category sharing a genre with X.
  // "Top picks": newest titles in your top 3 categories, ranked by how well their genres match your taste.
  function loadPicks() {
    var key = PK.key = pickKey(), h = store.hist[0], t = taste(), seen = {}, cats = [], c;
    if (!h) return;
    store.hist.forEach(function (x) { seen[x.id] = 1; });
    store.resume.forEach(function (x) { seen[x.id] = 1; });
    for (c in t.cat) cats.push(c);
    cats.sort(function (a, b) { return t.cat[b] - t.cat[a]; });
    cats = cats.slice(0, 3);
    if (cats.indexOf(String(h.cat)) < 0) cats.push(String(h.cat));
    var pool = {}, left = cats.length * 2, fails = api.fails;
    cats.forEach(function (cat) {
      pool[cat] = [];
      [1, 2].forEach(function (p) {
        api.load({ type: 'vod', action: 'get_ordered_list', category: cat, sortby: 'added', movie_id: 0, season_id: 0, episode_id: 0, p: p }, function (res) {
          pool[cat] = pool[cat].concat(((res && res.data) || []).filter(function (x) { return !seen[x.id]; }));
          if (--left || PK.key != key) return;
          if (api.fails != fails) { PK.key = ''; return; } // couldn't ask: keep the old rows, try again next time Home opens
          var mine = genreList(h.g), same = [], other = [], used = {};
          pool[String(h.cat)].forEach(function (x) {
            var g = genreList(x.genres_str), hit = !mine.length;
            for (var i = 0; i < g.length; i++) if (mine.indexOf(g[i]) >= 0) hit = true;
            (hit ? same : other).push(x);
          });
          PK.because = same.concat(same.length < 6 ? other : []).slice(0, 20);
          PK.because.forEach(function (x) { used[x.id] = 1; });
          PK.from = trim(String(h.title).replace(/\s*\([^)]*\)\s*$/, '')); // "Tum Mere Ho (Cam)" -> "Tum Mere Ho"
          var cand = [], n = 0;
          cats.forEach(function (cat) {
            pool[cat].forEach(function (x, i) {
              if (used[x.id]) return;
              used[x.id] = 1;
              var g = genreList(x.genres_str), s = 0;
              for (var k = 0; k < g.length; k++) s += t.gen[g[k]] || 0;
              cand.push({ x: x, s: (g.length ? s / Math.sqrt(g.length) : 0) + 0.5 * (t.cat[cat] || 0) - i * 0.01, n: n++ });
            });
          });
          cand.sort(function (a, b) { return b.s - a.s || a.n - b.n; });
          PK.foryou = cand.slice(0, 20).map(function (o) { return o.x; });
          refresh();
        });
      });
    });
  }

  // ---------- TMDB: Trending row and trailers. Needs the free key in glasshome-keys.json as {"tmdb": "..."}; hidden without it ----------
  var KEYFILE = readJSON('glasshome-keys.json') || {}, TMDB = KEYFILE.tmdb || '', TREND = readJSON('glasshome-trend.json') || { t: 0, items: [] };
  var TVAPP = KTV.tv; // an app on a Samsung TV to open first, see js/config.js
  function tmdb(path, cb) { getJSON('https://api.themoviedb.org/3/' + path + (path.indexOf('?') < 0 ? '?' : '&') + 'api_key=' + encodeURIComponent(TMDB), cb); }
  // The hit with this very name. Another spelling counts only when the year fits too: a wrong poster is worse than none.
  function pickHit(l, name, y) {
    return l.filter(function (x) { return normTitle(x.title || x.name) == normTitle(name); })[0] || (y && l[0]) || null;
  }
  // Title at the provider -> TMDB entry (films: same year give or take one); cb(null, status) when there is none.
  function tmdbFind(name, year, series, cb) {
    var y = series ? 0 : parseInt(year, 10) || 0;
    tmdb('search/' + (series ? 'tv' : 'movie') + '?query=' + encodeURIComponent(cleanTitle(name) || name), function (r, st) {
      cb(pickHit(((r && r.results) || []).filter(function (x) { return !y || Math.abs(parseInt(x.release_date, 10) - y) <= 1; }), name, y), st);
    });
  }
  // Wide HD art for the backgrounds: the provider only has small posters. Provider id -> TMDB picture path, '' = TMDB has none.
  var ART = readJSON('glasshome-art.json') || {}, artTimer = 0;
  function artFor(id, name, year, series, cb) {
    if (id in ART) return cb(ART[id]);
    tmdbFind(name, year, series, function (hit, st) {
      if (st == 200) {
        ART[id] = hit && hit.backdrop_path || '';
        var ids = Object.keys(ART);
        if (ids.length > 1000) ids.slice(0, 200).forEach(function (k) { delete ART[k]; });
        clearTimeout(artTimer); artTimer = setTimeout(function () { writeJSON('glasshome-art.json', ART); }, 10000); // one flash write after a browse, not one per poster
      }
      cb(ART[id] || '');
    });
  }
  function normTitle(s) { return lc(cleanTitle(s) || s).replace(/['’‘`]/g, '').replace(/[àáâãäå]/g, 'a').replace(/[èéêë]/g, 'e').replace(/[ìíîï]/g, 'i').replace(/[òóôõöō]/g, 'o').replace(/[ùúûüū]/g, 'u').replace(/&/g, ' and ').replace(/[^a-z0-9\u0080-\uffff]+/g, ' ').replace(/^ | $/g, ''); }
  // How well a copy fits a language, from its name and category: 2 says so, 1 says nothing, 0 says another language.
  function langFit(x, lang) {
    var s = lc(x.name + ' ' + ((D.cats || []).filter(function (c) { return c.id == x.category_id; })[0] || { title: '' }).title);
    return s.indexOf(lang) >= 0 ? 2 : /hindi|telugu|tamil|kannada|malayalam|punjabi|bangla|bengali|marathi|gujarati|urdu|english/.test(s) ? 0 : 1;
  }
  // The provider's copy of a TMDB title: same name, same kind, and for films the same year give or take one. A clean copy beats a CAM.
  // With a language ("telugu"), copies in another language don't count.
  function matchTitle(t, list, lang) {
    var name = normTitle(t.title || t.name), tv = t.media_type == 'tv', y = parseInt(t.release_date, 10);
    var hits = list.filter(function (x) {
      var xy = parseInt(x.year, 10);
      return +x.censored != 1 && normTitle(x.name) == name && (+x.is_series == 1) == tv && (tv || !y || !xy || Math.abs(xy - y) <= 1);
    });
    function rank(x) { return (lang ? langFit(x, lang) * 2 : 0) + (quality(x.name) != 'CAM' ? 1 : 0); }
    if (lang) hits = hits.filter(function (x) { return langFit(x, lang) > 0; });
    return hits.reduce(function (best, x) { return best && rank(best) >= rank(x) ? best : x; }, null);
  }
  // The Trending rows, built once a day: each list of TMDB titles is looked up at the provider one by one, and the first 15 it has make the row.
  // Telugu and Hindi = the most popular films and shows of the last 12 months, two films to each show.
  function discover(kind, date, lang, page) {
    function day(t) { return new Date(t).toISOString().slice(0, 10); }
    return 'discover/' + kind + '?sort_by=popularity.desc&with_original_language=' + lang + '&' + date + '.gte=' + day(Date.now() - 365 * 864e5) + '&' + date + '.lte=' + day(Date.now()) + '&page=' + page;
  }
  function atProvider(t, lang, cb) { // cb(the provider's copy of a TMDB title, or null)
    api.load({ type: 'vod', action: 'get_ordered_list', category: '*', search: encodeURIComponent(cleanTitle(t.title || t.name) || t.title || t.name), sortby: 'added', p: 1, movie_id: 0, season_id: 0, episode_id: 0 }, function (r) {
      cb(matchTitle(t, (r && r.data) || [], lang));
    });
  }
  function mixTitles(films, shows) {
    var out = [], f = films.slice(), s = shows.slice();
    while (f.length || s.length) out = out.concat(f.splice(0, 2), s.splice(0, 1));
    return out;
  }
  function loadTrending() {
    if (!TMDB || !ready || TREND.busy || (TREND.te && Date.now() - TREND.t < DAY)) return;
    TREND.busy = true;
    var out = { t: Date.now() };
    function lists(urls, cb) { // several TMDB pages, in order; a page that fails is empty
      var res = [];
      (function next() {
        if (res.length == urls.length) return cb(res);
        tmdb(urls[res.length], function (r) { res.push((r && r.results) || []); next(); });
      })();
    }
    function fill(key, lang, todo, cb) {
      var got = [], used = {}, fails = api.fails;
      if (!todo.length) { out[key] = TREND[key] || []; out.t = Date.now() - DAY + 3600e3; return cb(); } // no answer: keep the old row, try again in an hour
      (function next() {
        var t = todo.shift();
        if (!t && api.fails != fails && got.length < (TREND[key] || []).length) { todo = []; return fill(key, lang, todo, cb); } // couldn't ask for some
        if (!t || got.length >= 15) { out[key] = got; return cb(); }
        atProvider(t, lang, function (x) {
          if (x && !used[x.id]) { used[x.id] = 1; got.push(slimItem(x)); }
          next();
        });
      })();
    }
    function tag(l, kind) { l.forEach(function (t) { t.media_type = kind; }); return l; }
    function language(key, code, name, cb) {
      lists([discover('movie', 'primary_release_date', code, 1), discover('movie', 'primary_release_date', code, 2), discover('tv', 'first_air_date', code, 1)], function (l) {
        fill(key, name, mixTitles(tag(l[0].concat(l[1]), 'movie'), tag(l[2], 'tv')), cb);
      });
    }
    lists(['trending/all/week?page=1', 'trending/all/week?page=2'], function (l) {
      fill('items', '', l[0].concat(l[1]).filter(function (t) { return t.media_type != 'person'; }), function () {
        language('te', 'te', 'telugu', function () {
          language('hi', 'hi', 'hindi', function () {
            TREND = out; writeJSON('glasshome-trend.json', TREND);
            logEv('trending: ' + out.items.length + ', telugu ' + out.te.length + ', hindi ' + out.hi.length + ' at the provider');
            refresh();
          });
        });
      });
    });
  }
  // ---------- Made for You: learns your taste on the box ----------
  // A small logistic regression, trained on what you watched (yes) against popular titles you didn't pick (no). It learns which genres, kinds and
  // ages you go for. TMDB supplies the candidates and "people who liked X"; the row keeps the languages in the shares you watch them.
  // Only titles are sent to TMDB, as for the pictures. Measured on this home's history (tools/check-taste.js).
  var TS = readJSON('glasshome-taste.json') || {};
  TS.items = TS.items || []; TS.facts = TS.facts || {}; TS.busy = false; // facts: provider id -> what TMDB knows about a title you watched
  var GENRE = { 12: 'Adventure', 14: 'Fantasy', 16: 'Animation', 18: 'Drama', 27: 'Horror', 28: 'Action', 35: 'Comedy', 36: 'History', 37: 'Western', 53: 'Thriller', 80: 'Crime', 99: 'Documentary', 878: 'Sci-Fi',
    9648: 'Mystery', 10402: 'Music', 10749: 'Romance', 10751: 'Family', 10752: 'War', 10759: 'Action', 10762: 'Kids', 10764: 'Reality', 10765: 'Sci-Fi', 10767: 'Talk Show', 10768: 'War' };
  function tasteSlim(x, kind) { return { id: x.id, media_type: x.media_type || kind, title: x.title || x.name, release_date: (x.release_date || x.first_air_date || '').slice(0, 4), g: x.genre_ids || [], l: x.original_language, v: x.vote_average || 0, n: x.vote_count || 0 }; }
  function tasteLang(l) { return /^(te|ta|ml|kn)$/.test(l) ? 'telugu' : /^(hi|pa|mr|gu|bn|ur)$/.test(l) ? 'hindi' : ''; } // southern films reach this home as Telugu copies
  function tasteFeats(x, year) {
    var a = year - (parseInt(x.release_date, 10) || 0);
    return x.g.map(function (g) { return 'g' + g; }).concat('k' + x.media_type, a <= 1 ? 'new' : a <= 6 ? 'recent' : a <= 15 ? 'older' : 'old');
  }
  // samples = [{f: features, y: 1 or 0, w: weight}]; one step over all of them, call it 80 times
  function tasteStep(m, samples) {
    var g = {}, gb = 0, tot = 0, i, k, s, z;
    for (i = 0; i < samples.length; i++) {
      s = samples[i]; z = m.b; tot += s.w;
      for (k = 0; k < s.f.length; k++) z += m.w[s.f[k]] || 0;
      z = (s.y - 1 / (1 + Math.exp(-z))) * s.w; gb += z;
      for (k = 0; k < s.f.length; k++) g[s.f[k]] = (g[s.f[k]] || 0) + z;
    }
    m.b += gb / tot;
    for (k in g) m.w[k] = (m.w[k] || 0) + g[k] / tot - 0.1 * (m.w[k] || 0);
  }
  // How much a play says about you: recent plays and finished films count more. Left within the first tenth, or "Not for me" = a no.
  function tasteSample(h, x, t, year) {
    var no = h.no || (h.p < 0.1 && t - h.t > 864e5);
    return { f: tasteFeats(x, year), y: no ? 0 : 1, w: (0.3 + 0.7 * Math.pow(0.5, (t - h.t) / (60 * 864e5))) * (h.p == null || no ? 0.8 : 0.4 + 0.6 * h.p) };
  }
  // seen = [{h, x, recs}], pool = titles to choose from. -> samples for tasteStep; both sides weigh the same in total.
  function tasteSamples(seen, pool, t, year) {
    var s = seen.map(function (o) { return tasteSample(o.h, o.x, t, year); }), yes = 0, gone = {};
    seen.forEach(function (o) { gone[o.x.media_type + o.x.id] = 1; });
    pool = pool.filter(function (x) { return !gone[x.media_type + x.id]; });
    s.forEach(function (o) { if (o.y) yes += o.w; });
    s.forEach(function (o) { o.w *= pool.length / (yes || 1); });
    return s.concat(pool.map(function (x) { return { f: tasteFeats(x, year), y: 0, w: 1 }; }));
  }
  // The titles, best first, each with the reason shown on Home. At most two per film you watched.
  function tasteRank(m, seen, pool, t, year) {
    var all = {}, gone = {}, out = [], k;
    function key(x) { return x.media_type + x.id; }
    seen.forEach(function (o) { gone[key(o.x)] = 1; });
    pool.forEach(function (x) { if (!gone[key(x)]) all[key(x)] = { x: x, s: 0, from: '' }; });
    seen.forEach(function (o) {
      var a = tasteSample(o.h, o.x, t, year);
      (o.recs || []).forEach(function (x) {
        var c = all[key(x)];
        if (gone[key(x)] || (!a.y && !c)) return;
        c = all[key(x)] = c || { x: x, s: 0, from: '' };
        c.s += a.y ? 0.4 * a.w : -0.8;
        if (a.y && !c.from) c.from = o.h.title;
      });
    });
    for (k in all) out.push(all[k]);
    out = out.filter(function (c) { return c.x.g.length; });
    out.forEach(function (c) {
      var v = (c.x.v * c.x.n + 6.3 * 30) / (c.x.n + 30), z = m.b, liked = [];
      tasteFeats(c.x, year).forEach(function (f) { z += m.w[f] || 0; });
      c.x.g.slice().sort(function (a, b) { return (m.w['g' + b] || 0) - (m.w['g' + a] || 0); }).forEach(function (g) { if (m.w['g' + g] > 0.03 && GENRE[g] && liked.indexOf(GENRE[g]) < 0) liked.push(GENRE[g]); });
      c.s = z + Math.min(0.6, c.s) + 0.35 * (v - 6.3);
      c.why = c.from ? 'Because you watched ' + trim(c.from.replace(/\s*\([^)]*\)\s*$/, '')) : liked.length ? 'You often pick ' + liked.slice(0, 2).join(' and ') : '';
    });
    out.sort(function (a, b) { return b.s - a.s; });
    var used = {};
    return out.filter(function (c) { return !c.from || (used[c.from] = (used[c.from] || 0) + 1) <= 2; });
  }
  function tasteKey() { return pickKey() + ':' + store.list.length + ':' + store.no.length; }
  function tasteItems() { // without what you started since
    var gone = {};
    store.hist.concat(store.no).forEach(function (h) { gone[h.id] = 1; });
    return TS.items.filter(function (x) { return !gone[x.id]; });
  }
  function notForMe(it) {
    store.no = [{ id: it.id, title: it.name, y: it.year, s: +it.is_series == 1, no: true, t: Date.now() }].concat(store.no).slice(0, 60);
    persist();
    toast('OK, fewer like this');
    show(DT.from);
  }
  // Once a day, and an hour or more after the last time when you watched something new. One request at a time, and it waits while a film plays.
  function loadTaste() {
    var t = Date.now(), key = tasteKey(), year = new Date().getFullYear(), age = t - (TS.t || 0);
    if (!TMDB || !ready || TS.busy || TREND.busy || P.on || !store.hist.length || age < 3600e3 || (TS.key == key && age < DAY)) return;
    TS.busy = true;
    var saved = store.list.map(function (x) { return { id: x.id, title: x.name, y: x.year, s: +x.is_series == 1, t: t }; });
    var todo = store.hist.concat(store.no, saved), facts = {}, seen = [], pool = [], fails = api.fails;
    function idle(f) { if (P.on || standby) setTimeout(function () { idle(f); }, 30e3); else setTimeout(f, 60); }
    function stop() { TS.busy = false; TS.t = t; TS.key = ''; } // TMDB or the provider can't be reached: keep the row, try again in an hour
    function urls() {
      var day = new Date(t).toISOString().slice(0, 10), out = [];
      [['movie', 'te', 2], ['movie', 'ta', 1], ['movie', 'hi', 2], ['tv', 'hi', 1], ['tv', 'te', 1], ['movie', 'en', 3], ['tv', 'en', 2], ['tv', 'ja', 1], ['movie', 'ko', 1]].forEach(function (a) {
        var d = a[0] == 'tv' ? 'first_air_date' : 'primary_release_date';
        for (var p = 1; p <= a[2]; p++) out.push([a[0], 'discover/' + a[0] + '?sort_by=popularity.desc&with_original_language=' + a[1] + '&' + d + '.gte=2005-01-01&' + d + '.lte=' + day + '&page=' + p]);
      });
      return out;
    }
    function watched() { // facts about each title you watched; asked once per title, then kept
      var h = todo.shift();
      if (!h) return lists(urls());
      function use(f) { facts[h.id] = TS.facts[h.id] = f; if (f.x) seen.push({ h: h, x: f.x, recs: f.recs }); }
      if (TS.facts[h.id]) { use(TS.facts[h.id]); return watched(); }
      var cat = (D.cats || []).filter(function (c) { return c.id == h.cat; })[0], tv = h.s != null ? h.s : !!cat && /series|show|anime|netflix|prime/i.test(cat.title);
      (function find(kinds) {
        var kind = kinds.shift(), name = cleanTitle(h.title) || h.title;
        if (!kind) { use({}); return idle(watched); }
        tmdb('search/' + kind + '?query=' + encodeURIComponent(name), function (r) {
          if (!r) return stop();
          var l = r.results.filter(function (x) { return kind == 'tv' || !+h.y || Math.abs(parseInt(x.release_date, 10) - h.y) <= 1; }),
            x = pickHit(l, h.title, kind == 'movie' && +h.y);
          if (!x) return find(kinds);
          tmdb(kind + '/' + x.id + '/recommendations', function (r, st) {
            if (!r && st != 404) return stop();
            use({ x: tasteSlim(x, kind), recs: ((r && r.results) || []).slice(0, 12).map(function (x) { return tasteSlim(x, kind); }) });
            idle(watched);
          });
        });
      })(h.s != null ? [h.s ? 'tv' : 'movie'] : tv ? ['tv', 'movie'] : ['movie', 'tv']);
    }
    function lists(l) {
      var u = l.shift();
      if (!u) return pool.length < 40 || !seen.length ? stop() : train({ b: 0, w: {} }, tasteSamples(seen, pool, t, year), 80);
      tmdb(u[1], function (r) {
        ((r && r.results) || []).forEach(function (x) { pool.push(tasteSlim(x, u[0])); });
        idle(function () { lists(l); });
      });
    }
    function train(m, samples, left) { // in small slices, so the remote never waits for it
      if (!left) return choose(tasteRank(m, seen, pool, t, year));
      tasteStep(m, samples);
      setTimeout(function () { train(m, samples, left - 1); }, 15);
    }
    function choose(ranked) { // look the best ones up at the provider, keeping each language's share
      var q = { telugu: [], hindi: [], '': [] }, share = { telugu: 0, hindi: 0, '': 0 }, got = { telugu: 0, hindi: 0, '': 0 }, items = [], used = {}, asked = 0;
      ranked.forEach(function (c) { q[tasteLang(c.x.l)].push(c); });
      seen.forEach(function (o) { var s = tasteSample(o.h, o.x, t, year); if (s.y) share[tasteLang(o.x.l)] += s.w; });
      store.hist.concat(store.no, saved).forEach(function (h) { used[h.id] = 1; });
      (function next() {
        var lang = null, k, c;
        for (k in q) if (q[k].length && share[k] && (lang === null || share[k] / (got[k] + 1) > share[lang] / (got[lang] + 1))) lang = k;
        if (lang === null || items.length == 20 || asked == 90) {
          if (api.fails != fails && items.length < TS.items.length) return stop();
          TS = { t: t, key: key, items: items, facts: facts, busy: false };
          writeJSON('glasshome-taste.json', TS);
          logEv('made for you: ' + items.length + ' picks from ' + seen.length + ' titles, ' + asked + ' looked up');
          return refresh();
        }
        c = q[lang].shift(); asked++;
        atProvider(c.x, lang, function (x) {
          if (x && !used[x.id] && quality(x.name) != 'CAM') { used[x.id] = 1; got[lang]++; x = slimItem(x); x.why = c.why; items.push(x); }
          idle(next);
        });
      })();
    }
    watched();
  }
  // This browser can't play YouTube, so the trailer opens in the TV's own YouTube app: the ID goes in glasshome-trailer, K TV on the
  // Samsung is brought up, reads it from ktv-stream (/trailer), opens YouTube, and switches back to this box when you leave YouTube.
  var TRAILERS = false; // off until K TV on the Samsung reads /trailer; that app is not to be changed for now
  function pickTrailer(list) {
    var yt = list.filter(function (v) { return v.site == 'YouTube' && /^(Trailer|Teaser)$/.test(v.type); });
    function rank(v) { return (v.type == 'Trailer' ? 2 : 0) + (v.official ? 1 : 0); }
    return yt.sort(function (a, b) { return rank(b) - rank(a); })[0] || null;
  }
  function playTrailer(it, series) {
    var kind = series ? 'tv' : 'movie';
    toast('Looking for the trailer…', 8000);
    tmdbFind(it.name, it.year, series, function (hit, st) {
      if (!hit) return toast(st == 200 ? 'No trailer found' : st == 401 ? 'TMDB refused the key' : "Couldn't reach TMDB");
      tmdb(kind + '/' + hit.id + '/videos?include_video_language=en,hi,te,ta,ml,kn,pa,gu', function (v) {
        var best = pickTrailer((v && v.results) || []);
        logEv('trailer "' + it.name + '" -> ' + (best ? best.key : 'none'));
        if (!best) return toast('No trailer found');
        stb.SaveUserData('glasshome-trailer', best.key + ' ' + Math.round(now()));
        toast('Opening the trailer in YouTube. Press Back there to return', 6000);
        getJSON(TVAPP, function (a, st) { if (st != 200) toast("Couldn't open YouTube on the TV"); }, {});
      });
    });
  }

  // ---------- My List ----------
  function slimItem(it) {
    var o = {};
    ['id', 'name', 'screenshot_uri', 'description', 'actors', 'is_series', 'category_id', 'genres_str', 'year', 'time', 'rating_imdb', 'has_files', 'cmd', 'censored']
      .forEach(function (k) { o[k] = it[k]; });
    return o;
  }
  function inList(id) { for (var i = 0; i < store.list.length; i++) if (store.list[i].id == id) return true; return false; }
  function toggleList(it) {
    var on = inList(it.id);
    if (on) store.list = store.list.filter(function (x) { return x.id != it.id; });
    else store.list = [slimItem(it)].concat(store.list).slice(0, 50);
    persist();
    toast(on ? 'Removed from My List' : 'Added to My List');
  }
  // Quality from the provider's title, e.g. "Some Film (Cam)" or "Movie 4K".
  function quality(name) {
    var s = String(name || '');
    if (/\b(hd)?cam(rip)?\b|\bhd-?ts\b|\btelesync\b|\(ts\)/i.test(s)) return 'CAM';
    if (/\b(4k|2160p|uhd)\b/i.test(s)) return '4K';
    if (/\b(1080p|720p|fhd|hd)\b/i.test(s)) return 'HD';
    return '';
  }
  function qualityHTML(name) { var q = quality(name); return q ? '<span class="q' + (q == 'CAM' ? ' cam' : '') + '">' + q + '</span>' : ''; }
  function enterBrowse(t) {
    var b = BR[t];
    if (!b) {
      if (!D.cats) { toast('Loading…', 1500); return loadCats(function () { if (view == t) enterBrowse(t); }); }
      b = BR[t] = { set: div('rowset'), rows: [], ri: 0 };
      $('rows').appendChild(b.set);
      rowDefs().forEach(function (d) { b.rows.push(makeRow(d)); });
      for (var i = 0; i < b.rows.length; i++) b.set.appendChild(b.rows[i].el);
    }
    for (var k in BR) BR[k].set.className = 'rowset' + (k == t ? ' on' : '');
    if (t == 'home') syncLocalRows(b); else layout(b);
    paintFocus(b);
  }
  function makeRow(d) {
    var r = { d: d, el: div('row'), track: div('track'), items: [], cards: [], idx: 0, off: 0, page: 0, done: d.src != 'cat', loading: false, k: d.src == 'cat' ? 'c' + d.cat : d.src, t: d.title, h: '' };
    var title = div('row-title'); title.innerHTML = esc(d.title);
    r.el.appendChild(title); r.el.appendChild(r.track);
    return r;
  }
  // Home's own rows come from this box, so they are refilled every time Home shows, in this order above the categories.
  var LOCAL = ['cw', 'mylist', 'trend', 'trendte', 'trendhi', 'foryou', 'because']; // 'recent' (Recent Channels) removed from Home on request
  function localTitle(src) {
    return { cw: 'Continue Watching', recent: 'Recent Channels', mylist: 'My List', trend: 'Trending Now', trendte: 'Trending in Telugu', trendhi: 'Trending in Hindi', foryou: TS.items.length ? 'Made for You' : 'Top Picks for You', because: 'Because You Watched ' + PK.from }[src];
  }
  function syncLocalRows(b) {
    var focused = b.synced ? b.rows[b.ri] : null; // first time: start on the top row; later keep focus on the same row
    b.synced = true;
    if (ready && PK.key != pickKey()) loadPicks();
    loadTrending();
    loadTaste();
    checkNewEpisodes();
    var dyn = [];
    LOCAL.forEach(function (src) {
      var items = localItems(src), r = null;
      for (var i = 0; i < b.rows.length; i++) if (b.rows[i].d.src == src) r = b.rows[i];
      if (!items.length) { if (r) b.set.removeChild(r.el); return; }
      if (!r) { r = makeRow({ kind: src == 'recent' ? 'wide' : 'poster', title: '', src: src }); b.set.appendChild(r.el); }
      r.t = localTitle(src); r.h = src == 'cw' || src == 'mylist' ? 'Remove' : src == 'trend' ? 'This product uses the TMDB API but is not endorsed or certified by TMDB' : '';
      r.el.firstChild.innerHTML = esc(localTitle(src)) + (src == 'cw' || src == 'mylist' ? '<span><i></i>Remove</span>' : '') +
        (src == 'trend' ? '<span>This product uses the TMDB API but is not endorsed or certified by TMDB</span>' : ''); // TMDB's terms ask for this line
      r.track.innerHTML = ''; r.items = []; r.cards = []; r.idx = Math.min(r.idx, items.length - 1);
      addItems(r, items);
      dyn.push(r);
    });
    b.rows = dyn.concat(b.rows.filter(function (r) { return LOCAL.indexOf(r.d.src) < 0; }));
    var at = b.rows.indexOf(focused);
    b.ri = at >= 0 ? at : 0;
    layout(b);
  }
  function layout(b) {
    b.ri = clamp(b.ri, 0, Math.max(0, b.rows.length - 1));
    for (var i = 0; i < b.rows.length; i++) b.rows[i].el.style.top = (i * ROW_H) + 'px';
    b.set.style.webkitTransform = 'translateY(' + (-b.ri * ROW_H) + 'px)';
    if (b == BR.home) gxHome(b); // rows can come and go without the focus moving
  }
  function cardHTML(r, it) {
    if (r.d.kind == 'wide') return '<div class="num">' + it.number + '</div><div class="nm ell">' + esc(it.name) + '</div>';
    var rec = r.d.src == 'cw' ? it : findResume('v' + it.id), h = '', q = quality(it.title || it.name);
    if (!(it.pic || it.screenshot_uri)) h += '<div class="ph">' + esc(dispTitle(it.title || it.name)) + '</div>';
    if (rec && rec.len && !(r.d.src == 'cw' && rec.next)) h += '<div class="bar"><div style="width:' + pct(rec) + '%"></div></div>';
    if (r.d.src == 'cw' && rec.kind == 'series')
      h += rec.next ? '<div class="tag new">' + (rec.next.fresh ? 'New episode' : 'Next: E' + rec.next.ep.num) + '</div>' : '<div class="tag">S' + rec.season.num + ' E' + rec.ep.num + '</div>';
    if (q) h += '<div class="q' + (q == 'CAM' ? ' cam' : '') + '">' + q + '</div>';
    if (+it.censored == 1) h += '<div class="q lock">PIN</div>'; // parental: opening it asks for the PIN
    return h;
  }
  // Pictures come through ktv-stream, which keeps them on this box. When it can't deliver one, the browser gets it from the server itself.
  function via(u) { return /^http:/.test(u) ? RELAY + 'img?u=' + encodeURIComponent(u) : u; }
  var picsOk = false; // the last picture came through it
  function setPic(c, u) {
    c.pic = u; c.style.backgroundImage = u ? 'url("' + via(u) + '")' : '';
    if (!u) return;
    var i = new Image();
    i.onload = function () { picsOk = true; };
    i.onerror = function () { picsOk = false; if (c.pic == u) c.style.backgroundImage = 'url("' + u + '")'; };
    i.src = via(u);
  }
  var WANTED = {};
  function wantPics(items) { // posters of titles you can scroll to: fetched now, so they are there when you do
    var l = items.map(function (x) { return x.pic || pic(x.screenshot_uri); }).filter(function (u) { return /^http:/.test(u) && !WANTED[u] && (WANTED[u] = true); });
    if (l.length) getJSON(RELAY + 'want?u=' + encodeURIComponent(l.join('\n')), function () {});
  }
  function addItems(r, items) {
    if (r.d.kind != 'wide') wantPics(items);
    r.items = r.items.concat(items);
    if (GX.on) gxRow(r); else dress(r);
  }
  function dress(r) { // the browser's own cards, for the titles that have none yet
    for (var i = r.cards.length; i < r.items.length; i++) {
      var c = div('card' + (r.d.kind == 'wide' ? ' wide' : ''));
      c.style.left = (i * PITCH[r.d.kind]) + 'px';
      c.innerHTML = cardHTML(r, r.items[i]);
      r.track.appendChild(c); r.cards.push(c);
    }
  }
  function loadRow(b, r) {
    if (!ready || r.loading || r.done) return;
    r.loading = true;
    api.load({ type: 'vod', action: 'get_ordered_list', category: r.d.cat, sortby: 'added', movie_id: 0, season_id: 0, episode_id: 0, p: r.page + 1 }, function (res) {
      r.loading = false;
      if (!res) return; // couldn't ask: the next key press tries again
      r.page++;
      var d = ((res && res.data) || []);
      r.done = !res || !res.data || !res.data.length || r.page * (+res.max_page_items || 14) >= (+res.total_items || 0);
      addItems(r, d);
      if (!r.items.length && r.done) { // empty category: drop the row
        var i = b.rows.indexOf(r);
        if (i >= 0) { b.set.removeChild(r.el); b.rows.splice(i, 1); layout(b); }
      }
      if (BR[view] == b) paintFocus(b);
    });
  }
  // Apply focus: one row and card highlighted, track and rowset translated, posters painted only near focus.
  function paintFocus(b) {
    if (!b) return;
    var r = b.rows[b.ri];
    if (b.cur) b.cur.className = b.cur.className.replace(' focus', '');
    b.cur = null;
    for (var i = Math.max(0, b.ri - 1); i < Math.min(b.rows.length, b.ri + 3); i++) {
      var row = b.rows[i];
      if (row.d.src == 'cat' && !row.page) loadRow(b, row);
      if (!GX.on) paintImages(row);
    }
    layout(b);
    if (!r) { gxHome(b); setBB(null); return; }
    r.idx = clamp(r.idx, 0, Math.max(0, r.items.length - 1));
    r.off = clamp(r.idx - 1, 0, Math.max(0, r.items.length - SHOWN[r.d.kind] + 1));
    if (GX.on) gxHome(b);
    else {
      r.track.style.webkitTransform = 'translateX(' + (-r.off * PITCH[r.d.kind]) + 'px)';
      paintImages(r);
      trimPosters();
    }
    if (r.idx >= r.items.length - 9) loadRow(b, r);
    var card = r.cards[r.idx];
    if (card && !navFocus && !GX.on) { card.className += ' focus'; b.cur = card; }
    setBB(r.items[r.idx], r);
  }
  // 1 GB box: a decoded poster is ~0.4 MB, so only the newest 60 painted posters keep their image.
  // Cards on screen are marked with this frame number and never dropped; others get repainted when you come back.
  var PAINTED = [], FRAME = 0, MAX_POSTERS = 60;
  function paintImages(r) {
    var to = Math.min(r.items.length, r.off + SHOWN[r.d.kind] + 3);
    for (var i = Math.max(0, r.off - 1); i < to; i++) {
      var c = r.cards[i], it = r.items[i];
      if (r.d.kind == 'wide') continue;
      c.seen = FRAME;
      if (c.painted) continue;
      c.painted = true;
      var u = it.pic || pic(it.screenshot_uri);
      if (u) { setPic(c, u); PAINTED.push(c); }
    }
  }
  function trimPosters() {
    for (var n = PAINTED.length; n > 0 && PAINTED.length > MAX_POSTERS; n--) {
      var c = PAINTED.shift();
      if (c.seen == FRAME && c.parentNode) PAINTED.push(c);
      else { setPic(c, ''); c.painted = false; }
    }
    FRAME++;
  }
  var bbTimer, bbArt = '';
  function setBB(it, r) {
    clearTimeout(bbTimer);
    bbTimer = setTimeout(function () { // debounced: holding Right doesn't fetch every backdrop
      var t = '', meta = '', desc = '', prog = '', art = '', series = false, m = null, p = 0, line = '';
      if (it && r && r.d.kind == 'wide') {
        var nn = nowNext(it.id);
        t = it.number + '  ' + it.name;
        meta = nn[0] ? 'Now: ' + esc(nn[0].t) + '<span class="dot">·</span>' + hm(nn[0].s) + ' – ' + hm(nn[0].e) : 'Live channel';
        desc = nn[1] ? 'Next at ' + hm(nn[1].s) + ': ' + nn[1].t : '';
      } else if (it && r && r.d.src == 'cw') {
        t = dispTitle(it.title); art = it.pic; series = it.kind == 'series'; desc = it.desc || '';
        meta = qualityHTML(it.title) + metaHTML(it.year, it.genres, it.mins, 0); m = gxMeta(it.title, it.year, it.genres, it.mins, 0);
        if (it.next) line = (it.next.fresh ? 'New episode  ·  ' : 'Next  ·  ') + seLabel(it.next.season, it.next.ep);
        else { p = pct(it); line = (it.kind == 'series' ? 'S' + it.season.num + ' E' + it.ep.num + '  ·  ' : '') + (it.kind == 'series' && finished(it) ? "You're up to date" : it.len ? fmt(it.len - it.pos) + ' left' : 'Up next'); }
        prog = (it.next ? '' : '<div class="bar"><div style="width:' + p + '%"></div></div>') + esc(line);
      } else if (it) {
        t = dispTitle(it.name); art = pic(it.screenshot_uri); series = +it.is_series == 1; desc = trim(it.description);
        meta = qualityHTML(it.name) + metaHTML(it.year, it.genres_str, it.time, it.rating_imdb); m = gxMeta(it.name, it.year, it.genres_str, it.time, it.rating_imdb); line = it.why || ''; prog = esc(line);
      }
      if (GX.on) gx('bb', { t: t, m: m, p: p, s: line, d: desc });
      else { $('bb-title').textContent = t; $('bb-meta').innerHTML = meta; $('bb-desc').textContent = desc; $('bb-prog').innerHTML = prog; }
      if (it && r && r.d.src == 'cw') { if (it.next) warmEpisode(it, it.next.season, it.next.ep); else warm(it.cmd, it.ep ? it.ep.num : ''); }
      bbTimer = setTimeout(function () { setArt('bb', art, it || {}, series); }, GX.on ? 120 : 240); // art only once you stop: never while keys are coming in
    }, GX.on ? 90 : 160);
  }
  function metaHTML(year, genres, mins, imdb) {
    return (+imdb > 0 ? ['<span class="imdb">IMDb</span>' + (+imdb).toFixed(1)] : []).concat(metaParts(year, genres, mins).map(esc)).join('<span class="dot">·</span>');
  }
  function metaParts(year, genres, mins) {
    var parts = [];
    if (year && +year > 0) parts.push(String(year));
    if (+mins > 0) parts.push(+mins >= 60 ? Math.floor(mins / 60) + 'h ' + (mins % 60) + 'm' : mins + 'm');
    if (genres) parts.push(trim(genres));
    return parts;
  }
  // ---------- backdrop: one 1920 x 1080 canvas behind every screen ----------
  // Composed once per title: the art, then the dark shading the text needs. Screen redraws then copy one picture
  // instead of blending art + gradients (cheaper, no seams).
  // Modes: 'bb' art in the top two thirds (Home/Movies/Series), 'dt' art full height (detail), 'dim' colour only (Guide/Search).
  var BG = { u: '', mode: '', W: 1920, H: 1080, want: null };
  function backdrop(url, mode) {
    if (mode == 'dim') BG.want = null; // a late reply must not paint over Guide or Search
    if (url == BG.u && mode == BG.mode) return;
    BG.u = url; BG.mode = mode;
    if (GX.on) return gx('bg', { u: url || '', m: { bb: 'b', dt: 'a', dim: 'd' }[mode] });
    if (!url) return paintBackdrop(null, mode);
    var img = new Image();
    img.onload = function paint() {
      if (BG.u != url || BG.mode != mode) return;
      if (mode == 'bb' && Date.now() - lastKey < 300) return setTimeout(paint, 300); // a key just came: let it finish first
      paintBackdrop(img, mode);
    };
    img.onerror = function () { img.onerror = null; img.src = url; };
    img.src = via(url);
  }
  function grad(x, x0, y0, x1, y1, stops) {
    var g = x.createLinearGradient(x0, y0, x1, y1);
    for (var i = 0; i < stops.length; i += 2) g.addColorStop(stops[i], stops[i + 1]);
    return g;
  }
  function cover(x, img, w, h) { // like background-size: cover; background-position: center 22%
    var s = Math.max(w / img.width, h / img.height), sw = w / s, sh = h / s;
    x.drawImage(img, (img.width - sw) / 2, (img.height - sh) * 0.22, sw, sh, 0, 0, w, h);
  }
  // The dark shading for text and the fade at the art's edges never change, so each mode's shade is drawn once and kept.
  // A new title is then two copies (art, shade), which keeps the remote responsive.
  var SHADE = {};
  function shade(mode, ah) {
    if (SHADE[mode]) return SHADE[mode];
    var W = BG.W, H = BG.H, c = document.createElement('canvas'), x = c.getContext('2d');
    c.width = W; c.height = H;
    function fill(g, h) { x.fillStyle = g; x.fillRect(0, 0, W, h); }
    if (mode != 'dim') {
      fill(grad(x, 0, 0, W, 0, [0, 'rgba(11,11,13,0.9)', 0.32, 'rgba(11,11,13,0.6)', 0.62, 'rgba(11,11,13,0)']), ah);
      fill(grad(x, 0, 0, 0, ah, [0.55, 'rgba(11,11,13,0)', 1, 'rgba(11,11,13,1)']), ah);
    }
    fill(grad(x, 0, 0, W, 0, [0, 'rgba(11,11,13,0.6)', 0.36, 'rgba(11,11,13,0.4)', 0.7, 'rgba(11,11,13,0.1)', 1, 'rgba(11,11,13,0.1)']), H);
    fill(grad(x, 0, 0, 0, H, [0, 'rgba(11,11,13,0.5)', 0.17, 'rgba(11,11,13,0)', 0.55, 'rgba(11,11,13,0.1)', 1, 'rgba(11,11,13,0.6)']), H);
    if (mode == 'dim') fill('rgba(11,11,13,0.35)', H);
    return (SHADE[mode] = c);
  }
  function paintBackdrop(img, mode) {
    var W = BG.W, H = BG.H, c = $('amb'), x = c.getContext('2d'), ah = mode == 'bb' ? Math.round(H * 2 / 3) : H;
    try {
      x.fillStyle = '#0b0b0d'; x.fillRect(0, 0, W, H);
      if (img && mode == 'dim') { // colour only: a 32 x 18 copy blown up is a free blur
        var t = BG.tiny || (BG.tiny = document.createElement('canvas'));
        t.width = 32; t.height = 18; cover(t.getContext('2d'), img, 32, 18);
        x.globalAlpha = 0.55; x.drawImage(t, 0, 0, W, H); x.globalAlpha = 1;
      } else if (img) cover(x, img, W, ah);
      x.drawImage(shade(mode, ah), 0, 0);
      c.className = 'on';
    } catch (e) { logEv('backdrop ' + e); }
  }
  // TMDB's wide art when it has some, else the provider's own picture.
  function setArt(mode, poster, it, series) {
    var want = BG.want = {};
    if (!poster || !TMDB) return backdrop(poster, mode);
    artFor(it.id, it.title || it.name, it.year, series, function (path) {
      if (BG.want != want) return;
      backdrop(path ? 'http://image.tmdb.org/t/p/w1280' + path : poster, mode);
    });
  }
  function browseKey(c) {
    var b = BR[view]; if (!b) return;
    var r = b.rows[b.ri];
    if (c == K.BACK || c == K.EXIT) return toNav();
    if (!r) { if (c == K.UP) toNav(); return; }
    if (c == K.LEFT) r.idx = Math.max(0, r.idx - 1);
    else if (c == K.RIGHT) r.idx = Math.min(r.items.length - 1, r.idx + 1);
    else if (c == K.UP) { if (b.ri == 0) return toNav(); b.ri--; }
    else if (c == K.DOWN) b.ri = Math.min(b.rows.length - 1, b.ri + 1);
    else if (c == K.PG_DOWN) r.idx = Math.min(r.items.length - 1, r.idx + 7);
    else if (c == K.PG_UP) r.idx = Math.max(0, r.idx - 7);
    else if (c == K.RED && r.d.src == 'cw' && r.items[r.idx]) { dropResume(r.items[r.idx].key); persist(); toast('Removed from Continue Watching'); syncLocalRows(b); }
    else if (c == K.RED && r.d.src == 'mylist' && r.items[r.idx]) { toggleList(r.items[r.idx]); syncLocalRows(b); }
    else if (c == K.OK && r.items[r.idx]) {
      var it = r.items[r.idx];
      if (r.d.src == 'cw' && it.next) return playNextOf(it);
      if (r.d.src == 'cw') return resume(it);
      if (r.d.kind == 'wide') return playChannel(it, D.ch);
      return openDetail(it);
    }
    paintFocus(b);
  }

  // ---------- Movies / Series library: categories on the left, a poster grid you scroll down ----------
  // Only the 18 cards on screen exist; moving rebinds them, so memory stays flat however far down you go.
  var LB = { t: '', cats: [], cat: 0, li: 1, cs: 0, area: 'grid', sort: 0, key: '', items: [], page: 0, done: false, total: 0, busy: false, pend: false,
    fi: 0, top: 0, timer: 0, bg: 0, cards: null, state: {} };
  var LB_SORT = [{ id: 'added', n: 'Newest' }, { id: 'name', n: 'A–Z' }, { id: 'top', n: 'Most watched' }], LB_COLS = 6, LB_X = 230, LB_Y = 328;
  var LIBROW = { d: { kind: 'poster', src: 'cat' } }; // so cardHTML draws grid cards like row posters
  function enterLib(t) {
    if (!D.cats) { toast('Loading…', 1500); return loadCats(function () { if (view == t) enterLib(t); }); }
    if (!LB.cards) {
      LB.cards = [];
      for (var i = 0; i < LB_COLS * 3; i++) {
        var c = div('card');
        c.style.left = (20 + (i % LB_COLS) * LB_X) + 'px'; c.style.top = (20 + Math.floor(i / LB_COLS) * LB_Y) + 'px';
        $('lb-grid').appendChild(c); LB.cards.push(c);
      }
    }
    if (LB.t != t) { // each tab keeps its own category and sort
      if (LB.t) LB.state[LB.t] = { id: LB.cats[LB.cat] && LB.cats[LB.cat].id, sort: LB.sort };
      var s = LB.state[t] || {};
      LB.t = t; LB.cats = byTaste(t == 'movies' ? movieCats() : seriesCats()); LB.cat = 0; LB.sort = s.sort || 0; LB.area = 'grid'; LB.names = LB.cats.map(function (c) { return nice(c.title); });
      for (var j = 0; j < LB.cats.length; j++) if (LB.cats[j].id == s.id) LB.cat = j;
      LB.li = LB.cat + 1;
      libReset(0);
    }
    renderLib();
  }
  function libReset(delay) { // new category or sort: start over, after a short pause so holding Down doesn't load every category
    var cat = LB.cats[LB.cat];
    LB.key = LB.t + ':' + (cat && cat.id) + ':' + LB.sort + ':' + (LB.gen = (LB.gen || 0) + 1); LB.items = []; LB.page = 0; LB.total = 0; LB.busy = false; LB.fi = 0;
    LB.done = !cat; LB.pend = true;
    clearTimeout(LB.timer);
    LB.timer = setTimeout(function () { LB.pend = false; libLoad(); }, delay);
  }
  function libLoad() {
    if (!ready || LB.busy || LB.done || LB.pend) return;
    var key = LB.key;
    LB.busy = true;
    api.load({ type: 'vod', action: 'get_ordered_list', category: LB.cats[LB.cat].id, sortby: LB_SORT[LB.sort].id, movie_id: 0, season_id: 0, episode_id: 0, p: LB.page + 1 }, function (res) {
      if (key != LB.key) return; // you moved on to another category meanwhile
      LB.busy = false;
      if (!res) return;
      LB.page++;
      LB.total = res ? +res.total_items || 0 : 0;
      LB.done = !res || !res.data || !res.data.length || LB.page * (+res.max_page_items || 14) >= LB.total;
      LB.items = LB.items.concat(((res && res.data) || []));
      wantPics((res && res.data) || []);
      if (view == LB.t) renderLib();
    });
  }
  function renderLib() {
    var cats = LB.cats, rows = cats.length + 1, h = '', i, foc;
    LB.cs = clamp(LB.cs, LB.li - 11, LB.li); LB.cs = clamp(LB.cs, 0, Math.max(0, rows - 12));
    for (i = LB.cs; i < Math.min(rows, LB.cs + 12); i++) { // 12 fit whole; a 13th would show cut in half
      foc = i == LB.li && LB.area == 'cats' && !navFocus ? ' focus' : '';
      h += i == 0 ? '<div class="gn lsort' + foc + '">Sort: ' + LB_SORT[LB.sort].n + '</div>'
        : '<div class="gn ell' + (foc || (i - 1 == LB.cat ? ' sel' : '')) + '">' + esc(nice(cats[i - 1].title)) + '</div>';
    }
    if (!GX.on) $('lb-cats').innerHTML = h;
    var n = LB.items.length;
    LB.fi = clamp(LB.fi, 0, Math.max(0, n - 1));
    LB.top = clamp(Math.floor(LB.fi / LB_COLS) - 1, 0, Math.max(0, Math.ceil(n / LB_COLS) - 2)); // focused row sits second, the row above stays in view
    for (i = 0; i < LB.cards.length && !GX.on; i++) {
      var k = LB.top * LB_COLS + i, it = LB.items[k], c = LB.cards[i];
      if (!it) { c.style.display = 'none'; c.it = null; continue; }
      if (c.it != it) {
        var u = pic(it.screenshot_uri);
        c.it = it; c.innerHTML = cardHTML(LIBROW, it); setPic(c, u); c.style.display = 'block';
      }
      c.className = 'card' + (k == LB.fi && LB.area == 'grid' && !navFocus ? ' focus' : '');
    }
    var cat = cats[LB.cat], f = LB.items[LB.fi];
    var lbl = cat ? nice(cat.title) + (LB.total ? '  ·  ' + String(LB.total).replace(/\B(?=(\d{3})+(?!\d))/g, ',') + ' titles' : '') : '', ttl = f ? dispTitle(f.name) : LB.done ? 'Nothing here yet' : 'Loading…';
    if (GX.on) {
      if (GX.lib !== LB.items) { GX.lib = LB.items; gxList('L', n, function (i) { return gxItem(LB.items[i]); }); }
      gx('lib', { k: LB.key, cats: ['Sort: ' + LB_SORT[LB.sort].n].concat(LB.names), li: LB.li, cat: LB.cat, cs: LB.cs, area: navFocus ? '' : LB.area, top: LB.top, fi: LB.fi, n: n, lbl: lbl, t: ttl, m: f ? gxMeta(f.name, f.year, f.genres_str, f.time, f.rating_imdb) : null });
    }
    $('lb-lbl').textContent = lbl;
    $('lb-title').textContent = ttl;
    $('lb-meta').innerHTML = f ? qualityHTML(f.name) + metaHTML(f.year, f.genres_str, f.time, f.rating_imdb) : '';
    clearTimeout(LB.bg);
    LB.bg = setTimeout(function () { backdrop(f ? pic(f.screenshot_uri) : BG.u, 'dim'); }, 250);
    if (LB.fi >= n - LB_COLS * 3) libLoad(); // keep three rows ahead loaded
  }
  function libKey(c) {
    var n = LB.items.length, col = LB.fi % LB_COLS;
    if (c == K.BACK || c == K.EXIT) {
      if (LB.area == 'cats') return toNav();
      LB.area = 'cats'; LB.li = LB.cat + 1;
    } else if (LB.area == 'cats') {
      if (c == K.UP) { if (LB.li == 0) return toNav(); LB.li--; }
      else if (c == K.DOWN) LB.li = Math.min(LB.cats.length, LB.li + 1);
      else if (c == K.OK && LB.li == 0) { LB.sort = (LB.sort + 1) % LB_SORT.length; libReset(0); }
      else if ((c == K.RIGHT || c == K.OK) && n) LB.area = 'grid';
      if ((c == K.UP || c == K.DOWN) && LB.li > 0 && LB.li - 1 != LB.cat) { LB.cat = LB.li - 1; libReset(350); }
    } else {
      if (c == K.LEFT) { if (col == 0) { LB.area = 'cats'; LB.li = LB.cat + 1; } else LB.fi--; }
      else if (c == K.RIGHT) { if (col < LB_COLS - 1 && LB.fi < n - 1) LB.fi++; }
      else if (c == K.UP) { if (LB.fi < LB_COLS) return toNav(); LB.fi -= LB_COLS; }
      else if (c == K.DOWN) LB.fi = Math.min(n - 1, LB.fi + LB_COLS); // short last row: lands on its last poster
      else if (c == K.PG_DOWN) LB.fi = Math.min(n - 1, LB.fi + LB_COLS * 2);
      else if (c == K.PG_UP) LB.fi = Math.max(0, LB.fi - LB_COLS * 2);
      else if (c == K.RED && LB.items[LB.fi]) toggleList(LB.items[LB.fi]);
      else if (c == K.OK && LB.items[LB.fi]) return openDetail(LB.items[LB.fi]);
    }
    renderLib();
  }

  // ---------- detail ----------
  var DT = { it: null, show: null, series: false, area: 'btns', btns: [], bi: 0, seasons: [], si: 0, eps: [], ei: 0, scroll: 0, from: 'home' };
  function showInfo(it) {
    return { id: it.id, cat: it.category_id, title: it.name, pic: pic(it.screenshot_uri), desc: trim(it.description), year: it.year, genres: it.genres_str, mins: it.time };
  }
  function openDetail(it) {
    if (+it.censored == 1 && !PIN.ok) return askPin(function () { openDetail(it); }); // parental lock: PIN once per wake
    DT.from = view; DT.it = it; DT.show = showInfo(it); DT.series = it.is_series == '1' || it.is_series === 1;
    DT.area = 'btns'; DT.bi = 0; DT.seasons = []; DT.si = 0; DT.eps = []; DT.ei = 0; DT.scroll = 0; DT.vers = null; DT.ver = '';
    DT.loadId = (DT.loadId || 0) + 1; // episodes still coming for the show you left are dropped
    show('detail');
    DT.msg = DT.series ? 'Loading episodes…' : '';
    drawInfo();
    setArt('dt', DT.show.pic, it, DT.series);
    renderDetail();
    if (!DT.series && +it.has_files) vodList(DT.show, 0, 0, function (files) { // versions button: 4K, 1080p, other languages
      if (DT.it != it) return;
      DT.vers = versions(files);
      var old = findResume('v' + it.id), i;
      for (i = 0; i < DT.vers.length; i++) if (old && old.cmd == DT.vers[i].cmd) DT.ver = DT.vers[i].n;
      if (!DT.ver && DT.vers.length) DT.ver = DT.vers[0].n;
      if (view == 'detail') renderDetail();
    });
    if (DT.series) {
      var fails = api.fails;
      vodList(DT.show, 0, 0, function (seasons) {
        if (DT.it != it) return;
        if (!seasons.length && api.fails != fails) return epsFailed();
        DT.seasons = seasons.filter(function (s) { return s.is_season; }).map(seasonInfo);
        var r = findResume('v' + DT.show.id);
        for (var i = 0; i < DT.seasons.length; i++) if (r && r.season.id == DT.seasons[i].id) DT.si = i;
        loadSeason();
      });
    }
  }
  function drawInfo() {
    var it = DT.it;
    $('dt-title').textContent = dispTitle(it.name);
    $('dt-meta').innerHTML = qualityHTML(it.name) + metaHTML(it.year, it.genres_str, it.time, it.rating_imdb);
    $('dt-desc').textContent = trim(it.description);
    $('dt-cast').textContent = trim(it.actors) ? 'Starring ' + trim(it.actors) : '';
    $('dt-eps').className = DT.series ? 'on' : '';
  }
  function epsMsg(t) { DT.msg = t; renderDetail(); }
  function epsFailed() { epsMsg('Couldn’t load the episodes. Press Back and open it again.'); }
  function loadSeason() {
    var s = DT.seasons[DT.si];
    if (!s) return epsMsg('No episodes found');
    DT.eps = []; epsMsg('Loading episodes…');
    var token = DT.loadId = (DT.loadId || 0) + 1, r = findResume('v' + DT.show.id), picked = false;
    var P0 = { type: 'vod', action: 'get_ordered_list', category: DT.show.cat, movie_id: DT.show.id, season_id: s.id, episode_id: 0 };
    function page(p, cb) {
      var q = {}; for (var k in P0) q[k] = P0[k]; q.p = p;
      api.load(q, function (res) {
        if (DT.loadId != token) return;
        if (!res && !DT.eps.length) return epsFailed();
        cb(((res && res.data) || []).filter(function (e) { return e.is_episode; }).map(function (e) { return { id: e.id, num: e.series_number, name: trim(e.series_name || e.name) }; }),
          res ? +res.total_items || 0 : 0, res ? +res.max_page_items || 14 : 14);
      });
    }
    function add(list, newestFirst) {
      DT.eps = DT.eps.concat(newestFirst ? list.reverse() : list);
      for (var i = 0; i < DT.eps.length && !picked && DT.area != 'eps'; i++) if (r && r.ep.id == DT.eps[i].id) { DT.ei = i; picked = true; }
      if (view == 'detail') renderDetail();
    }
    // Daily shows have 1000+ episodes: list them newest first, loading from the last page back so the panel fills at once.
    page(1, function (first, total, per) {
      var pages = Math.ceil(total / per), newest = total > 60, p = newest ? pages : 2, max = 60;
      DT.ei = 0;
      if (!newest || pages <= 1) add(first, newest);
      (function more() {
        if (newest && pages - p >= max) return; // shortcut: only the newest 60 pages (840 episodes) are listed
        if (newest ? p < 2 : p > pages || p > max) { if (newest) add(first, true); return; }
        page(p, function (list) { add(list, newest); p += newest ? -1 : 1; more(); });
      })();
    });
  }
  // Provider episode names look like "45m | Wed, Oct 21 | The birth of Sunheri and Dhara".
  function epParts(name) {
    var p = name.split('|');
    if (p.length >= 3) return { t: trim(p.slice(2).join('|')), s: trim(p[0]) + '  ·  ' + trim(p[1]) };
    if (p.length == 2 && /^\s*\d+\s*m(in)?\s*$/i.test(p[0])) return { t: trim(p[1]).replace(/\s+,/g, ','), s: trim(p[0]) }; // daily serials: "22m | Tuesday, Oct 27"
    return /^\s*\d+\s*m(in)?\s*$/i.test(name) ? { t: '', s: trim(name) } : { t: name, s: '' }; // anime episodes are named just "23m"
  }
  function seLabel(season, ep) { var t = epParts(ep.name).t; return 'S' + season.num + ':E' + ep.num + (t ? '  ·  ' + t : ''); }
  function renderDetail() {
    var rec = findResume('v' + DT.show.id), b = [];
    if (DT.series && rec && rec.next) b.push({ id: 'play', label: 'Play S' + rec.next.season.num + ':E' + rec.next.ep.num });
    else if (DT.series) b.push({ id: 'play', label: rec ? 'Resume S' + rec.season.num + ':E' + rec.ep.num : (DT.eps.length > 60 ? 'Play Latest' : 'Play') + (DT.eps.length ? ' S' + DT.seasons[DT.si].num + ':E' + DT.eps[0].num : '') });
    else b.push({ id: 'play', label: rec && rec.pos > 30 ? 'Resume ' + fmt(rec.pos) : 'Play' });
    if (rec && rec.pos > 30 && !(DT.series && rec.next)) b.push({ id: 'restart', label: 'Start Over' });
    var listed = inList(DT.show.id);
    b.push({ id: 'list', label: 'My List', icon: listed ? ICON.check : ICON.plus });
    if (DT.vers && DT.vers.length > 1) b.push({ id: 'ver', label: DT.ver });
    if (DT.it && DT.it.why) b.push({ id: 'no', label: 'Not for me' });
    if (TMDB && TRAILERS) b.push({ id: 'trailer', label: 'Trailer' });
    DT.btns = b; DT.bi = Math.min(DT.bi, b.length - 1);
    if (GX.on) gx('dt', { t: dispTitle(DT.it.name), m: gxMeta(DT.it.name, DT.it.year, DT.it.genres_str, DT.it.time, DT.it.rating_imdb), d: trim(DT.it.description), c: trim(DT.it.actors) ? 'Starring ' + trim(DT.it.actors) : '',
      b: b.map(function (x) { return [x.label, x.id == 'play' ? 'play' : x.id == 'list' ? (listed ? 'check' : 'plus') : '']; }), f: DT.area == 'btns' ? DT.bi : -1, ser: DT.series ? 1 : 0 });
    else $('dt-btns').innerHTML = b.map(function (x, i) {
      return '<div class="btn' + (DT.area == 'btns' && DT.bi == i ? ' focus' : '') + '">' + (x.id == 'play' ? ICON.play : x.icon || '') + esc(x.label) + '</div>';
    }).join('');
    var v = DT.series ? rec && !rec.next && rec : DT.vers && (DT.vers.filter(function (x) { return x.n == DT.ver; })[0] || DT.vers[0]);
    var we = DT.series && (DT.area == 'eps' ? DT.eps[DT.ei] : !rec && DT.eps[0]); // the episode OK would start
    if (we) warmEpisode(DT.show, DT.seasons[DT.si], we);
    else if (v) warm(v.cmd, DT.series ? rec.ep.num : '');
    else if (rec && rec.next) warmEpisode(rec, rec.next.season, rec.next.ep);
    if (!DT.series) return;
    var s = DT.seasons[DT.si];
    $('dt-season').className = DT.area == 'season' ? 'focus' : '';
    $('dt-season').innerHTML = s ? (DT.seasons.length > 1 ? '<span class="ar">‹</span>' : '') + esc(s.name || 'Season ' + s.num) + (DT.seasons.length > 1 ? '<span class="ar">›</span>' : '') : '';
    DT.scroll = clamp(DT.scroll, DT.ei - 5, DT.ei); // six fit whole
    DT.scroll = clamp(DT.scroll, 0, Math.max(0, DT.eps.length - 6));
    if (GX.on) {
      if (GX.eps !== DT.eps) { // more episodes: only the new ones are sent
        var from = GX.n && DT.eps.length > GX.n && GX.eps && GX.eps[0] === DT.eps[0] ? GX.n : 0;
        GX.eps = DT.eps; GX.n = DT.eps.length; gxList('E', GX.n, function (i) { var l = epLine(DT.eps[i], rec); return [l.t, l.s, l.p]; }, from);
      }
      return gx('eps', { k: DT.show.id + ':' + (s ? s.id : ''), s: s ? s.name || 'Season ' + s.num : '', sn: DT.seasons.length > 1 ? 1 : 0, sf: DT.area == 'season' ? 1 : 0, n: DT.eps.length, ei: DT.ei, top: DT.scroll, on: DT.area == 'eps' ? 1 : 0, msg: DT.msg });
    }
    if (!DT.eps.length) { $('dt-list-in').innerHTML = '<div class="empty">' + esc(DT.msg) + '</div>'; return; }
    var h = '';
    for (var i = DT.scroll; i < Math.min(DT.eps.length, DT.scroll + 8); i++) {
      var l = epLine(DT.eps[i], rec);
      h += '<div class="ep' + (DT.area == 'eps' && DT.ei == i ? ' focus' : '') + '"><div class="ep-t ell">' + esc(l.t) + '</div><div class="ep-s ell">' + esc(l.s) + '</div>' +
        (l.p ? '<div class="bar"><div style="width:' + l.p + '%"></div></div>' : '') + '</div>';
    }
    $('dt-list-in').innerHTML = h;
  }
  function epLine(e, rec) { // an episode in the list: title, line below, seen %
    var p = epParts(e.name), mine = rec && rec.ep.id == e.id, t = p.t || 'Episode ' + e.num;
    return { t: (/^episode\s*\d+$/i.test(t) ? '' : e.num + '.  ') + t, s: mine ? (rec.pos ? fmt(rec.len - rec.pos) + ' left' : 'Up next') + (p.s ? '  ·  ' + p.s : '') : p.s, p: mine && rec.len ? pct(rec) : 0 };
  }
  function detailKey(c) {
    if (c == K.BACK || c == K.EXIT) return show(DT.from);
    if (DT.area == 'btns') {
      if (c == K.LEFT) DT.bi = Math.max(0, DT.bi - 1);
      else if (c == K.RIGHT) { if (DT.bi < DT.btns.length - 1) DT.bi++; else if (DT.series && DT.eps.length) DT.area = 'eps'; }
      else if (c == K.OK && DT.btns[DT.bi].id == 'list') toggleList(DT.it);
      else if (c == K.OK && DT.btns[DT.bi].id == 'no') return notForMe(DT.it);
      else if (c == K.OK && DT.btns[DT.bi].id == 'ver') DT.ver = nextVer(DT.vers, DT.ver).n;
      else if (c == K.OK && DT.btns[DT.bi].id == 'trailer') return playTrailer(DT.it, DT.series);
      else if (c == K.OK) return detailPlay(DT.btns[DT.bi].id == 'restart');
    } else if (DT.area == 'eps') {
      if (c == K.UP) { if (DT.ei > 0) DT.ei--; else if (DT.seasons.length > 1) DT.area = 'season'; }
      else if (c == K.DOWN) DT.ei = Math.min(DT.eps.length - 1, DT.ei + 1);
      else if (c == K.PG_DOWN) DT.ei = Math.min(DT.eps.length - 1, DT.ei + 7);
      else if (c == K.PG_UP) DT.ei = Math.max(0, DT.ei - 7);
      else if (c == K.LEFT) DT.area = 'btns';
      else if (c == K.OK) return playEpisode(DT.seasons[DT.si], DT.eps[DT.ei]);
    } else if (DT.area == 'season') {
      if (c == K.DOWN && DT.eps.length) DT.area = 'eps';
      else if (c == K.LEFT || c == K.RIGHT) {
        var si = clamp(DT.si + (c == K.LEFT ? -1 : 1), 0, DT.seasons.length - 1);
        if (si != DT.si) { DT.si = si; DT.scroll = 0; loadSeason(); return; }
      } else if (c == K.UP) DT.area = 'btns';
    }
    renderDetail();
  }
  function detailPlay(restart) {
    var rec = findResume('v' + DT.show.id);
    if (!DT.series) return playMovie(DT.it, DT.show, restart);
    if (rec && rec.next) return playNextOf(rec);
    if (rec) {
      if (restart) rec.pos = 0;
      return resume(rec);
    }
    if (DT.eps.length) return playEpisode(DT.seasons[DT.si], DT.eps[0]);
    toast('Episodes are still loading');
  }
  function playEpisode(season, ep) {
    resolveEpisode(DT.show, season, ep, function (rec) {
      var old = findResume(rec.key);
      playVod(rec, old && old.ep && old.ep.id == rec.ep.id ? old.pos : 0);
    });
  }

  // ---------- catalogue lookups (series: show -> seasons -> episodes -> files) ----------
  function vodList(show, season, ep, cb) {
    api.loadAll({ type: 'vod', action: 'get_ordered_list', category: show.cat, movie_id: show.id, season_id: season || 0, episode_id: ep || 0 }, cb);
  }
  // create_link takes a file by id only: some rows list a raw storage URL as cmd, and sending that back gets nothing_to_play.
  // File names read "English / Excellent quality (1080)" -> "1080p · English"; two alike get a number.
  function versions(items) {
    var seen = {};
    return items.filter(function (f) { return f.is_file; }).map(function (f) {
      var m = /^\s*(.*?)\s*\/.*\(([^)]+)\)\s*$/.exec(f.name || ''), n = m ? (/^\d+$/.test(m[2]) ? m[2] + 'p' : m[2]) + (m[1] ? '  ·  ' + m[1] : '') : trim(f.name) || 'Version';
      seen[n] = (seen[n] || 0) + 1;
      return { cmd: '/media/file_' + f.id + '.mpg', n: seen[n] > 1 ? n + ' (' + seen[n] + ')' : n };
    });
  }
  function nextVer(vers, n) { for (var i = 0; i < vers.length; i++) if (vers[i].n == n) return vers[(i + 1) % vers.length]; return vers[0]; }
  // Play the version called want (else the first); the others are the fallbacks in tryNextFile. rec.ver carries your pick to the next episode.
  function setVer(rec, vers, want) {
    var v = vers.filter(function (x) { return x.n == want; })[0] || vers[0];
    rec.vers = vers; rec.ver = want || ''; rec.cmd = v.cmd;
    rec.alts = vers.filter(function (x) { return x != v; }).map(function (x) { return x.cmd; });
  }
  function seasonInfo(s) { return { id: s.id, num: s.season_number, name: trim(s.name) }; }
  function baseRec(show) {
    return { key: 'v' + show.id, id: show.id, cat: show.cat, title: show.title, pic: show.pic, desc: show.desc, year: show.year, genres: show.genres, mins: show.mins, pos: 0, len: 0 };
  }
  // rec = what Continue Watching stores; cmd is the file's /media/file_N.mpg, re-linked on every play.
  function resolveEpisode(show, season, ep, cb) {
    var from = view, ask = P.want = {};
    if (WARM.rec && WARM.ep == ep.id && Date.now() - WARM.t < 9 * 60e3) return cb(WARM.rec);
    toast('Loading…', 1500);
    vodList(show, season.id, ep.id, function (files) {
      if (view != from || P.want != ask) return; // you left while it loaded
      var rec = episodeRec(show, season, ep, files);
      if (!rec) return toast("Can't find this episode's video");
      cb(rec);
    });
  }
  function episodeRec(show, season, ep, files) {
    var vers = versions(files), old = findResume('v' + show.id), rec = baseRec(show);
    if (!vers.length) return null;
    rec.kind = 'series'; rec.season = season; rec.ep = ep; setVer(rec, vers, old && old.ver);
    return rec;
  }
  function playMovie(it, show, restart) {
    var done = function (vers) {
      var rec = baseRec(show), old = findResume(rec.key);
      rec.kind = 'movie'; setVer(rec, vers.length ? vers : [{ cmd: it.cmd, n: '' }], DT.ver);
      playVod(rec, old && !restart ? old.pos : 0);
    };
    if (!+it.has_files) return done([]);
    if (DT.vers) return done(DT.vers);
    var from = view, ask = P.want = {};
    toast('Loading…', 1500);
    vodList(show, 0, 0, function (files) { if (view == from && P.want == ask) done(versions(files)); });
  }
  function epInfo(e) { return e ? { id: e.id, num: e.series_number, name: trim(e.series_name || e.name) } : null; }
  // The episode after afterId in a season (or its first when afterId is null); cb(ep) or cb(null).
  // Scans from the last page back: daily shows have 1000+ episodes and you're usually near the newest.
  function epAfter(show, seasonId, afterId, cb) {
    var q = { type: 'vod', action: 'get_ordered_list', category: show.cat, movie_id: show.id, season_id: seasonId, episode_id: 0 };
    function page(p, f) {
      q.p = p;
      api.load(q, function (res) {
        f(((res && res.data) || []).filter(function (e) { return e.is_episode; }), res ? +res.total_items || 0 : 0, res ? +res.max_page_items || 14 : 14);
      });
    }
    page(1, function (first, total, per) {
      if (!afterId) return cb(epInfo(first[0]));
      var pages = Math.max(1, Math.ceil(total / per)), later = null;
      function at(p, list) {
        for (var i = 0; i < list.length; i++) if (list[i].id == afterId) return cb(epInfo(list[i + 1] || (later && later[0])));
        if (p <= 1 || pages - p >= 80) return cb(null); // shortcut: gives up 80 pages (~1100 episodes) back from the newest
        later = list;
        if (p - 1 == 1) at(1, first); else page(p - 1, function (l) { at(p - 1, l); });
      }
      if (pages == 1) at(1, first); else page(pages, function (l) { at(pages, l); });
    });
  }
  // Next episode in this season, else the first of the next season; cb(season, ep) or cb(null).
  function nextEpisode(rec, cb) {
    var show = { id: rec.id, cat: rec.cat };
    epAfter(show, rec.season.id, rec.ep.id, function (ep) {
      if (ep) return cb(rec.season, ep);
      vodList(show, 0, 0, function (seasons) {
        seasons = seasons.filter(function (s) { return s.is_season; });
        var si = -1;
        for (var i = 0; i < seasons.length; i++) if (seasons[i].id == rec.season.id) si = i;
        var s = si >= 0 && seasons[si + 1];
        if (!s) return cb(null);
        epAfter(show, s.id, null, function (e) { cb(e && seasonInfo(s), e); });
      });
    });
  }
  // Continue a title: something you finished starts over, and a version that failed last time gets another chance.
  function resume(rec) {
    if (rec.vers && rec.vers.length) setVer(rec, rec.vers, rec.ver);
    playVod(rec, finished(rec) ? 0 : rec.pos);
  }
  function finished(r) { return r.len > 0 && r.pos > r.len - Math.max(60, r.len * 0.04); }
  // Shows you're up to date on: look for a newer episode at most every 3 hours (daily serials add one a day).
  var NE = { busy: false };
  function checkNewEpisodes() {
    if (!ready || NE.busy) return;
    var todo = store.resume.filter(function (r) { return r.kind == 'series' && finished(r) && Date.now() - (r.chk || 0) > 3 * 3600e3; }).slice(0, 5);
    if (!todo.length) return;
    NE.busy = true;
    (function next() {
      var r = todo.shift();
      if (!r) { NE.busy = false; persist(); return refresh(); }
      r.chk = Date.now();
      var fails = api.fails;
      nextEpisode(r, function (season, ep) {
        if (!ep && api.fails != fails) return next(); // couldn't ask: keep what we knew
        if (ep) { r.next = { season: season, ep: ep, fresh: !!r.waiting }; r.waiting = false; } else { r.next = null; r.waiting = true; }
        next();
      });
    })();
  }
  function playNextOf(rec) {
    resolveEpisode(rec, rec.next.season, rec.next.ep, function (n) { putResume(n); persist(); playVod(n, 0); });
  }

  // ---------- Live TV ----------
  var LV = { gi: 0, area: 'list', ci: 0, gs: 0, cs: 0 };
  function enterLive() {
    if (!LV.init) { LV.init = true; LV.gi = store.fav.length ? 0 : 1; } // open on Favourites once you have some
    loadChannels(); loadEpg();
    loadGenres(function () { if (view == 'live') renderLive(); });
    renderLive();
  }
  var FAV_GENRE = { id: 'fav', title: '★ Favourites' }; // always first, so genre positions don't shift when you add one
  function lvGenres() { return [FAV_GENRE].concat(D.genres || []); }
  function lvGenre() { return lvGenres()[LV.gi]; }
  function isFav(ch) { return store.fav.indexOf(ch.id) >= 0; }
  function toggleFav(ch) {
    var on = isFav(ch);
    store.fav = on ? store.fav.filter(function (id) { return id != ch.id; }) : store.fav.concat([ch.id]);
    persist();
    toast(on ? 'Removed from Favourites' : '★ Added to Favourites');
  }
  function renderLive() {
    var gs = lvGenres(), g = lvGenre(), list = chList(g && g.id), playingId = P.on && P.live && P.ch ? P.ch.id : store.lastCh;
    LV.gs = clamp(LV.gs, LV.gi - 11, LV.gi); LV.gs = clamp(LV.gs, 0, Math.max(0, gs.length - 12));
    LV.ci = clamp(LV.ci, 0, Math.max(0, list.length - 1));
    LV.cs = clamp(LV.cs, LV.ci - 7, LV.ci); LV.cs = clamp(LV.cs, 0, Math.max(0, list.length - 8));
    if (GX.on) return gxLive(gs, g, list, playingId);
    var h = '';
    for (var i = LV.gs; i < Math.min(gs.length, LV.gs + 12); i++)
      h += '<div class="gn ell' + (i == LV.gi ? (LV.area == 'genres' && !navFocus ? ' focus' : ' sel') : '') + '">' + esc(gs[i].title) + '</div>';
    $('lv-genres').innerHTML = h || '<div class="empty">Loading…</div>';
    h = '';
    for (i = LV.cs; i < Math.min(list.length, LV.cs + 9); i++) {
      var c = list[i], nn = nowNext(c.id);
      h += '<div class="chr' + (i == LV.ci && LV.area == 'list' && !navFocus ? ' focus' : '') + (c.id == playingId ? ' playing' : '') + '"><div class="n">' + c.number +
        '</div><div class="nm ell">' + (isFav(c) ? '<b class="star">★</b>' : '') + esc(c.name) + '</div><div class="np ell">' + (nn[0] ? esc(nn[0].t) : '') + '</div>' + progBar(nn[0]) + '</div>';
    }
    $('lv-list').innerHTML = h || '<div class="empty">' + lvEmpty(g) + '</div>';
    var fc = list[LV.ci];
    $('lv-info').innerHTML = fc ? progInfo(fc) + '<div class="rm"><span class="red"></span>Red button: ' + (isFav(fc) ? 'remove from' : 'add to') + ' Favourites</div>' : '';
    if (view == 'live' && !P.on) previewSchedule(fc);
  }

  function lvEmpty(g) {
    return g && g.id == 'fav' ? 'No favourites yet. Pick a channel and press the red button to add it here.' :
      g && g.censored ? 'This category is not included in your subscription. Ask your provider to enable it.' : D.ch.length ? 'No channels in this genre' : 'Loading channels…';
  }
  function seen(p) { return p ? clamp((now() - p.s) / (p.e - p.s) * 100, 0, 100) : 0; }
  function chRows(l, from, to, playingId) { // number, name, favourite, on now, how far, playing
    return l.slice(from, to).map(function (c) { var p = nowNext(c.id)[0]; return [String(c.number), c.name, isFav(c) ? 1 : 0, p ? p.t : '', Math.round(seen(p)), c.id == playingId ? 1 : 0]; });
  }
  function gxLive(gs, g, list, playingId) {
    var from = Math.max(0, LV.cs - 9), rows = chRows(list, from, LV.cs + 18, playingId), nn, fc = list[LV.ci], info = null; // the ones you can scroll to with one key are there already
    if (fc) {
      nn = nowNext(fc.id);
      info = { t: nn[0] ? nn[0].t : fc.name, tm: nn[0] ? hm(nn[0].s) + ' – ' + hm(nn[0].e) : D.epgT ? 'No guide information' : 'Loading guide…', none: nn[0] ? 0 : 1, p: Math.round(seen(nn[0])), d: nn[0] && nn[0].d || '',
        nt: nn[1] ? nn[1].t : '', ntm: nn[1] ? hm(nn[1].s) + ' – ' + hm(nn[1].e) : '', fav: 'Red button: ' + (isFav(fc) ? 'remove from' : 'add to') + ' Favourites' };
    }
    gx('lv', { g: gs.map(function (x) { return x.title; }), gi: LV.gi, gs: LV.gs, area: navFocus ? '' : LV.area, k: String(g && g.id), ci: LV.ci, cs: LV.cs, from: from, r: rows, empty: list.length ? '' : lvEmpty(g), i: info });
    if (view == 'live' && !P.on) previewSchedule(fc);
  }

  // ---------- Live TV preview: the focused channel plays in a window beside the list ----------
  // #ui is see-through in Live TV; #lv-prev is a hole whose huge box-shadow paints the rest of the screen.
  var PV = { on: false, ch: null, timer: 0, want: null }, PREV = { x: 1224, y: 160, w: 600, h: 338 };
  function previewSet() { // SetViewport takes video-output pixels: 2160p output is 2x this 1080p layout
    var m = /(\d+)[pi]/.exec(stb.RDir('vmode') || ''), f = (m ? +m[1] : 1080) / 1080; // vmode "3840x2160p60" -> 2160 / 1080 = 2
    stb.SetPIG(1, -1, -1, -1); // after Play: enables the video layer (as in the 13:43 test), then shrink it
    stb.SetViewport(Math.round(PREV.w * f), Math.round(PREV.h * f), Math.round(PREV.x * f), Math.round(PREV.y * f));
  }
  function previewMsg(t) { gx('lvm', t.replace(/&#\d+; ?/, '')); $('lv-prev').innerHTML = t ? '<div class="msg">' + t + '</div>' : ''; }
  var PREVIEW = true;
  function previewSchedule(ch) {
    clearTimeout(PV.timer);
    PV.want = ch;
    if (!PREVIEW) return previewMsg(ch ? 'Press OK to watch' : '');
    if (!ch) { if (PV.on) previewStop(); return previewMsg(''); } // empty genre: stop the old stream, clear "Loading…"
    if (PV.on && PV.ch && PV.ch.id == ch.id) return;
    if (ch.censored == 1 && !PIN.ok) { if (PV.on) previewStop(); return previewMsg('&#128274; Press OK and enter the PIN'); }
    previewMsg('Loading…'); liveNear(ch);
    PV.timer = setTimeout(function () { previewPlay(ch, false); }, 700); // wait until focus rests, so scrolling the list doesn't start every stream
  }
  function previewPlay(ch, direct) {
    liveLink(ch, direct, function () { return view == 'live' && !P.on && PV.want == ch; }, function (url) {
      if (!url) return previewMsg('Can’t play this channel');
      if (!playerReady) { stb.InitPlayer(); stb.SetTopWin(0); stb.SetAspect(0x10); stb.SetLoop(0); playerReady = true; }
      stb.Play(url || ch.cmd); // Play resets the video window, so size it afterwards (and again on event 4)
      PV.on = true; PV.ch = ch; PV.own = url.indexOf(LIVE) >= 0;
      previewSet(); setTimeout(previewSet, 400);
      setTimeout(function () { if (PV.on && PV.ch == ch) previewMsg(''); }, 1500);
    });
  }
  function previewDead() { // the stream in the window ended or never opened: OK must open it afresh, not show a dead picture
    var ch = PV.ch, own = PV.own;
    stb.Stop(); liveEnd(); PV.on = PV.own = false; PV.ch = null;
    if (own && view == 'live' && ch && PV.want == ch) return previewPlay(ch, true); // once more, without the helper
    if (view == 'live') previewMsg('Not playing. Press OK to try again');
  }
  function previewStop() {
    clearTimeout(PV.timer); PV.want = null;
    if (PV.on && !P.on) { stb.Stop(); liveEnd(); }
    PV.on = false; PV.ch = null;
  }

  // ---------- parental PIN for adult channels (asked once per wake) ----------
  var PIN = { on: false, ok: false, code: '0000', buf: '', then: null, bad: 0, until: 0 };
  function askPin(then) {
    PIN.on = true; PIN.buf = ''; PIN.then = then;
    drawPin('Enter your parental PIN');
  }
  function drawPin(msg) {
    over('pin', { n: PIN.buf.length, t: msg });
    var d = '';
    for (var i = 0; i < 4; i++) d += '<span' + (i < PIN.buf.length ? ' class="f"' : '') + '></span>';
    $('pin').innerHTML = '<div class="pin-t">' + esc(msg) + '</div><div class="pin-d">' + d + '</div><div class="pin-h">Number buttons · Back to cancel</div>';
  }
  function pinKey(c) {
    if (c == K.BACK || c == K.EXIT) { PIN.on = false; over('pin', null); return; }
    if (c < 48 || c > 57) return;
    if (Date.now() < PIN.until) return drawPin('Too many wrong tries. Wait a minute');
    PIN.buf += String.fromCharCode(c);
    if (PIN.buf.length < 4) return drawPin('Enter your parental PIN');
    if (PIN.buf == PIN.code) {
      PIN.ok = true; PIN.on = false; PIN.bad = 0; over('pin', null);
      if (PIN.then) PIN.then();
      if (view == 'live') renderLive();
    } else {
      PIN.buf = '';
      if (++PIN.bad % 5 == 0) PIN.until = Date.now() + 60e3; // the phone page could otherwise try all 10,000
      drawPin(PIN.bad % 5 ? 'Wrong PIN, try again' : 'Too many wrong tries. Wait a minute');
    }
  }
  function progBar(p) { return p ? '<div class="pb"><div style="width:' + seen(p) + '%"></div></div>' : ''; }
  function progInfo(c) {
    var nn = nowNext(c.id), h = '';
    if (nn[0]) {
      var p = nn[0], f = seen(p);
      h += '<div class="lbl">NOW</div><div class="pt">' + esc(p.t) + '</div><div class="ptime">' + hm(p.s) + ' – ' + hm(p.e) + '</div>' +
        '<div class="bar"><div style="width:' + f + '%"></div></div>' + (p.d ? '<div class="pdesc">' + esc(p.d) + '</div>' : '');
    } else h += '<div class="lbl dim">NOW</div><div class="pt">' + esc(c.name) + '</div><div class="ptime">' + (D.epgT ? 'No guide information' : 'Loading guide…') + '</div>';
    if (nn[1]) h += '<div class="gap"></div><div class="lbl dim">NEXT</div><div class="pt">' + esc(nn[1].t) + '</div><div class="ptime">' + hm(nn[1].s) + ' – ' + hm(nn[1].e) + '</div>';
    return h;
  }
  function liveKey(c) {
    var list = chList(lvGenre() && lvGenre().id), ng = lvGenres().length;
    if (c == K.BACK || c == K.EXIT) return toNav();
    if (c == K.RED && LV.area == 'list' && list[LV.ci]) { toggleFav(list[LV.ci]); return renderLive(); }
    if (LV.area == 'genres') {
      if (c == K.UP) { if (LV.gi == 0) return toNav(); LV.gi--; LV.ci = 0; }
      else if (c == K.DOWN) { LV.gi = Math.min(ng - 1, LV.gi + 1); LV.ci = 0; }
      else if (c == K.RIGHT || c == K.OK) LV.area = 'list';
    } else {
      if (c == K.UP) { if (LV.ci == 0) return toNav(); LV.ci--; }
      else if (c == K.DOWN) LV.ci = Math.min(list.length - 1, LV.ci + 1);
      else if (c == K.PG_DOWN) LV.ci = Math.min(list.length - 1, LV.ci + 8);
      else if (c == K.PG_UP) LV.ci = Math.max(0, LV.ci - 8);
      else if (c == K.LEFT) LV.area = 'genres';
      else if (c == K.OK && list[LV.ci]) return playChannel(list[LV.ci], list);
    }
    renderLive();
  }

  // ---------- Guide (EPG grid: 2 hours across, 8 channels down) ----------
  var GW = 1368, GSPAN = 7200, PPS = GW / GSPAN; // pixels per second
  var GD = { ri: 0, rs: 0, start: 0, t: 0 };
  function enterGuide() {
    loadChannels();
    var slot = Math.floor(now() / 1800) * 1800;
    if (!GD.start || GD.start < slot) { GD.start = slot; GD.t = now(); }
    var last = D.byId[store.lastCh];
    if (last && !GD.moved) GD.ri = D.ch.indexOf(last);
    renderGuide();
    loadEpg(function () { if (view == 'guide') renderGuide(); });
  }
  function rowProgs(c) {
    var out = [], end = GD.start + GSPAN, p = progs(c.id);
    for (var i = 0; i < p.length; i++) if (p[i].e > GD.start && p[i].s < end) out.push(p[i]);
    return out;
  }
  function remAt(chId, p) { for (var i = 0; i < store.rem.length; i++) if (store.rem[i].ch == chId && store.rem[i].s == p.s) return i; return -1; }
  function toggleRem(ch, p) {
    var i = remAt(ch.id, p);
    if (i >= 0) store.rem.splice(i, 1); else store.rem.push({ ch: ch.id, s: p.s, e: p.e, t: p.t });
    persist();
    toast(i >= 0 ? 'Reminder removed' : 'I’ll remind you at ' + hm(p.s));
  }
  // The reminder card: shows a minute before the start, on any screen or over a film. While the box sleeps it waits; a show that has ended is dropped.
  var RM = { on: false, r: null, timer: 0 };
  function dueRem(list, t) { for (var i = 0; i < list.length; i++) if (list[i].s - 60 <= t && list[i].e > t) return list[i]; return null; }
  function remTick() {
    var t = now(), keep = store.rem.filter(function (r) { return r.e > t; }), r = dueRem(keep.filter(function (x) { return D.byId[x.ch]; }), t); // a channel that is gone must not hold up the others
    if (keep.length != store.rem.length) { store.rem = keep; persist(); }
    if (!r || standby || RM.on || UN.on || PIN.on) return;
    store.rem = keep.filter(function (x) { return x != r; }); persist();
    if (P.on && P.live && P.ch.id == r.ch) return toast(r.t + ' is starting');
    ssStop(); lastKey = Date.now();
    RM.on = true; RM.r = r;
    $('remind').innerHTML = '<div class="lbl">' + (t < r.s + 60 ? 'STARTING NOW' : 'ON NOW') + '</div><div class="un-t ell">' + esc(r.t) + '</div><div class="un-c ell">' +
      esc(D.byId[r.ch].name) + '  ·  OK to watch  ·  Back to dismiss</div>';
    over('remind', { l: t < r.s + 60 ? 'STARTING NOW' : 'ON NOW', t: r.t, c: D.byId[r.ch].name + '  ·  OK to watch  ·  Back to dismiss' });
    RM.timer = setTimeout(remOff, 45000);
  }
  function remOff() { RM.on = false; clearTimeout(RM.timer); over('remind', null); }
  setInterval(remTick, 10000);
  function focusedProg(list) { for (var i = 0; i < list.length; i++) if (list[i].s <= GD.t && list[i].e > GD.t) return i; return -1; }
  function renderGuide() {
    var d = new Date(GD.start * 1000), today = new Date();
    var day = d.toDateString() == today.toDateString() ? 'Today' : d.toDateString().slice(0, 10), ask = '';
    GD.ri = clamp(GD.ri, 0, Math.max(0, D.ch.length - 1));
    GD.rs = clamp(GD.rs, GD.ri - 7, GD.ri); GD.rs = clamp(GD.rs, 0, Math.max(0, D.ch.length - 8));
    var h = '';
    for (var k = 0; k < 4; k++) h += '<span style="left:' + Math.round(k * 1800 * PPS) + 'px">' + hm(GD.start + k * 1800) + '</span>';
    if (GX.on) return gxGuide(day);
    $('gd-ruler').innerHTML = h;
    h = '';
    var t = now();
    for (var i = GD.rs; i < Math.min(D.ch.length, GD.rs + 8); i++) {
      var c = D.ch[i], list = rowProgs(c), fi = i == GD.ri && !navFocus ? focusedProg(list) : -2;
      h += '<div class="gr" style="top:' + ((i - GD.rs) * 104) + 'px"><div class="gch"><div class="n">' + c.number + '</div><div class="nm ell">' + esc(c.name) + '</div></div>';
      if (!list.length) h += '<div class="gp' + (fi != -2 ? ' focus' : '') + '" style="left:360px;width:' + (GW - 6) + 'px"><div class="t ell">' + (D.epgT ? esc(c.name) : 'Loading guide…') + '</div><div class="tm">' + (D.epgT ? 'No information' : '') + '</div></div>';
      for (var j = 0; j < list.length; j++) {
        var p = list[j], l = Math.max(0, (p.s - GD.start) * PPS), r = Math.min(GW, (p.e - GD.start) * PPS);
        var set = remAt(c.id, p) >= 0;
        if (j == fi && p.s > t) ask = set ? 'Remove reminder' : 'Remind me';
        h += '<div class="gp' + (p.s <= t && p.e > t ? ' now' : '') + (j == fi ? ' focus' : '') + '" style="left:' + Math.round(360 + l) + 'px;width:' + Math.max(8, Math.round(r - l - 6)) + 'px">' +
          '<div class="t ell">' + (set ? '<span class="red"></span>' : '') + esc(p.t) + '</div><div class="tm ell">' + hm(p.s) + ' – ' + hm(p.e) + '</div></div>';
      }
      h += '</div>';
    }
    $('gd-rows').innerHTML = h || '<div class="empty">Loading channels…</div>';
    $('gd-day').innerHTML = day + (ask ? '<span class="rm"><span class="red"></span>' + ask + '</span>' : '');
    var x = (t - GD.start) * PPS;
    $('gd-now').style.display = x >= 0 && x <= GW ? 'block' : 'none';
    $('gd-now').style.left = Math.round(96 + 360 + x) + 'px';
  }
  function gxGuide(day) { // the same, half an hour and eight channels wider on each side, so it can glide there
    var org = GD.org || (GD.org = Math.floor(now() / 86400) * 86400), t = now(), ask = '', fi = -1, ruler = [], rows = [], from = Math.max(0, GD.rs - 8), i, k;
    for (k = -1; k < 6; k++) ruler.push([GD.start - org + k * 1800, hm(GD.start + k * 1800)]);
    for (i = from; i < Math.min(D.ch.length, GD.rs + 16); i++) {
      var c = D.ch[i], l = progs(c.id).filter(function (p) { return p.e > GD.start - 1800 && p.s < GD.start + GSPAN + 1800; }), vis = rowProgs(c);
      if (i == GD.ri && !navFocus) { k = focusedProg(vis); fi = !vis.length ? 0 : k < 0 ? -1 : l.indexOf(vis[k]); if (k >= 0 && vis[k].s > t) ask = remAt(c.id, vis[k]) >= 0 ? 'Remove' : 'Remind'; }
      rows.push({ n: String(c.number), t: c.name, p: vis.length ? l.map(function (p) { return [p.s - org, p.e - org, p.t, hm(p.s) + ' – ' + hm(p.e), p.s <= t && p.e > t ? 1 : 0, remAt(c.id, p) >= 0 ? 1 : 0]; }) :
        [[GD.start - org - 1800, GD.start - org + GSPAN + 1800, D.epgT ? c.name : 'Loading guide…', D.epgT ? 'No information' : '', 0, 0]] });
    }
    gx('gd', { day: day, ask: ask, start: GD.start - org, ri: GD.ri, rs: GD.rs, from: from, fi: fi, ruler: ruler, r: rows, now: Math.round(t - org) });
  }
  function guideKey(c) {
    var ch = D.ch[GD.ri], list = ch ? rowProgs(ch) : [], fi = focusedProg(list), slot = Math.floor(now() / 1800) * 1800;
    GD.moved = true;
    if (c == K.BACK || c == K.EXIT) return toNav();
    if (c == K.UP) { if (GD.ri == 0) return toNav(); GD.ri--; }
    else if (c == K.DOWN) GD.ri = Math.min(D.ch.length - 1, GD.ri + 1);
    else if (c == K.PG_DOWN) GD.ri = Math.min(D.ch.length - 1, GD.ri + 8);
    else if (c == K.PG_UP) GD.ri = Math.max(0, GD.ri - 8);
    else if (c == K.RIGHT) {
      GD.t = fi >= 0 && list[fi].e < GD.start + GSPAN ? list[fi].e + 1 : GD.t + 1800;
      while (GD.t >= GD.start + GSPAN - 600) GD.start += 1800;
    } else if (c == K.LEFT) {
      GD.t = fi >= 0 && list[fi].s > GD.start ? list[fi].s - 1 : GD.t - 1800;
      if (GD.t < slot) GD.t = Math.max(GD.t, now());
      while (GD.t < GD.start && GD.start > slot) GD.start -= 1800;
      GD.t = Math.max(GD.t, GD.start);
    } else if (c == K.RED && fi >= 0) {
      if (list[fi].s > now()) toggleRem(ch, list[fi]); else toast('This is on now. Press OK to watch');
    } else if (c == K.OK && ch) return playChannel(ch, D.ch);
    renderGuide();
  }

  // ---------- Search ----------
  var KEYS = [];
  (function () {
    var chars = 'abcdefghijklmnopqrstuvwxyz1234567890';
    for (var i = 0; i < chars.length; i++) KEYS.push({ v: chars.charAt(i), row: Math.floor(i / 6), col: i % 6, span: 1 });
    KEYS.push({ v: ' ', label: 'Space', row: 6, col: 0, span: 3 }, { v: 'del', label: 'Delete', row: 6, col: 3, span: 2 }, { v: 'clear', label: 'Clear', row: 6, col: 5, span: 1 });
  })();
  var SR = { q: '', area: 'kb', ki: 0, chans: [], vod: [], vq: '', ri: 0, timer: 0, rs: 0, page: 1, total: 0, more: false, busy: false };
  function renderSearch() {
    if (GX.on) return gxSearch();
    $('sq').innerHTML = SR.q ? esc(SR.q) + '<span class="caret"></span>' : '<span class="ph">Channels, movies, shows</span><span class="caret"></span>';
    $('kb').innerHTML = KEYS.map(function (k, i) {
      return '<div class="key' + (k.span > 1 || k.v == 'clear' ? ' sm' : '') + (SR.area == 'kb' && SR.ki == i && !navFocus ? ' focus' : '') + '" style="left:' + (k.col * 112) + 'px;top:' + (k.row * 96) +
        'px;width:' + (k.span * 112 - 12) + 'px">' + esc(k.label || k.v.toUpperCase()) + '</div>';
    }).join('');
    var h = '', foc = SR.area == 'res' && !navFocus ? SR.ri : -1;
    if (!SR.q) h = '<div class="hint">Type with the keyboard on the left.<br>Channels appear as you type; movies and shows after 3 letters.<br><br>Tip: press a number on the remote anywhere to jump to that channel.' +
      (MYIP ? '<br><br>Phone remote: open <b>http://' + esc(MYIP) + '</b> in your phone’s browser, on the home Wi-Fi.' : '') + '</div>';
    else {
      if (SR.chans.length) {
        h += '<div class="sh">Channels<span>' + SR.chans.length + '</span></div><div>';
        for (var i = 0; i < SR.chans.length; i++) h += '<div class="sch' + (foc == i ? ' focus' : '') + '"><b>' + SR.chans[i].number + '</b>' + esc(SR.chans[i].name) + '</div>';
        h += '</div>';
      }
      var n = SR.chans.length;
      h += '<div class="sh" style="margin-top:22px">Movies &amp; Shows<span>' + (SR.q.length < 3 ? 'type 3 letters' : SR.vq == SR.q ? SR.vod.length : 'searching…') + '</span></div><div class="sgrid">';
      if (foc >= n) SR.rs = clamp(SR.rs, Math.floor((foc - n) / 5) - 1, Math.floor((foc - n) / 5));
      SR.rs = Math.max(0, SR.rs);
      for (i = SR.rs * 5; i < Math.min(SR.vod.length, SR.rs * 5 + 10); i++) {
        var it = SR.vod[i], u = pic(it.screenshot_uri), k = i - SR.rs * 5;
        h += '<div class="card' + (foc == n + i ? ' focus' : '') + '" style="left:' + ((k % 5) * 200) + 'px;top:' + (Math.floor(k / 5) * 290) + 'px;' +
          (u ? 'background-image:url(&quot;' + esc(picsOk ? via(u) : u) + '&quot;)' : '') + '">' + (u ? '' : '<div class="ph">' + esc(dispTitle(it.name)) + '</div>') + (+it.censored == 1 ? '<div class="q lock">PIN</div>' : '') + '</div>';
      }
      h += '</div>';
      if (SR.more) h += '<div class="hint">' + (SR.busy ? 'Loading more…' : 'Down for more results') + '</div>';
      if (!n && SR.vq == SR.q && !SR.vod.length && SR.q.length >= 3) h += '<div class="hint">Nothing found for “' + esc(SR.q) + '”</div>';
    }
    $('sr').innerHTML = h;
  }
  function gxSearch() {
    var done = SR.vq == SR.q && SR.q.length >= 3, foc = SR.area == 'res' && !navFocus ? SR.ri : -1, n = SR.chans.length;
    if (foc >= n) SR.rs = clamp(SR.rs, Math.floor((foc - n) / 5) - 1, Math.floor((foc - n) / 5));
    SR.rs = Math.max(0, SR.rs);
    if (GX.vod !== SR.vod) { GX.vod = SR.vod; gxList('S', SR.vod.length, function (i) { return gxItem(SR.vod[i]); }); }
    gx('sr', { q: SR.q, area: navFocus ? '' : SR.area, ki: SR.ki, foc: foc, ch: SR.chans.map(function (c) { return [String(c.number), c.name]; }), st: SR.q.length < 3 ? 'type 3 letters' : done ? String(SR.vod.length) : 'searching…', rs: SR.rs, k: SR.vq,
      more: SR.more ? (SR.busy ? 'Loading more…' : 'Down for more results') : done && !n && !SR.vod.length ? 'Nothing found for “' + SR.q + '”' : '',
      hint: SR.q ? [] : ['Type with the keyboard on the left.', 'Channels appear as you type; movies and shows after 3 letters.', '', 'Tip: press a number on the remote anywhere to jump to that channel.', ''].concat(MYIP ? ['Phone remote: open http://' + MYIP + ' in your phone’s browser, on the home Wi-Fi.'] : []) });
  }
  // The portal returns ~14 hits a page; scroll past the last card and the next page is
  // fetched and appended. Capped at 5 pages (70 titles): each hit is a full catalogue
  // record and the box has 1 GB, so a 3-letter search must not collect thousands.
  var SR_MAX_PAGES = 5;
  function searchMore() {
    if (SR.busy || !SR.more || SR.page >= SR_MAX_PAGES || SR.vq != SR.q || SR.q.length < 3) return;
    SR.busy = true;
    var asked = SR.q, p = SR.page + 1;
    api.load({ type: 'vod', action: 'get_ordered_list', category: '*', search: encodeURIComponent(asked), sortby: 'added', p: p, movie_id: 0, season_id: 0, episode_id: 0 }, function (r) {
      if (SR.q != asked || p != SR.page + 1) return; // you typed on, or this page is already there
      SR.busy = false;
      var d = (r && r.data) || [];
      SR.page = p;
      SR.vod = SR.vod.concat(d);
      wantPics(d);
      SR.more = d.length > 0 && SR.page < SR_MAX_PAGES && SR.vod.length < (+(r && r.total_items) || 0);
      if (view == 'search') renderSearch();
    });
  }
  function searchChanged() {
    var q = SR.q.toLowerCase(), num = /^\d+$/.test(q);
    SR.chans = !q ? [] : D.ch.filter(function (c) { return num ? String(c.number).indexOf(q) == 0 : c.name.toLowerCase().indexOf(q) >= 0; }).slice(0, 8);
    clearTimeout(SR.timer);
    SR.page = 1; SR.total = 0; SR.more = false; SR.busy = false;
    if (q.length >= 3) SR.timer = setTimeout(function ask() {
      var asked = SR.q;
      api.load({ type: 'vod', action: 'get_ordered_list', category: '*', search: encodeURIComponent(asked), sortby: 'added', p: 1, movie_id: 0, season_id: 0, episode_id: 0 }, function (r) {
        if (SR.q != asked) return;
        if (!r) { if (view == 'search') SR.timer = setTimeout(ask, 3000); return; } // couldn't ask: "no results" would be wrong, so keep trying
        SR.vod = r.data || []; SR.vq = asked;
        wantPics(SR.vod);
        SR.total = +r.total_items || SR.vod.length;
        SR.more = SR.vod.length < SR.total;
        if (view == 'search') renderSearch();
      });
    }, 450);
    else { SR.vod = []; SR.vq = SR.q; }
    SR.rs = 0;
    renderSearch();
  }
  var MYIP = '';
  try { MYIP = trim(stb.RDir('IPAddress')); } catch (e) {}
  if (!/^\d+(\.\d+){3}$/.test(MYIP)) MYIP = '';
  function phoneSearch(q) {
    q = trim(q).slice(0, 30);
    if (!q) return;
    if (P.on) stopPlayer();
    SR.q = q; SR.area = 'res'; SR.ri = 0;
    openTab('search'); searchChanged();
  }
  function kbMove(dr, dc) {
    var k = KEYS[SR.ki];
    if (dc) {
      var next = SR.ki + dc;
      if (next >= 0 && next < KEYS.length && KEYS[next].row == k.row) SR.ki = next;
      else if (dc > 0 && SR.chans.length + SR.vod.length) { SR.area = 'res'; SR.ri = 0; }
      return;
    }
    var row = k.row + dr, col = k.col;
    if (row < 0) return toNav();
    for (var i = 0; i < KEYS.length; i++) if (KEYS[i].row == row && col >= KEYS[i].col && col < KEYS[i].col + KEYS[i].span) { SR.ki = i; return; }
  }
  function searchKey(c) {
    if (c >= 48 && c <= 57) { SR.q += String.fromCharCode(c); return searchChanged(); }
    if (c == K.BACK || c == K.EXIT) {
      if (SR.area == 'res') { SR.area = 'kb'; return renderSearch(); }
      if (SR.q) { SR.q = SR.q.slice(0, -1); return searchChanged(); }
      return toNav();
    }
    if (SR.area == 'kb') {
      if (c == K.LEFT) kbMove(0, -1); else if (c == K.RIGHT) kbMove(0, 1);
      else if (c == K.UP) { kbMove(-1, 0); if (navFocus) return; } else if (c == K.DOWN) kbMove(1, 0);
      else if (c == K.OK) {
        var k = KEYS[SR.ki];
        if (k.v == 'del') SR.q = SR.q.slice(0, -1); else if (k.v == 'clear') SR.q = ''; else if (SR.q.length < 30) SR.q += k.v;
        return searchChanged();
      }
      return renderSearch();
    }
    var n = SR.chans.length, total = n + SR.vod.length, i = SR.ri;
    if (c == K.LEFT) { if (i < n ? i == 0 : (i - n) % 5 == 0) SR.area = 'kb'; else SR.ri--; }
    else if (c == K.RIGHT) SR.ri = Math.min(total - 1, i + 1);
    else if (c == K.DOWN) SR.ri = i < n ? (SR.vod.length ? n : i) : Math.min(total - 1, i + 5);
    else if (c == K.UP) { if (i >= n + 5) SR.ri = i - 5; else if (i >= n && n) SR.ri = 0; else return toNav(); }
    else if (c == K.OK) {
      if (i < n) return playChannel(SR.chans[i], D.ch);
      if (SR.vod[i - n]) return openDetail(SR.vod[i - n]);
    }
    SR.ri = Math.max(0, SR.ri); // no results yet: total - 1 is -1
    if (c == K.DOWN && i >= total - 1 && SR.more) searchMore();
    renderSearch();
  }

  // ---------- number entry (any screen except Search and movie playback) ----------
  var NUM = { buf: '', timer: 0 };
  function numKey(d) {
    if (d == 0 && !NUM.buf) return lastChannel(); // no channel 0: a lone 0 jumps back to the channel before
    NUM.buf = (NUM.buf + d).replace(/^0+/, '').slice(-4);
    if (!NUM.buf) return;
    var ch = D.byNum[+NUM.buf];
    $('num-d').textContent = NUM.buf;
    $('num-n').textContent = ch ? ch.name : D.ch.length ? '…' : 'Loading channels…';
    over('num', { d: NUM.buf, n: $('num-n').textContent });
    clearTimeout(NUM.timer);
    NUM.timer = setTimeout(numGo, NUM.buf.length >= 4 ? 300 : 1800);
  }
  function numGo() {
    clearTimeout(NUM.timer);
    over('num', null);
    var n = NUM.buf, ch = D.byNum[+n];
    NUM.buf = '';
    if (ch) playChannel(ch, D.ch); else if (n) toast('No channel ' + n);
  }
  function lastChannel() {
    var ch = D.byId[store.prevCh];
    if (!ch) return toast('No previous channel yet');
    playChannel(ch, P.on && P.live ? P.list : D.ch);
  }

  // ---------- player ----------
  var P = { on: false, live: false, rec: null, startPos: 0, started: false, saveTimer: 0, osdTimer: 0, ch: null, list: null, back: 'home', paused: false,
    skips: [], skipNow: null, tick: 0, at: 0, len: 0, hold: 0, drops: 0, dropT: 0, dropAt: 0, played: false, relay: 0, direct: '', net: null };
  var playerReady = false;
  function play(url, title, sub) {
    if (!playerReady) { stb.InitPlayer(); stb.SetTopWin(0); stb.SetAspect(0x10); stb.SetPIG(1, -1, -1, -1); stb.SetLoop(0); playerReady = true; }
    if (!P.on) P.back = view;
    jumpOff(); P.at = P.startPos; P.len = 0; P.hold = P.startPos > 5 ? P.startPos : 0;
    P.on = true; P.started = P.over = false; P.paused = false; P.title = title; P.sub = sub; P.skips = []; P.skipNow = null;
    upNextOff(); tracksOff(); mgClose(); over('skip', null);
    OS.rec = null; OS.state = ''; OS.list = []; OS.cur = -1;
    show('player');
    stb.SetPIG(1, -1, -1, -1); // full screen (the Live TV preview shrinks it)
    applyTrackPrefs();
    stb.Play(url + (P.hold ? ' position:' + Math.floor(P.hold) : '')); // open it right at your place
    osd();
    clearInterval(P.saveTimer); clearInterval(P.tick);
    if (!P.live) { P.saveTimer = setInterval(function () { if (!P.paused) saveProgress(); }, 15000); P.tick = setInterval(function () { relayTick(); skipTick(); }, 1000); }
  }
  // Some of the provider's film servers lose packets, and one connection is then slower than the film. ktv-stream (a small program on this box)
  // fetches over several connections and keeps minutes of film ready. Not running, or it can't open a film: the player gets the link itself.
  var RELAY = 'http://127.0.0.1:8098/';
  // About one title in four (the big English ones) comes as a list of 6-second pieces instead of a file: those go through ktv-live, like a channel.
  function relay(cmd, url, cb) { // cb(what to play, number of the film in the helper or 0, which helper)
    var m = /^(\w+ )?(https?:\/\/[^\s?]+?(\.\w{2,4})?(\?\S*)?)$/.exec(url), pieces = m && m[3] == '.m3u8', to = pieces ? LIVE : RELAY;
    if (!m || P.direct == cmd || (!pieces && /^https/.test(m[2]))) return cb(url, 0);
    var r = pieces && store.resume.filter(function (x) { return x.cmd == cmd; })[0];
    getJSON(to + 'open' + (pieces ? '/' + Math.floor(r && r.pos || 0) : '') + '?u=' + encodeURIComponent(m[2]), function (r) { if (r && r.id) cb((m[1] || '') + to + r.id + (m[3] || '.mp4'), r.id, to); else cb(url, 0); });
  }
  function ask(cmd, num, cb) { // cb(the provider's link, error, what to play, number in ktv-stream)
    api.link('vod', cmd, num, function (url, err) {
      if (!url) return cb(null, err);
      relay(cmd, url, function (to, id, at) { cb(url, '', to, id, at); });
    });
  }
  // While you look at a film, its link, start and index (about 6 MB, at the end of the file) are fetched, so Play doesn't wait for them.
  // The provider keeps only the newest link alive, so this never runs while something plays.
  var WARM = {}, warmTimer = 0;
  function warm(cmd, num) {
    if (cmd && cmd == WARM.cmd && Date.now() - WARM.t < 9 * 60e3) return;
    clearTimeout(warmTimer);
    if (cmd) warmTimer = setTimeout(function () { if (mayWarm()) warmNow({ cmd: cmd, t: Date.now() }, num); }, 700);
  }
  function mayWarm() { return (!P.on || UN.on) && !P.opening && !PV.on && !standby && !SS.on && ready; }
  function warmNow(w, num) {
    WARM = w;
    ask(w.cmd, num, function () { w.got = arguments; if (w.cb) w.cb.apply(null, arguments); });
  }
  function warmEpisode(show, season, ep) { // the same for an episode whose file still has to be looked up
    if (WARM.ep == ep.id && Date.now() - WARM.t < 9 * 60e3) return;
    clearTimeout(warmTimer);
    warmTimer = setTimeout(function () {
      if (!mayWarm()) return;
      var w = WARM = { ep: ep.id, t: Date.now() };
      vodList(show, season.id, ep.id, function (files) {
        var rec = WARM == w && mayWarm() && episodeRec(show, season, ep, files);
        if (rec) { w.rec = rec; w.cmd = rec.cmd; warmNow(w, ep.num); }
      });
    }, 700);
  }
  function warmed(cmd, num, cb) { // like ask, but takes what is ready or on its way
    var w = WARM;
    WARM = {}; clearTimeout(warmTimer);
    if (w.cmd != cmd || Date.now() - w.t > 9 * 60e3) return ask(cmd, num, cb);
    if (w.got) cb.apply(null, w.got); else w.cb = cb;
  }
  // Every second while a film is open: notes when the picture stands still, and gets a new link when the old one has expired.
  function relayTick() {
    var rec = P.rec, id = P.relay, t = stb.GetPosTime(), n = P.net;
    if (P.started && !P.paused && !P.hold) {
      n.secs++;
      if (t != n.t) { if (n.still > 2) { n.stops++; n.stopped += n.still; } n.still = 0; }
      else if (++n.still == 4) toast('Loading…', 3000);
      n.t = t;
    }
    if (!id || ++n.tick % 5) return;
    getJSON(P.relayAt + 'stat', function (r) {
      if (!r || r.id != id || P.relay != id) return;
      n.last = r;
      if (!r.dead || n.asking) return;
      n.asking = true;
      api.link('vod', rec.cmd, rec.ep ? rec.ep.num : '', function (url) {
        n.asking = false; n.renewed++;
        if (url && P.relay == id) getJSON(P.relayAt + 'renew?u=' + encodeURIComponent(url.split(' ').pop()), function () {});
      });
    });
  }
  function relayEnd() { // one line per film in the events log: the first place to look when a film stuttered
    var n = P.net, r = n && n.last;
    if (n && n.secs > 60) logEv('watched ' + Math.round(n.secs / 60) + ' min of "' + n.title + '" from ' + n.host + ': opened in ' + (n.open || '?') + ' s, stood still ' + n.stops + ' times, ' + n.stopped + ' s' +
      (r ? '; helper ' + Math.round(r.got * 8 / 1e6 / Math.max(1, r.secs)) + ' Mbps, ' + r.retries + ' repairs, ' + n.renewed + ' new links' : '; without the helper'));
    if (P.relay) getJSON(P.relayAt + 'close/' + P.relay, function () {});
    P.relay = 0; P.net = null;
  }
  // The provider sometimes answers link_fault for a good file and gives the link a moment later: ask again after 1, 2, 3 and 4 s
  // (only 1 and 2 s when the title has another file to try). An answer that comes after you went elsewhere is dropped.
  function playVod(rec, startPos, tries, again) {
    var from = view;
    tries = tries || 0; P.want = rec;
    if (!again) { P.drops = 0; P.played = false; P.direct = ''; if (!tries) P.t0 = Date.now(); }
    toast('Loading…', 1500);
    function left() { return P.want != rec || view != from || (view == 'detail' && DT.show.id != rec.id); }
    P.opening = true; // a second link now would end the first one
    (again || tries ? ask : warmed)(rec.cmd, rec.ep ? rec.ep.num : '', function (url, err, to, id, at) {
      P.opening = false;
      if (left()) { if (id) getJSON(at + 'close/' + id, function () {}); return; }
      if (!url) {
        logEv('no link for "' + rec.title + '" ' + rec.cmd + ': ' + err);
        if (err == 'link_fault' && tries < (rec.alts && rec.alts.length ? 2 : 4)) return setTimeout(function () {
          if (!left()) playVod(rec, startPos, tries + 1, again);
        }, 1000 * (tries + 1));
        if (tryNextFile(rec, startPos)) return;
        if (P.on && !P.started) stopPlayer(); // nothing is playing behind the message
        return toast("Can't play this right now");
      }
      if (tries) logEv('link came on try ' + (tries + 1));
      relayEnd();
      P.relay = id; P.relayAt = at; P.net = { title: rec.title, host: (/\/\/([^\/]+)/.exec(url) || [])[1], t: -1, still: 0, stops: 0, stopped: 0, secs: 0, tick: 0, renewed: 0 };
      P.live = false; P.rec = rec; P.startPos = startPos || 0;
      noteWatched(rec);
      persist();
      play(to, dispTitle(rec.title), rec.kind == 'series' ? seLabel(rec.season, rec.ep) : '');
    });
  }
  // A title can have several files (4K, 1080p, other languages): when one fails, play the next.
  function tryNextFile(rec, startPos) {
    if (!rec || !rec.alts || !rec.alts.length) return false;
    rec.cmd = rec.alts.shift();
    playVod(rec, startPos);
    return true;
  }
  // ktv-live (a small program on this box) opens a channel faster than the player: one connection for everything, opened already while the provider
  // is still making the link. store.at = the server each channel was on last time. Not running, or it can't: the player gets the link itself.
  var LIVE = 'http://127.0.0.1:8099/';
  function liveNear(ch) { if (ch && store.at && store.at[ch.id]) getJSON(LIVE + 'warm?u=' + encodeURIComponent(store.at[ch.id]), function () {}); } // connect ahead, nothing is asked yet
  function liveEnd() { getJSON(LIVE + 'close', function () {}); } // nobody watches: stop fetching
  function liveLink(ch, direct, still, cb) { // cb(what to play, or null)
    if (!direct) liveNear(ch);
    api.link('itv', ch.cmd, '', function (url) {
      var m = /^(\w+ )?((https?:\/\/[^\/\s]+)\/\S*\.m3u8\S*)$/.exec(url || '');
      if (!still()) return; // zapped on, or left
      if (!m || direct) return cb(url);
      if (!store.at) store.at = {};
      store.at[ch.id] = m[3];
      getJSON(LIVE + 'open?u=' + encodeURIComponent(m[2]), function (r) { if (still()) cb(r && r.id ? (m[1] || '') + LIVE + r.id + '.m3u8' : url); });
    });
  }
  function playChannel(ch, list, again) {
    if (ch.censored == 1 && !PIN.ok) return askPin(function () { playChannel(ch, list); });
    if (!again) { P.drops = 0; P.played = false; }
    P.want = ch;
    if (store.lastCh && store.lastCh != ch.id) store.prevCh = store.lastCh;
    store.lastCh = ch.id;
    store.recent = [ch.id].concat(store.recent.filter(function (id) { return id != ch.id; })).slice(0, 12);
    persist();
    if (PV.on && PV.ch && PV.ch.id == ch.id && !P.on) { // already playing in the preview: just go full screen
      PV.on = false; P.played = true;
      P.live = true; P.rec = null; P.ch = ch; P.list = list && list.length ? list : D.ch; P.startPos = 0;
      P.back = view; P.on = true; P.started = true; P.paused = false; P.title = ch.number + '   ' + ch.name; P.sub = '';
      show('player'); stb.SetPIG(1, -1, -1, -1); osd();
      return;
    }
    var from = view;
    liveLink(ch, again && (!P.played || P.drops > 1), function () { return P.want == ch && view == from; }, function (url) { // broke before it ever played, or twice: without the helper
      relayEnd();
      P.live = true; P.rec = null; P.ch = ch; P.list = list && list.length ? list : D.ch; P.startPos = 0;
      play(url || ch.cmd, ch.number + '   ' + ch.name, '');
    });
  }
  function zap(step) {
    var l = P.list, i = l.indexOf(P.want); // where you are heading: a quick second press counts from there
    if (i < 0) i = Math.max(0, l.indexOf(P.ch));
    playChannel(l[(i + step + l.length) % l.length], l);
  }
  // Notes where the film is (P.at, P.len). False while there is nothing worth keeping: just opened, or the jump to your place hasn't
  // landed yet (P.hold), when the player still says 0:00.
  function track() {
    var t = P.hold ? stb.GetPosTime() : posNow(), len = stb.GetMediaLen();
    if (!(len > 0) || (P.hold && t < P.hold - 30)) return false;
    if (t < 1 && P.at > 60) return false; // nobody jumped there: the player says 0:00 for a moment before it reports the end
    P.hold = 0; P.at = t; P.len = len;
    return true;
  }
  // A jump takes the player 1-2 s, and until then it still names the old place. SK.to = where it is heading; quick presses count from there
  // and become one jump, because every jump empties what is ready.
  var SK = { to: 0, t: 0, timer: 0 };
  function posNow() {
    var t = stb.GetPosTime(), s = (Date.now() - SK.t) / 1000;
    return P.hold || (s < 8 && (t < SK.to - 5 || t > SK.to + s + 5) ? SK.to : t);
  }
  function jump(to) {
    var quick = Date.now() - SK.t < 500;
    P.hold = 0; P.at = SK.to = to; SK.t = Date.now(); clearTimeout(SK.timer);
    if (quick) SK.timer = setTimeout(function () { SK.t = Date.now(); stb.SetPosTime(SK.to); }, 350); else stb.SetPosTime(to);
  }
  function jumpOff() { SK.t = 0; clearTimeout(SK.timer); }
  function saveProgress() {
    if (!P.on || P.live || !P.rec || !P.started || !track()) return;
    var pos = P.at, len = P.len, r = P.rec;
    r.pos = pos; r.len = len;
    store.hist.forEach(function (h) { if (h.id == r.id && len > 0) h.p = Math.max(h.p || 0, Math.round(pos / len * 100) / 100); });
    if (pos > len - Math.max(60, len * 0.04)) { if (r.kind == 'movie') dropResume(r.key); else putResume(r); } // basically finished
    else if (pos > 30) putResume(r);
    persist();
  }
  function stopPlayer() {
    saveProgress(); jumpOff();
    clearInterval(P.saveTimer); clearInterval(P.tick); clearTimeout(P.learnT);
    upNextOff(); tracksOff(); mgClose(); over('skip', null);
    if (P.on && P.live && P.back == 'live' && P.ch) { // keep watching in the preview window
      P.on = false; over('osd', null);
      var l = chList(lvGenre() && lvGenre().id), i = l.indexOf(P.ch);
      if (i >= 0) LV.ci = i;
      PV.on = true; PV.ch = P.ch;
      show('live'); previewSet();
      return;
    }
    stb.Stop();
    if (P.live) liveEnd();
    relayEnd();
    P.on = false;
    over('osd', null);
    show(P.back == 'player' ? 'home' : P.back);
    GX.eps = null; // your place in the episode has changed
    if (view == 'detail') renderDetail();
  }
  // Event 1 means "the end, or a break in the stream". A channel never ends, and a film that stops well before its end was cut off:
  // connect again (at the same spot) after 1, 2, 3... s. drops counts the tries since it last played properly.
  function cutOff() { return P.live || !P.started || (P.len > 0 && P.at < P.len - Math.max(60, P.len * 0.04)); }
  function reconnect() {
    var live = P.live, what = live ? P.ch : P.rec, at = P.at;
    if (P.relay && !P.started) P.direct = what.cmd; // it didn't open through the helper: without it this time
    if (live ? Date.now() - P.dropT > 60e3 : at > P.dropAt + 30) P.drops = 0;
    logEv('stream stopped' + (live ? ': ' + what.name : ' at ' + fmt(at) + ' of ' + fmt(P.len) + ': ' + what.title) + ', try ' + (P.drops + 1));
    if (!live && P.started && at > 30) { what.pos = at; what.len = P.len; putResume(what); persist(); }
    P.started = false; // what the player says now is not your place
    if (P.drops >= (P.played ? 6 : 1)) {
      stopPlayer(); if (live) previewDead();
      return toast(live ? "This channel isn't sending right now" : 'The connection was lost. Your place is saved', 5000);
    }
    P.drops++; P.dropT = Date.now(); P.dropAt = at; P.want = what;
    toast('Reconnecting…', 4000);
    setTimeout(function () {
      if (!P.on || P.started || P.want != what || (live ? P.ch : P.rec) != what) return; // you left or changed channel
      if (live) playChannel(what, P.list, true); else playVod(what, at, 0, true);
    }, 1000 * P.drops);
  }
  function onEnd() {
    if (!P.on || UN.on || P.over) return;
    if (cutOff()) return reconnect();
    var r = P.rec;
    P.over = true; // a second event 1 while the next episode is looked up is not a break
    P.started = false; // it's over: closing the player must not save 0:00 over "finished"
    if (r.kind == 'movie') { if (P.len > 0) { dropResume(r.key); persist(); } return stopPlayer(); } // length unknown: can't tell the end from a break, keep it
    if (r.len) { r.pos = r.len; putResume(r); persist(); }
    var fails = api.fails;
    nextEpisode(r, function (season, ep) {
      if (!P.on || P.rec != r) return;
      if (!ep && api.fails != fails) { toast("Couldn't load the next episode"); return stopPlayer(); }
      if (!ep) { // the newest episode: keep the show in Continue Watching so tomorrow's episode shows up there
        r.next = null; r.waiting = true; r.chk = Date.now(); putResume(r); persist();
        toast("You're up to date. New episodes will show in Continue Watching", 5000);
        return stopPlayer();
      }
      var next = null, now = false; // looked up and fetched during the countdown
      function go() { putResume(next); persist(); playVod(next, 0); }
      upNext(seLabel(season, ep), function () { if (next) go(); else now = true; });
      resolveEpisode(r, season, ep, function (x) { next = x; if (now) go(); else warm(x.cmd, x.ep.num); });
    });
  }

  // Up Next: when an episode ends, the next one starts after a 10 s countdown (OK = now, Back = stop).
  var UN = { on: false, timer: 0, n: 0, go: null };
  function upNext(label, go) {
    UN.on = true; UN.n = 10; UN.go = go;
    clearInterval(P.tick); P.skipNow = null; over('skip', null);
    (function count() {
      if (!UN.on) return;
      if (UN.n <= 0) return upNextGo();
      var c = 'Starts in ' + UN.n + ' s  ·  OK to play now  ·  Back to stop';
      $('upnext').innerHTML = '<div class="lbl">UP NEXT</div><div class="un-t ell">' + esc(label) + '</div><div class="un-c">' + c + '</div>';
      over('upnext', { l: 'UP NEXT', t: label, c: c });
      UN.n--; UN.timer = setTimeout(count, 1000);
    })();
  }
  function upNextGo() { var g = UN.go; upNextOff(); if (g) g(); }
  function upNextOff() { UN.on = false; UN.go = null; clearTimeout(UN.timer); over('upnext', null); }

  // Skip Intro / Skip Recap: exact times from AniSkip (anime) or TheIntroDB; shows in neither learn where you usually skip to.
  function skipTick() {
    if (!P.on || P.live || !P.started) return;
    if (!track()) return;
    var t = P.at, cur = null;
    for (var i = 0; i < P.skips.length; i++) if (t >= P.skips[i].from && t < P.skips[i].to - 3) cur = P.skips[i];
    if (cur == P.skipNow) return;
    P.skipNow = cur;
    $('skip').innerHTML = cur ? esc(cur.label) + '<span>OK</span>' : '';
    over('skip', cur ? cur.label : null);
  }
  function doSkip() {
    var s = P.skipNow;
    P.skipNow = null; over('skip', null); P.skipped = true;
    P.skips = P.skips.filter(function (x) { return x != s; });
    jump(s.to);
    setTimeout(osd, 300);
  }
  function learnSkip() { // you jumped forward early in an episode: next episodes of this show offer to skip to there
    var rec = P.rec;
    if (P.live || !rec || rec.kind != 'series' || P.skipped || P.exact || stb.GetPosTime() > 360) return;
    clearTimeout(P.learnT);
    P.learnT = setTimeout(function () {
      var t = Math.round(stb.GetPosTime());
      if (P.on && P.rec == rec && t > 20 && t < 480) { store.skip[rec.id] = t; persist(); }
    }, 6000);
  }
  function setupSkips() { // playback started
    var r = P.rec, learned = r && r.kind == 'series' && store.skip[r.id];
    P.skipped = false; P.exact = false;
    if (learned && P.startPos < learned - 10) P.skips.push({ from: 0, to: learned, label: 'Skip Recap', learned: true });
    if (r && r.kind == 'series') { if (isAnime(r)) aniSkip(r, stb.GetMediaLen()); else introDb(r); }
  }
  function exactSkips(list) {
    if (list.some(function (x) { return x.label != 'Skip Credits'; })) { P.exact = true; P.skips = P.skips.filter(function (x) { return !x.learned; }); } // exact times beat a learned guess
    P.skips = P.skips.concat(list);
  }
  // TheIntroDB reply -> skips. Either end can be null: no start = from 0, no end = to the end of the video.
  function introSkips(r, len) {
    var out = [];
    [['intro', 'Skip Intro'], ['recap', 'Skip Recap'], ['credits', 'Skip Credits']].forEach(function (k) {
      (r[k[0]] || []).forEach(function (x) {
        var from = (x.start_ms || 0) / 1000, to = x.end_ms ? x.end_ms / 1000 : len - 1;
        if (to > from && to < len) out.push({ from: from, to: to, label: k[1] });
      });
    });
    return out;
  }
  function introDb(rec) {
    var ep = parseInt(rec.ep.num, 10), sn = parseInt(rec.season.num, 10) || 1;
    if (!(ep > 0)) return;
    imdbId(rec, function (tt) {
      if (!tt || P.rec != rec) return;
      getJSON('https://api.theintrodb.org/v2/media?imdb_id=' + tt + '&season=' + sn + '&episode=' + ep, function (r, st) {
        var list = r ? introSkips(r, stb.GetMediaLen()) : [];
        logEv('introdb ' + tt + ' s' + sn + 'e' + ep + ': ' + (r ? list.length + ' times' : st));
        if (P.rec == rec) exactSkips(list);
      });
    });
  }
  function isAnime(r) {
    for (var i = 0; i < (D.cats || []).length; i++) if (D.cats[i].id == r.cat) return /anime/i.test(D.cats[i].title);
    return false;
  }
  function cleanTitle(s) {
    return trim(String(s || '').replace(/\(.*?\)|\[.*?\]/g, ' ').replace(/\b(19|20)\d\d\b/g, ' ')
      .replace(/\b(hindi|telugu|tamil|dub(bed)?|sub(bed)?|english|eng|season\s*\d+|s\d+)\b/gi, ' ').replace(/\s+/g, ' '));
  }
  // MyAnimeList id from AniList (title search, cached), then op/ed/recap times from AniSkip.
  // shortcut: season N is searched as "<title> season N"; anime numbered differently on MAL won't match.
  function aniSkip(rec, len) {
    var key = rec.id + ':' + rec.season.num, ep = parseInt(rec.ep.num, 10);
    if (!(ep > 0)) return;
    function times(mal) {
      if (!mal) return introDb(rec);
      getJSON('https://api.aniskip.com/v2/skip-times/' + mal + '/' + ep + '?types=op&types=recap&types=ed&episodeLength=' + Math.round(len || 0), function (r) {
        logEv('aniskip ' + mal + ' ep ' + ep + ': ' + (r ? (r.results || []).length + ' times' : 'no answer'));
        if (P.rec != rec) return;
        if (!r || !r.found) return introDb(rec);
        exactSkips((r.results || []).map(function (x) {
          return { from: x.interval.startTime, to: x.interval.endTime, label: x.skipType == 'op' ? 'Skip Intro' : x.skipType == 'ed' ? 'Skip Credits' : 'Skip Recap' };
        }));
      });
    }
    if (key in store.mal) return times(store.mal[key]);
    var q = cleanTitle(rec.title) + (+rec.season.num > 1 ? ' season ' + rec.season.num : '');
    getJSON('https://graphql.anilist.co', function (r, st) { // 404 = not an anime (e.g. Family Guy sits in the anime category)
      var m = r && r.data && r.data.Media;
      logEv('anilist "' + q + '" -> ' + (m ? m.idMal : st));
      if (!m && st != 404) return; // network trouble: try again next episode
      store.mal[key] = m && m.idMal || 0; persist();
      times(store.mal[key]);
    }, { query: 'query($s:String){Media(search:$s,type:ANIME){idMal}}', variables: { s: q } });
  }

  // Audio & Subtitles: the tracks inside the video (Up during a movie or episode, Info on live TV).
  var LANGS = { en: 'English', eng: 'English', te: 'Telugu', tel: 'Telugu', hi: 'Hindi', hin: 'Hindi', ta: 'Tamil', tam: 'Tamil', ml: 'Malayalam', mal: 'Malayalam',
    kn: 'Kannada', kan: 'Kannada', ja: 'Japanese', jpn: 'Japanese', ko: 'Korean', kor: 'Korean', es: 'Spanish', spa: 'Spanish', fr: 'French', fre: 'French', fra: 'French',
    ar: 'Arabic', ara: 'Arabic', ur: 'Urdu', urd: 'Urdu', bn: 'Bengali', ben: 'Bengali', zh: 'Chinese', chi: 'Chinese', zho: 'Chinese',
    pa: 'Punjabi', pan: 'Punjabi', pun: 'Punjabi', gu: 'Gujarati', guj: 'Gujarati', mr: 'Marathi', mar: 'Marathi', or: 'Odia', ori: 'Odia' };
  function tracks(s) { // firmware gives '[{pid:114, lang:["eng",""]}, ...]': a JS literal, not JSON
    try { var t = new Function('return ' + (s || '[]'))(); return t && t.length ? t : []; } catch (e) { return []; }
  }
  function langOf(t) { return String((t.lang && (t.lang[0] || t.lang[1])) || '').toLowerCase(); }
  function langName(code, i) { return LANGS[code] || (code && code != 'und' ? code.toUpperCase() : 'Track ' + (i + 1)); }
  var TR = { on: false, rows: [], i: 0 }, SUB_SIZES = [{ n: 'Normal', f: 1 }, { n: 'Large', f: 1.4 }, { n: 'Extra large', f: 1.8 }], SUB_BASE = 20;
  // Volume boost for quiet videos: extra gain in the box's audio driver. The page can't run hal_param itself,
  // so it leaves the dB in glasshome-boost and ktv-cec.sh (root) applies it. Too much clips loud scenes.
  var BOOSTS = [{ n: 'Off', db: 0 }, { n: '+6 dB', db: 6 }, { n: '+12 dB', db: 12 }];
  function setBoost(i) {
    store.boost = i; persist();
    stb.SaveUserData('glasshome-boost', String(BOOSTS[i].db));
    toast(i ? 'Volume boost ' + BOOSTS[i].n : 'Volume boost off', 1500);
  }
  function applyTrackPrefs() { // your last language choices carry over to the next video
    try {
      if (store.alang) stb.SetAudioLangs(store.alang, '');
      stb.SetSubtitleLangs(store.slang || 'eng', '');
      stb.SetSubtitles(!!store.subOn);
      if (store.subSize) stb.SetSubtitlesSize(Math.round(SUB_BASE * SUB_SIZES[store.subSize].f));
    } catch (e) {}
  }
  // Online subtitles from Wyzie Subs (OpenSubtitles and others), for videos without their own track. Needs the free key in
  // /mnt/Userfs/data/glasshome-keys.json as {"wyzie": "..."}; without it this section stays hidden.
  // Title -> IMDb id (IMDb's public suggestion lookup, cached) -> search (English first, then Telugu) -> the player loads the .srt.
  // Telugu and anime categories look automatically when a video has no subtitles; everything else via the panel.
  var SUBKEY = KEYFILE.wyzie || '', OS = { rec: null, state: '', list: [], cur: -1 };
  store.imdb = store.imdb || {};
  function lc(s) { return String(s || '').toLowerCase(); }
  function imdbId(rec, cb) {
    if (store.imdb[rec.id]) return cb(store.imdb[rec.id]);
    var q = cleanTitle(rec.title), series = rec.kind == 'series';
    getJSON('https://v3.sg.media-imdb.com/suggestion/x/' + encodeURIComponent(lc(q)) + '.json', function (r) {
      var d = (r && r.d) || [], best = null;
      for (var i = 0; i < d.length && !best; i++) {
        var x = d[i], kind = series ? /series/i.test(x.qid || '') : /movie/i.test(x.qid || '');
        if (/^tt/.test(x.id || '') && kind && (series || !(+rec.year > 0) || !x.y || Math.abs(x.y - rec.year) <= 1)) best = x.id;
      }
      logEv('imdb "' + q + '" -> ' + (best || (r ? 'none' : 'no answer')));
      if (best) { store.imdb[rec.id] = best; persist(); }
      cb(best);
    });
  }
  function findSubs(rec, auto) {
    if (!SUBKEY || !rec) return;
    OS.rec = rec; OS.state = 'busy'; OS.list = []; OS.cur = -1;
    if (TR.on) tracksOpen();
    imdbId(rec, function (tt) {
      if (OS.rec != rec) return;
      if (!tt) { OS.state = 'none'; if (TR.on) tracksOpen(); return; }
      var q = 'https://sub.wyzie.io/search?id=' + tt + '&language=en,te&format=srt&key=' + encodeURIComponent(SUBKEY);
      if (rec.kind == 'series') q += '&season=' + (parseInt(rec.season.num, 10) || 1) + '&episode=' + (parseInt(rec.ep.num, 10) || 1);
      getJSON(q, function (r) {
        if (OS.rec != rec) return;
        var all = (r && r.length ? r : []).filter(function (x) { return x && x.url; });
        OS.list = all.filter(function (x) { return lc(x.language) == 'en'; }).concat(all.filter(function (x) { return lc(x.language) != 'en'; })).slice(0, 4);
        OS.state = OS.list.length ? 'found' : 'none';
        logEv('subs ' + tt + ': ' + all.length + ' found');
        if (auto && OS.list.length && P.rec == rec) loadSub(0);
        if (TR.on) tracksOpen();
      });
    });
  }
  function loadSub(i) { // the player can't fetch these https links itself (event 8), so download the file and give it a local copy
    var x = OS.list[i], rec = P.rec;
    toast('Loading subtitles…', 2000);
    getJSON(x.url, function (srt, st) {
      if (P.rec != rec) return; // you started something else meanwhile
      if (!srt || !P.on) { if (P.on) toast("Couldn't load those subtitles"); return logEv('sub download ' + st); }
      try {
        stb.SaveUserData('glasshome-sub.srt', srt);
        stb.SetSubtitlesEncoding('utf-8');
        stb.LoadExternalSubtitles('/mnt/Userfs/data/glasshome-sub.srt'); // added as subtitle track 0x2000
        OS.cur = i; store.subOn = true; persist();
        setTimeout(function () { try { stb.SetSubtitlePID(0x2000); stb.SetSubtitles(true); } catch (e) {} }, 800);
        toast('Subtitles: ' + langName(lc(x.language), 0));
      } catch (e) { logEv('load subs ' + e); }
    }, null, true);
  }
  function autoSubs() { // playback started: Telugu and anime without their own subtitles look online
    var r = P.rec, cat = '';
    for (var i = 0; i < (D.cats || []).length; i++) if (D.cats[i].id == r.cat) cat = D.cats[i].title;
    if (!SUBKEY || !/telugu|anime/i.test(cat) || store.subOn === false) return;
    setTimeout(function () {
      if (P.rec != r || !P.on) return;
      var own = [];
      try { own = tracks(stb.GetSubtitlePIDs()); } catch (e) {}
      if (!own.length) findSubs(r, true);
    }, 3000);
  }
  function tracksOpen() {
    var a = [], s = [], curA = -1, curS = -1;
    try { a = tracks(stb.GetAudioPIDs()); s = tracks(stb.GetSubtitlePIDs()); curA = stb.GetAudioPID(); curS = stb.GetSubtitlePID(); } catch (e) {}
    TR.rows = [{ h: 'Audio' }];
    if (!a.length) TR.rows.push({ k: 'none', label: 'Only one audio track' });
    a.forEach(function (t, i) { TR.rows.push({ k: 'a', pid: t.pid, lang: langOf(t), label: langName(langOf(t), i), on: t.pid == curA }); });
    TR.rows.push({ k: 'boost', label: 'Volume boost: ' + BOOSTS[store.boost || 0].n });
    TR.rows.push({ h: 'Subtitles' }, { k: 's', pid: -1, label: 'Off', on: !store.subOn || !s.length });
    if (!s.length) TR.rows.push({ k: 'none', label: 'None in this video' });
    s.forEach(function (t, i) {
      TR.rows.push({ k: 's', pid: t.pid, lang: langOf(t), label: t.pid == 0x2000 ? 'Online subtitles' : langName(langOf(t), i), on: !!store.subOn && t.pid == curS });
    });
    if (SUBKEY && !P.live && P.rec) {
      TR.rows.push({ h: 'Find online' });
      if (OS.rec != P.rec || !OS.state) TR.rows.push({ k: 'find', label: 'Search for subtitles' });
      else if (OS.state == 'busy') TR.rows.push({ k: 'none', label: 'Searching…' });
      else if (OS.state == 'none') TR.rows.push({ k: 'none', label: 'Nothing found for this title' });
      else OS.list.forEach(function (x, i) {
        TR.rows.push({ k: 'ext', i: i, label: langName(lc(x.language), i) + (x.release ? '  ·  ' + x.release : ''), on: OS.cur == i });
      });
    }
    var rv = !P.live && P.rec && P.rec.vers, cur = rv && rv.filter(function (v) { return v.cmd == P.rec.cmd; })[0];
    if (s.length || OS.cur >= 0) TR.rows.push({ k: 'z', label: 'Text size: ' + SUB_SIZES[store.subSize || 0].n });
    if (rv && rv.length > 1) TR.rows.push({ h: 'Video' }, { k: 'ver', label: 'Version: ' + (cur ? cur.n : '?') });
    for (TR.i = 0; TR.i < TR.rows.length && !TR.rows[TR.i].on; TR.i++);
    if (TR.i >= TR.rows.length) TR.i = 1;
    TR.on = true; clearTimeout(P.osdTimer); over('osd', null);
    tracksDraw();
  }
  function tracksDraw() {
    $('tracks').innerHTML = '<div class="tr-t">Audio &amp; Subtitles</div>' + TR.rows.map(function (r, i) {
      if (r.h) return '<div class="tr-h">' + r.h + '</div>';
      return '<div class="tr' + (r.k == 'none' ? ' dim' : '') + (i == TR.i ? ' focus' : '') + '">' + (r.on ? ICON.check : '') + esc(r.label) + '</div>';
    }).join('') + '<div class="tr-k">OK select  ·  Back close</div>';
    over('tracks', { i: TR.i, r: TR.rows.map(function (r) { return [r.h ? 'h' : r.k == 'none' ? 'x' : '', r.h || r.label, r.on ? 1 : 0]; }) });
  }
  function tracksOff() { TR.on = false; over('tracks', null); }
  function tracksKey(c) {
    var n = TR.rows.length, i = TR.i;
    if (c == K.BACK || c == K.EXIT || c == K.INFO) return tracksOff();
    if (c == K.UP || c == K.DOWN) {
      do i += c == K.UP ? -1 : 1; while (i >= 0 && i < n && (TR.rows[i].h || TR.rows[i].k == 'none'));
      if (i >= 0 && i < n) TR.i = i;
      return tracksDraw();
    }
    var r = TR.rows[TR.i];
    if (c != K.OK || !r || r.h || r.k == 'none') return;
    if (r.k == 'ver') { // same film, other file: carry on from the same spot
      var rec = P.rec, cur = rec.vers.filter(function (v) { return v.cmd == rec.cmd; })[0], v = nextVer(rec.vers, cur && cur.n);
      tracksOff(); saveProgress(); setVer(rec, rec.vers, v.n);
      return playVod(rec, posNow());
    }
    try {
      if (r.k == 'a') { stb.SetAudioPID(r.pid); store.alang = r.lang; }
      else if (r.k == 's' && r.pid < 0) { stb.SetSubtitles(false); store.subOn = false; }
      else if (r.k == 's') { stb.SetSubtitlePID(r.pid); stb.SetSubtitles(true); store.subOn = true; store.slang = r.lang; }
      else if (r.k == 'boost') setBoost(((store.boost || 0) + 1) % BOOSTS.length);
      else if (r.k == 'find') findSubs(P.rec, true);
      else if (r.k == 'ext') loadSub(r.i);
      else if (r.k == 'z') { store.subSize = ((store.subSize || 0) + 1) % SUB_SIZES.length; stb.SetSubtitlesSize(Math.round(SUB_BASE * SUB_SIZES[store.subSize].f)); }
    } catch (e) { logEv('tracks error ' + e); }
    persist();
    var keep = TR.i; tracksOpen(); TR.i = keep; tracksDraw();
  }

  // Mini guide: OK while watching live TV lists the channels and what's on, without leaving full screen.
  var MG = { on: false, i: 0, s: 0, timer: 0 };
  function mgOpen() { MG.on = true; MG.i = Math.max(0, P.list.indexOf(P.ch)); MG.s = MG.i - 3; clearTimeout(P.osdTimer); over('osd', null); mgDraw(); }
  function mgDraw() {
    var l = P.list, h = '';
    MG.s = clamp(MG.s, MG.i - 6, MG.i); MG.s = clamp(MG.s, 0, Math.max(0, l.length - 7));
    for (var i = MG.s; i < Math.min(l.length, MG.s + 7); i++) {
      var c = l[i], nn = nowNext(c.id);
      h += '<div class="chr' + (i == MG.i ? ' focus' : '') + (c == P.ch ? ' playing' : '') + '"><div class="n">' + c.number + '</div><div class="nm ell">' +
        (isFav(c) ? '<b class="star">★</b>' : '') + esc(c.name) + '</div><div class="np ell">' + (nn[0] ? esc(nn[0].t) : '') + '</div>' + progBar(nn[0]) + '</div>';
    }
    var keys = 'OK watch  ·  Red favourite  ·  Back close', from = Math.max(0, MG.s - 7);
    $('mg').innerHTML = h + '<div class="tr-k">' + keys + '</div>';
    over('mg', { r: chRows(l, from, MG.s + 14, P.ch.id), from: from, cs: MG.s, ci: MG.i, n: l.length, h: keys });
    clearTimeout(MG.timer); MG.timer = setTimeout(mgClose, 12000);
  }
  function mgClose() { MG.on = false; clearTimeout(MG.timer); over('mg', null); }
  function mgKey(c) {
    var l = P.list;
    if (c == K.BACK || c == K.EXIT) return mgClose();
    if (c == K.UP) MG.i = Math.max(0, MG.i - 1);
    else if (c == K.DOWN) MG.i = Math.min(l.length - 1, MG.i + 1);
    else if (c == K.PG_UP) MG.i = Math.max(0, MG.i - 7);
    else if (c == K.PG_DOWN) MG.i = Math.min(l.length - 1, MG.i + 7);
    else if (c == K.RED) toggleFav(l[MG.i]);
    else if (c == K.OK) { mgClose(); if (l[MG.i] != P.ch) playChannel(l[MG.i], l); return; }
    mgDraw();
  }

  function osd() {
    var fill = 0, left = '', pos = '', next = '';
    $('osd-title').textContent = P.title || '';
    if (P.live) {
      if (Date.now() - D.epgT > 2 * 3600e3) loadEpg(); // the guide covers 4 hours: renew it during a long evening on one channel
      var nn = nowNext(P.ch.id), p = nn[0];
      $('osd-sub').textContent = p ? p.t : 'Live';
      if (p) { fill = clamp((now() - p.s) / (p.e - p.s) * 100, 0, 100); pos = hm(p.s); left = hm(p.e); }
      if (nn[1]) next = 'Next  ·  ' + hm(nn[1].s) + '  ' + nn[1].t;
      $('osd-keys').textContent = 'OK  channel list     0  last channel     Red  ' + (isFav(P.ch) ? '★ favourite' : 'add favourite') + '     Info  audio';
    } else {
      $('osd-sub').textContent = P.sub || '';
      var t = posNow(), len = stb.GetMediaLen();
      if (len > 0) { fill = clamp(t / len * 100, 0, 100); pos = fmt(t); left = '−' + fmt(len - t); }
      if (P.paused) next = 'Paused';
      $('osd-keys').textContent = '▲  audio & subtitles     ◀ ▶  back 10 s / ahead 30 s     0  start over';
    }
    $('osd-fill').style.width = fill + '%'; $('osd-pos').textContent = pos; $('osd-left').textContent = left; $('osd-next').textContent = next;
    over('osd', { t: P.title || '', s: $('osd-sub').textContent, f: Math.round(fill * 100) / 100, p: pos, l: left, n: next, k: $('osd-keys').textContent, live: P.live ? 1 : 0 });
    clearTimeout(P.osdTimer);
    if (!P.paused) P.osdTimer = setTimeout(function () { over('osd', null); }, 4500);
  }
  function seek(delta) {
    if (delta > 0) learnSkip();
    var len = stb.GetMediaLen(), to = Math.max(0, posNow() + delta);
    if (len > 0) to = Math.min(to, len - 5);
    jump(to);
    osd();
  }
  function playerKey(c) {
    if (UN.on) {
      if (c == K.OK || c == K.PLAY) return upNextGo();
      if (c == K.BACK || c == K.EXIT || c == K.STOP) return stopPlayer();
      return;
    }
    if (TR.on) return tracksKey(c);
    if (MG.on) return mgKey(c);
    if (c == K.BACK || c == K.EXIT || c == K.STOP) return stopPlayer();
    if (c == K.INFO) return tracksOpen();
    if (P.live) {
      if (c == K.UP || c == K.CH_UP) return zap(1);
      if (c == K.DOWN || c == K.CH_DOWN) return zap(-1);
      if (c == K.OK) return mgOpen();
      if (c == K.RED) { toggleFav(P.ch); return osd(); }
      if (c == K.EPG) { stopPlayer(); tab = 'guide'; return show('guide'); }
      return osd();
    }
    if (c == K.UP) return tracksOpen();
    if (c == K.OK && P.skipNow) return doSkip();
    if (c == K.OK || c == K.PLAY) {
      P.paused = !P.paused;
      if (P.paused) stb.Pause(); else stb.Continue();
      return osd();
    }
    if (c == K.LEFT) return seek(-10);
    if (c == K.RIGHT) return seek(30);
    if (c == K.REW) return seek(-300);
    if (c == K.FFWD) return seek(300);
    if (c == K.NUM0) { jump(0); toast('Starting over', 1500); return setTimeout(osd, 300); }
    osd();
  }
  // MAG firmware calls window.stbEvent.onEvent(code, info) for player and HDMI events.
  window.stbEvent = {
    event: 0,
    onEvent: function (code) {
      code = +code;
      if (code == 4 && PV.on && !P.on) previewSet();
      if (code == 4 && P.on && !P.started) {
        P.started = P.played = true;
        if (P.net) P.net.open = Math.round((Date.now() - P.t0) / 100) / 10;
        if (P.live) [1, -1].forEach(function (d) { var l = P.list, i = l.indexOf(P.ch); if (i >= 0) liveNear(l[(i + d + l.length) % l.length]); }); // the channels next to this one
        setupSkips();
        if (P.rec) autoSubs();
        if (P.startPos > 5) setTimeout(function () {
          if (P.hold && stb.GetPosTime() < P.hold - 30) stb.SetPosTime(P.startPos); // the player ignored position:
          toast('Resumed at ' + fmt(P.startPos) + '   ·   press 0 to start over', 4000);
          setTimeout(osd, 400);
        }, 400);
      } else if (code == 1 && PV.on && !P.on) previewDead();
      else if (code == 1) onEnd();
      else if (code == 5 && PV.on && !P.on) previewDead();
      else if (code == 5 && P.on && (P.live || P.drops || P.started)) reconnect();
      else if (code == 5 && P.on) {
        var bad = P.rec;
        if (P.relay) { P.direct = bad.cmd; return playVod(bad, P.startPos, 0, true); }
        stopPlayer();
        if (!tryNextFile(bad, P.startPos)) toast("Can't play this right now", 4000);
      }
      else if (code == 8 && P.on) toast("Couldn't load those subtitles");
      if (code != 1 && code != 2 && code != 4 && code != 7) logEv('event ' + code + ' ' + String(arguments[1] || '').slice(0, 80) + ' standby=' + standby);
      // No wake on event 32 ("TV on"): it fires whenever the TV powers up, and waking then made the box's
      // One Touch Play pull the TV out of K TV onto HDMI 2. ktv-cec.sh wakes us only when the TV selects HDMI 2.
    },
    // Firmware leaving standby by itself (CEC from the TV, HDMI hot-plug): bring the home screen back.
    onStandBy: function (info) { // firmware passes a JSON string: {"prevState": 0, "nextState": 1}
      logEv('onStandBy ' + info);
      var s = info;
      try { if (typeof s == 'string') s = JSON.parse(s); } catch (e) {}
      standby = s && typeof s == 'object' ? +s.nextState != 0 : !!s; gxView();
      savePower();
      if (!standby) { ssStop(); lastKey = Date.now(); tab = 'home'; navFocus = false; show('home'); }
    }
  };
  function setPower(off) {
    logEv('power ' + (off ? 'off' : 'on'));
    if (off && P.on) stopPlayer();
    if (off) { previewStop(); PIN.ok = false; sleepOff(); remOff(); }
    standby = off; gxView();
    savePower();
    ssStop();
    stb.StandBy(off);
    if (!off) { lastKey = Date.now(); tab = 'home'; navFocus = false; show('home'); } // time asleep isn't idle: no screensaver on wake
  }
  // Last 200 events (power, HDMI, failed requests, crashes) in /mnt/Userfs/data/glasshome-events.json, for diagnosing wake-up from the TV.
  var EV = readJSON('glasshome-events.json') || [];
  // ktv-cec.sh leaves "wake <t>" / "sleep <t>" when the TV selects HDMI 2 or goes to standby. This page keeps
  // running in active standby, so it polls the note (simulated key presses don't reach it while asleep).
  var lastCmd = stb.LoadUserData('glasshome-cmd') || '';
  setInterval(function () {
    var c = stb.LoadUserData('glasshome-cmd') || '';
    if (c == lastCmd) return;
    lastCmd = c;
    logEv('cec helper: ' + c);
    if (c.indexOf('wake') == 0 && standby) setPower(false);
    else if (c.indexOf('sleep') == 0 && !standby) setPower(true);
  }, 1000);
  function savePower() {
    stb.SaveUserData('glasshome-power', standby ? 'off' : 'on'); // read by ktv-cec.sh
    // The page owns the front LED (1 normal, 2 standby); without this it stayed red after a restart from standby.
    try { stb.SetLedIndicatorMode(standby ? 2 : 1); } catch (e) {}
  }
  function logEv(s) { EV.push(new Date().toString().slice(4, 24) + ' ' + s); EV = EV.slice(-200); writeJSON('glasshome-events.json', EV); }

  // Failed provider requests and crashes go to the log too: repeats once, at most 100 a run, so a night offline doesn't wear the flash.
  var notes = 0;
  function note(s) { if (notes < 100 && String(EV[EV.length - 1]).slice(21) != s) { notes++; logEv(s); } }
  api.note = note;
  window.onerror = function (msg, file, line) { note('crash: ' + msg + ' ' + String(file).split('/').pop() + ':' + line); };

  // ---------- screensaver: the nature photos after 5 idle minutes ----------
  var lastKey = Date.now(), SS = { on: false, n: 0, front: 'a', timer: 0 };
  function ssNext() {
    var w = WALLPAPERS[Math.floor(Math.random() * WALLPAPERS.length)], back = SS.front == 'a' ? 'b' : 'a', img = new Image(), by = w.title + '  ·  ' + w.author;
    if (GX.on) return gx('ss', { u: decodeURI(location.pathname).replace(/[^\/]*$/, 'wallpapers/') + w.file, m: 's', c: by });
    img.onload = function () {
      if (!SS.on) return;
      $('ss-' + back).style.backgroundImage = 'url("wallpapers/' + w.file + '")';
      $('ss-' + back).className = 'ss-l on'; $('ss-' + SS.front).className = 'ss-l'; SS.front = back;
      $('ss-credit').textContent = by;
    };
    img.src = 'wallpapers/' + w.file;
  }
  function ssShow() { $('ss').className = GX.on ? '' : 'on'; gxView(); ssNext(); }
  function ssStart() { SS.on = true; ssShow(); SS.timer = setInterval(ssNext, 40000); }
  function ssStop() { if (!SS.on) return; SS.on = false; clearInterval(SS.timer); $('ss').className = ''; gxView(); }
  setInterval(function () { if (!SS.on && (!P.on || P.paused) && !standby && Date.now() - lastKey > IDLE_MS) ssStart(); }, 15000);

  // The box stays on for weeks: once a day, while nobody is watching, start the page afresh so memory can't build up and slow it down.
  var BORN = Date.now(), DAY = 24 * 3600e3;
  setInterval(function () {
    if (Date.now() - BORN > DAY && (standby || SS.on) && !P.on && !SLEEP.at && !RM.on) {
      persist(); writeJSON('glasshome-backup.json', store); // everything you watch and saved is on flash, so the fresh page picks it all up
      logEv('daily refresh'); location.reload();
    }
  }, 60e3);

  // ---------- phone remote: phone.html <-> ktv-stream phone (port 80) <-> this page ----------
  // Commands come as "<id> <url-encoded command>" lines; answers go out in glasshome-phone.json, a link to memory (/ram/ktv), so
  // nothing here touches the flash.
  var PH = { last: '', until: 0, at: 0, sent: '', ch: null, items: {}, far: {}, libs: {} };
  var PHKEY = { up: K.UP, down: K.DOWN, left: K.LEFT, right: K.RIGHT, ok: K.OK, back: K.BACK, menu: K.MENU, play: K.PLAY, stop: K.STOP, info: K.INFO,
    red: K.RED, tv: K.TV, epg: K.EPG, volup: K.VOL_UP, voldown: K.VOL_DOWN, mute: K.MUTE };
  // The commands after the one handled last. Not in the file any more = it was trimmed away, so everything left is new.
  function phoneNew(text, last) {
    var l = String(text || '').split('\n'), i, from = 0;
    l.pop(); // no line end yet = still being written
    for (i = 0; i < l.length; i++) if (l[i].split(' ')[0] == last) from = i + 1;
    return l.slice(from).map(function (s) {
      var k = s.indexOf(' '), c = '';
      try { c = decodeURIComponent(s.slice(k + 1)); } catch (e) {}
      return { id: s.slice(0, k), c: c };
    });
  }
  function phoneCmd(s) {
    var i = s.indexOf(':'), name = i < 0 ? s : s.slice(0, i), arg = i < 0 ? '' : s.slice(i + 1), r, from;
    if (name == 'hi') return;
    if (name == 'power') return setPower(!standby);
    if (standby) return;
    if (name == 'lib') return phoneLib(arg);
    if (name == 'key') { r = /^\d$/.test(arg) ? 48 + +arg : PHKEY[arg]; if (r) onKey(r); return; }
    if (name == 'sleep') return sleepCycle();
    if (PIN.on) return; // the rest would act behind the PIN box
    ssStop(); lastKey = Date.now();
    if (name == 'q') phoneSearch(arg);
    else if (name == 'ch' && D.byId.hasOwnProperty(arg)) { saveProgress(); playChannel(D.byId[arg], D.ch); }
    else if (name == 'cw' && (r = findResume('v' + arg))) { saveProgress(); if (r.next) playNextOf(r); else resume(r); }
    else if (name == 'item' && (PH.items.hasOwnProperty(arg) || PH.far.hasOwnProperty(arg))) {
      if (P.on) stopPlayer();
      from = view == 'detail' ? DT.from : view; navFocus = false;
      openDetail(PH.items[arg] || PH.far[arg]); DT.from = from; // from one title to another: Back still leaves the page
    }
    else if (name == 'seek' && P.on && !P.live && P.started) seek(+arg - posNow() || 0);
    else if (view != 'detail') return;
    else if (name == 'btn') {
      arg = arg.split(':');
      if (arg[1] == DT.show.id && DT.btns[+arg[0]]) { DT.area = 'btns'; DT.bi = +arg[0]; detailKey(K.OK); }
    }
    else if (name == 'ep') for (i = 0; i < DT.eps.length; i++) { if (DT.eps[i].id == arg) { DT.area = 'eps'; DT.ei = i; return detailKey(K.OK); } }
    else if (name == 'season') { DT.area = 'season'; detailKey(+arg < 0 ? K.LEFT : K.RIGHT); }
  }
  // Looking around on the phone leaves the TV alone: "lib:<category, or * to search>:<sort>:<page>:<words>" gets one page from the
  // provider, and it goes out in state.libs. The last three stay there, so two phones can browse at the same time.
  function phoneLib(arg) {
    var a = /^([^:]*):(\d):(\d{1,4}):([\s\S]*)$/.exec(arg), q = a ? trim(a[4]).slice(0, 30) : '', p;
    if (!a || !ready || !LB_SORT[a[2]] || !(a[1] == '*' ? q : (D.cats || []).some(function (c) { return c.id == a[1]; }))) return;
    p = { type: 'vod', action: 'get_ordered_list', category: a[1], sortby: LB_SORT[a[2]].id, movie_id: 0, season_id: 0, episode_id: 0, p: +a[3] };
    if (q) p.search = encodeURIComponent(q);
    api.load(p, function (r) {
      var d = (r && r.data) || [], old = Object.keys(PH.libs);
      if (Object.keys(PH.far).length > 3000) PH.far = {}; // days of browsing must not fill the memory
      if (old.length > 2) delete PH.libs[old[0]];
      delete PH.libs[arg]; // asked again: newest place
      PH.libs[arg] = { err: !r, n: r ? +r.total_items || 0 : 0, more: d.length > 0 && a[3] * (+r.max_page_items || 14) < +r.total_items,
        items: d.filter(function (x) { return +x.censored != 1; }).map(function (x) {
          var o = phoneItem(PH.far[x.id] = slimItem(x));
          o.sr = x.is_series == '1' || x.is_series === 1; o.d = trim(x.description).slice(0, 220);
          return o;
        }) };
      phoneOut();
    });
  }
  function phoneItem(x) { // a title as the phone shows it; remembered so a tap can open it. Locked titles stay off the phone.
    PH.items[x.id] = x;
    var r = findResume('v' + x.id);
    return { id: x.id, t: dispTitle(x.name), pic: pic(x.screenshot_uri), s: [+x.year > 0 ? x.year : '', quality(x.name)].filter(Boolean).join(' · '), pct: r && r.len ? pct(r) : 0 };
  }
  function phoneCats(l) { return l.map(function (c) { return [c.id, nice(c.title)]; }); }
  function phoneItems(l) { return l.filter(function (x) { return +x.censored != 1; }).slice(0, 40).map(phoneItem); }
  function phoneState() {
    var s = { at: 1, standby: standby, sleep: SLEEP.at, pin: PIN.on, chn: D.ch.length }, n, len;
    if (standby) return s;
    PH.items = {};
    s.fav = store.fav; s.libs = PH.libs;
    s.cats = { m: phoneCats(movieCats()), s: phoneCats(seriesCats()), l: phoneCats((D.genres || []).filter(function (g) { return !g.censored && g.id != '*'; })) };
    s.rows = { list: phoneItems(store.list), trend: phoneItems(TREND.items), te: phoneItems(TREND.te || []), hi: phoneItems(TREND.hi || []), picks: phoneItems(localItems('foryou')), cw: store.resume.slice(0, 15).map(function (r) {
      return { id: r.id, t: dispTitle(r.title), pic: r.pic, pct: r.next ? 0 : pct(r), left: r.next || !r.len ? 0 : Math.round((r.len - r.pos) / 60), s: r.kind != 'series' ? '' : r.next ? 'S' + r.next.season.num + ' E' + r.next.ep.num : 'S' + r.season.num + ' E' + r.ep.num };
    }) };
    if (P.on) {
      n = s.play = { t: P.title, s: P.sub, pic: P.rec && P.rec.pic || '', live: P.live, paused: P.paused, skip: P.skipNow ? P.skipNow.label : '', next: UN.on };
      if (P.live) { n.ch = P.ch.id; len = nowNext(P.ch.id)[0]; n.s = len ? len.t : 'Live'; }
      else if ((len = stb.GetMediaLen()) > 0) { n.len = Math.floor(len); n.pos = Math.floor(posNow()); }
    }
    if (view == 'detail') {
      n = s.dt = { id: DT.show.id, t: dispTitle(DT.show.title), pic: DT.show.pic, m: [DT.show.year, trim(DT.show.genres)].filter(Boolean).join('  ·  '), d: DT.show.desc.slice(0, 400), btns: DT.btns.map(function (b) { return b.id == 'list' && inList(DT.show.id) ? 'In My List' : b.label; }) };
      if (DT.series && DT.seasons[DT.si]) {
        len = findResume('v' + DT.show.id);
        n.season = DT.seasons[DT.si].name || 'Season ' + DT.seasons[DT.si].num; n.seasons = DT.seasons.length;
        n.eps = DT.eps.slice(0, 150).map(function (e) { return { id: e.id, n: e.num, t: epParts(e.name).t || 'Episode ' + e.num, on: !!len && len.ep.id == e.id }; }); // shortcut: first 150 episodes; page them if a show needs more
      }
    }
    if (view == 'search' && SR.q) s.sr = { q: SR.q, busy: SR.q.length >= 3 && SR.vq != SR.q, items: SR.vq == SR.q ? phoneItems(SR.vod) : [], ch: SR.chans.filter(function (c) { return c.censored != 1; }).map(function (c) { return [c.id, c.number, c.name]; }) };
    return s;
  }
  function phoneRound(text) {
    var l = phoneNew(text, PH.last), t = Date.now();
    l.forEach(function (x) { PH.last = x.id; PH.until = t + 40e3; try { phoneCmd(x.c); } catch (e) { logEv('phone "' + x.c.slice(0, 40) + '" ' + e); } });
    if (t < PH.until && (l.length || t - PH.at > 900)) phoneOut();
  }
  function phoneOut() {
    var j;
    PH.at = Date.now();
    if (!D.cats && ready && !PH.cat) { PH.cat = true; loadCats(function () { PH.cat = false; }); }
    if (!D.genres && ready && !PH.gen) { PH.gen = true; loadGenres(function () { PH.gen = false; }); }
    if (PH.ch != D.ch) { PH.ch = D.ch; writeJSON('glasshome-phone-ch.json', D.ch.filter(function (c) { return c.censored != 1; }).map(function (c) { return [c.id, c.number, c.name, c.g]; })); }
    j = JSON.stringify(phoneState());
    if (j != PH.sent) { PH.sent = j; stb.SaveUserData('glasshome-phone.json', j); }
  }
  // The answer comes the moment a phone presses something, or empty after 6 s; then the next question goes out.
  function phoneWait() {
    getJSON('http://127.0.0.1/wait?' + PH.last, function (text, st) {
      try { if (text) phoneRound(text); } catch (e) { note('phone ' + e); } // one bad round must not end the remote
      setTimeout(phoneWait, st == 200 ? 0 : 1000);
    }, null, true);
  }
  (function first() {
    getJSON('http://127.0.0.1/wait', function (text, st) {
      if (st != 200) return setTimeout(first, 2000);
      phoneNew(text, '').forEach(function (x) { PH.last = x.id; }); // sent before this page started: skip
      phoneWait();
    }, null, true);
  })();
  setInterval(function () { try { phoneRound(''); } catch (e) { note('phone ' + e); } }, 1000); // keeps the time on an open phone right

  // ---------- keys ----------
  document.addEventListener('keydown', function (e) {
    e.preventDefault();
    onKey(e.keyCode + (e.shiftKey ? 1000 : 0) + (e.altKey ? 2000 : 0));
  }, false);
  function onKey(c) {
    lastKey = Date.now();
    if (c == K.POWER) return setPower(!standby);
    if (standby) return;
    if (SLEEP.warned) { sleepOff(); return toast('Sleep timer off'); }
    if (SS.on) return ssStop();
    if (RM.on && (c == K.OK || c == K.BACK || c == K.EXIT)) {
      remOff();
      if (c == K.OK) { saveProgress(); playChannel(D.byId[RM.r.ch], D.ch); }
      return;
    }
    if (c == K.VOL_UP || c == K.VOL_DOWN) {
      var v0 = stb.GetVolume(), b = store.boost || 0;
      if (c == K.VOL_UP && v0 >= 100 && b < BOOSTS.length - 1) return setBoost(b + 1);
      if (c == K.VOL_DOWN && b) return setBoost(b - 1);
      var v = clamp(v0 + (c == K.VOL_UP ? 5 : -5), 0, 100);
      stb.SetMute(0); stb.SetVolume(v);
      return toast('Volume ' + v + (v == 100 ? '   ·   press again to boost' : ''), 1500);
    }
    if (c == K.MUTE) { var m = stb.GetMute() ? 0 : 1; stb.SetMute(m); return toast(m ? 'Muted' : 'Sound on', 1200); }
    if (c == K.MENU || (!P.on && (c == K.BACK || c == K.EXIT || c == K.TV || c == K.EPG))) { // you changed your mind: drop what was about to open
      P.want = null; clearTimeout(NUM.timer); NUM.buf = ''; over('num', null);
    }
    if (PIN.on && (c == K.MENU || (!P.on && (c == K.TV || c == K.EPG)))) pinKey(K.BACK); // don't leave the PIN box over the next screen
    if (c == K.MENU) { if (P.on) stopPlayer(); return openTab('home'); }
    if (c == K.TV && !P.on) return openTab('live');
    if (c == K.EPG && !P.on) return openTab('guide');
    if (PIN.on) return pinKey(c);
    if (c >= 48 && c <= 57 && view != 'search' && !(P.on && !P.live)) return numKey(c - 48);
    if (NUM.buf && c == K.OK) return numGo();
    if (view == 'player') return playerKey(c);
    if (navFocus && view != 'detail') return navKey(c);
    if (view == 'detail') detailKey(c);
    else if (view == 'live') liveKey(c);
    else if (view == 'guide') guideKey(c);
    else if (view == 'search') searchKey(c);
    else if (view == 'movies' || view == 'series') libKey(c);
    else browseKey(c);
  }

  // ---------- start ----------
  function tick() { var d = new Date(); gx('clk', clock(d)); $('clock').textContent = clock(d); $('ss-clock').textContent = clock(d); }
  function start() {
    var t0 = Date.now();
    api.login(function (p, err) {
      ready = !!p;
      if (p && p.parent_password) PIN.code = String(p.parent_password);
      if (!p) { toast('Could not connect: ' + err + '. Retrying…', 4000); return setTimeout(start, 15000); }
      console.log('KTV login ms=' + (Date.now() - t0));
      loadChannels();
      loadCats(function () {
        console.log('KTV cats ms=' + (Date.now() - t0));
        if (view == 'live' || view == 'guide' || view == 'search' || view == 'home' || view == 'movies' || view == 'series') show(view);
        setTimeout(function () { loadEpg(); }, 4000);
      });
    });
  }
  try { // the firmware's default subtitle size, so "Normal" means the same as before
    var pl = window.stbPlayerManager && stbPlayerManager.list && stbPlayerManager.list[0];
    if (pl && pl.subtitlesSize > 0) SUB_BASE = pl.subtitlesSize;
    logEv('start; subtitle size ' + (pl ? pl.subtitlesSize : 'n/a'));
  } catch (e) {}
  try { standby = !!(stb.GetStandByStatus && stb.GetStandByStatus()); } catch (e) {}
  savePower();
  // Deep standby (S3) suspends this page and did not wake when the TV switched to this input;
  // active standby (S1) keeps it running so CEC / HDMI wake-ups (sources 2, 3) reach it.
  try {
    var modes = stb.SupportedStandByModes, s1 = false; // a Qt list, not a JS array
    for (var mi = 0; mi < modes.length; mi++) if (modes[mi] == 1) s1 = true;
    if (s1 && stb.StandByMode != 1) { stb.StandByMode = 1; logEv('standby mode ' + stb.StandByMode + ' (wanted S1)'); }
  } catch (e) { logEv('standby mode error ' + e); }
  setInterval(tick, 10000);
  gxPost('{}', 700, function (r) { // is ktv-ui there? Then the browser doesn't draw at all
    if (r) { GX.on = true; GX.boot = r.boot; }
    tick(); show('home'); start();
    setInterval(function () { if (!GX.busy) gxSend(); }, 2000); // also notices when it was started afresh, or stopped
  });
})();
