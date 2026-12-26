// Checks the "Made for You" learner in app.js: node tools/check-taste.js [history.json]
// history.json = {w: [{h: play, t: its TMDB facts}], pool: [titles]}: hides each title you watched and measures how high the learner ranks it.
var fs = require('fs'), assert = require('assert');
var src = fs.readFileSync(__dirname + '/../home-screen-source/js/app.js', 'utf8').replace(/\r\n/g, '\n');
function fn(name) { var m = new RegExp('^  function ' + name + '\\(.*(?:\\}$|\\n[\\s\\S]*?^  \\}$)', 'm').exec(src); assert(m, name); return m[0]; }
var names = ['trim', 'tasteLang', 'tasteFeats', 'tasteStep', 'tasteSample', 'tasteSamples', 'tasteRank'];
var A = new Function(/^  var GENRE = [\s\S]*?\};/m.exec(src)[0] + names.map(fn).join('\n') + '\nreturn {' + names.map(function (n) { return n + ':' + n; }) + '};')();
var T = 1.8e12, Y = 2026;
function learn(seen, pool) { var m = { b: 0, w: {} }, s = A.tasteSamples(seen, pool, T, Y); for (var i = 0; i < 80; i++) A.tasteStep(m, s); return m; }
function film(id, g, y) { return { id: id, media_type: 'movie', title: 'F' + id, release_date: String(y || 2026), g: [g], l: 'te', v: 7, n: 100 }; }

var pool = []; for (var i = 0; i < 90; i++) pool.push(film(i, [35, 18, 27][i % 3]));
var seen = [1, 2, 3, 4].map(function (n) { return { h: { id: n, title: 'W' + n, t: T, p: 1 }, x: film(500 + n, 35), recs: [] }; });
var top = A.tasteRank(learn(seen, pool), seen, pool, T, Y);
assert(top.slice(0, 30).every(function (c) { return c.x.g[0] == 35 && c.why == 'You often pick Comedy'; }), 'comedy fan gets comedies');
var no = [5, 6, 7].map(function (n) { return { h: { id: n, title: 'N' + n, t: T, no: true }, x: film(500 + n, 27), recs: [] }; });
top = A.tasteRank(learn(seen.concat(no), pool), seen.concat(no), pool, T, Y);
assert(top.slice(-30).every(function (c) { return c.x.g[0] == 27; }), '"Not for me" on horror puts horror last');
assert.equal(A.tasteSample({ t: T - 9e8, p: 0.05 }, film(1, 35), T, Y).y, 0); // left after a few minutes = a no
assert.equal(A.tasteSample({ t: T - 9e8 }, film(1, 35), T, Y).y, 1);
seen[0].recs = [600, 601, 602, 603].map(function (n) { return film(n, 35); });
top = A.tasteRank(learn(seen, pool), seen, pool, T, Y);
assert.equal(top.filter(function (c) { return c.why == 'Because you watched W1'; }).length, 2);
assert(!top.some(function (c) { return c.x.id == 501; }), 'never something already watched');
console.log('taste checks passed');

if (process.argv[2]) {
  var d = JSON.parse(fs.readFileSync(process.argv[2], 'utf8')); T = d.w[0].h.t;
  var slim = function (x) { return { id: x.id, media_type: x.kd, title: x.name, release_date: String(x.y), g: x.g, l: x.l, v: x.v || 0, n: x.n || 0 }; };
  var used = {}, W = d.w.filter(function (w) { return w.t && !used[w.t.id] && (used[w.t.id] = 1); }).map(function (w) { return { h: w.h, x: slim(w.t), recs: w.t.recs.slice(0, 12).map(slim) }; });
  var all = d.pool.map(slim).filter(function (x) { return !used[x.id]; }), learnOn = all.filter(function (x, i) { return i % 3 == 0; }), judge = all.filter(function (x, i) { return i % 3; });
  var ranks = W.map(function (h) {
    var m = learn(W.filter(function (w) { return w != h; }), learnOn), sc = function (x) { return A.tasteFeats(x, Y).reduce(function (s, f) { return s + (m.w[f] || 0); }, m.b); }, me = sc(h.x);
    var same = judge.filter(function (x) { return A.tasteLang(x.l) == A.tasteLang(h.x.l); });
    return same.reduce(function (n, x) { var s = sc(x); return n + (s > me ? 1 : s == me ? 0.5 : 0); }, 0) / same.length;
  });
  console.log('hidden titles rank in the top ' + Math.round(100 * ranks.reduce(function (a, b) { return a + b; }) / ranks.length) + '% on average (50% = guessing), ' + ranks.filter(function (r) { return r <= 0.25; }).length + ' of ' + ranks.length + ' in the top quarter');
  var t0 = Date.now(), m = learn(W, all); console.log('learning took ' + (Date.now() - t0) + ' ms on this PC');
  top = A.tasteRank(m, W, all, T, Y);
  ['telugu', 'hindi', ''].forEach(function (l) { console.log('\n' + (l || 'other')); top.filter(function (c) { return A.tasteLang(c.x.l) == l; }).slice(0, 7).forEach(function (c) { console.log('  ' + c.x.title + ' (' + c.x.release_date + ')  -  ' + c.why); }); });
}
