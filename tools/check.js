// Self-check for the logic in home-screen-source/js/app.js that needs no box: node tools/check.js
var fs = require('fs'), assert = require('assert');
var src = fs.readFileSync(__dirname + '/../home-screen-source/js/app.js', 'utf8').replace(/\r\n/g, '\n');
function fn(name) { var m = new RegExp('^  function ' + name + '\\(.*(?:\\}$|\\n[\\s\\S]*?^  \\}$)', 'm').exec(src); assert(m, name); return m[0]; }
var names = ['trim', 'lc', 'quality', 'cleanTitle', 'normTitle', 'pickHit', 'langFit', 'matchTitle', 'mixTitles', 'pickTrailer', 'versions', 'nextVer', 'setVer', 'dueRem', 'introSkips', 'phoneNew'];
var A = new Function('D', names.map(fn).join('\n') + '\nreturn {' + names.map(function (n) { return n + ':' + n; }) + '};')({ cats: [{ id: '15', title: 'Telugu Movies' }, { id: '13', title: 'South Indian (Hindi-Dub)' }] });

var v = A.versions([{ id: 1, is_file: true, name: 'English / Ultra high quality (4K)' }, { id: 2, is_file: true, name: 'English / Excellent quality (1080)' },
  { id: 3, is_file: true, name: 'English / Excellent quality (1080)' }, { id: 4, name: 'not a file' }]);
assert.deepEqual(v.map(function (x) { return x.n; }), ['4K  ·  English', '1080p  ·  English', '1080p  ·  English (2)']);
var rec = {}; A.setVer(rec, v, '1080p  ·  English');
assert.equal(rec.cmd, '/media/file_2.mpg'); assert.deepEqual(rec.alts, ['/media/file_1.mpg', '/media/file_3.mpg']);
A.setVer(rec, v, 'gone'); assert.equal(rec.cmd, '/media/file_1.mpg');
assert.equal(A.nextVer(v, v[2].n), v[0]); assert.equal(A.nextVer(v, undefined), v[0]);

var list = [{ name: 'Eternals (Cam)', year: '2021', is_series: '0' }, { name: 'Eternals (Hindi)', year: '2021', is_series: 0 }, { name: 'Eternals', year: '1999', is_series: 0 }, { name: 'Eternals', year: '2021', is_series: '1' }];
assert.equal(A.matchTitle({ title: 'Eternals', release_date: '2021-11-03' }, list), list[1]);
assert.equal(A.matchTitle({ name: 'Eternals', media_type: 'tv' }, list), list[3]);
assert.equal(A.matchTitle({ title: '1917', release_date: '2019-12-25' }, [{ name: '2012', year: '2009' }, { name: '2012', year: '2019' }]), null);
var pd = [{ name: 'Peddi (Hindi)', year: '2026' }, { name: 'Peddi', category_id: '13', year: '2026' }, { name: 'Peddi (Cam)', category_id: '15', year: '2026' }, { name: 'Peddi (Telugu)', year: '2026' }], P1 = { title: 'Peddi', release_date: '2026-06-01', media_type: 'movie' };
assert.equal(A.matchTitle(P1, pd, 'telugu'), pd[3]); assert.equal(A.matchTitle(P1, pd.slice(0, 3), 'telugu'), pd[2]); assert.equal(A.matchTitle(P1, pd.slice(0, 2), 'telugu'), null);
assert.equal(A.matchTitle(P1, pd, 'hindi'), pd[0]); assert.deepEqual(A.mixTitles([1, 2, 3], ['a', 'b']), [1, 2, 'a', 3, 'b']);
assert.equal(A.normTitle('Fast & Furious'), A.normTitle('Fast and Furious'));
assert.equal(A.normTitle('Ocean’s Eleven'), A.normTitle("Oceans Eleven")); assert.equal(A.normTitle('Pokémon'), 'pokemon');
assert.equal(A.pickHit([{ title: 'Holiday Inn' }], 'Holiday video', 0), null); assert.equal(A.pickHit([{ title: 'K.G.F: Chapter 2' }], 'KGF Chapter 2', 2022).title, 'K.G.F: Chapter 2');
assert.equal(A.pickTrailer([{ site: 'YouTube', type: 'Clip', key: 'a' }, { site: 'YouTube', type: 'Teaser', official: true, key: 'b' }, { site: 'YouTube', type: 'Trailer', key: 'c' }]).key, 'c');
assert.equal(A.pickTrailer([]), null);

assert.deepEqual(A.introSkips({ intro: [{ start_ms: null, end_ms: 105000 }], credits: [{ start_ms: 3250000, end_ms: null }] }, 3300),
  [{ from: 0, to: 105, label: 'Skip Intro' }, { from: 3250, to: 3299, label: 'Skip Credits' }]);
assert.deepEqual(A.introSkips({ credits: [{ start_ms: 3400000, end_ms: null }] }, 3300), []); // another cut of the episode
var r = [{ s: 1000, e: 2000 }];
assert.equal(A.dueRem(r, 900), null); assert.equal(A.dueRem(r, 940), r[0]); assert.equal(A.dueRem(r, 1999), r[0]); assert.equal(A.dueRem(r, 2000), null);
assert.deepEqual(A.phoneNew('a q%3Aharry%20%26\nb key%3Aok\nc half', ''), [{ id: 'a', c: 'q:harry &' }, { id: 'b', c: 'key:ok' }]); // c has no line end yet
assert.deepEqual(A.phoneNew('a x\nb y\n', 'a'), [{ id: 'b', c: 'y' }]); assert.deepEqual(A.phoneNew('a x\nb y\n', 'b'), []);
assert.equal(A.phoneNew('m x\nn %E0%A4\n', 'gone').length, 2); assert.deepEqual(A.phoneNew('', ''), []);
console.log('all checks passed');
