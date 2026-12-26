import json, urllib.request, time, sys
W = sys.argv[1]; P = 'http://127.0.0.1:8097/'; pics = [W + '/nature-%02d.jpg' % i for i in range(1, 13)]
def post(o): return urllib.request.urlopen(urllib.request.Request(P, json.dumps(o).encode()), timeout=20).read().decode()
def shot(n): d = urllib.request.urlopen(P + 'shot', timeout=20).read(); open(n.replace('.png','.ppm'),'wb').write(d); return len(d)
def stat(): return urllib.request.urlopen(P + 'stat', timeout=20).read().decode()
it = lambda n: [pics[n % 12] if n % 7 != 5 else '', 'Title number %d' % n, 40 if n % 5 == 1 else 0, 'S1 E%d' % n if n % 6 == 2 else 'New episode' if n % 6 == 4 else '', 1 if n % 6 == 4 else 0, 'CAM' if n % 4 == 1 else '4K' if n % 4 == 3 else '', 1 if n % 9 == 8 else 0]
nav = {'t': [['Home', ''], ['Live TV', ''], ['Guide', ''], ['Movies', ''], ['Series', ''], ['Search', 'search'], ['Sleep', 'moon']], 'c': 0, 'f': -1}
rows = [{'k': k, 't': t, 'h': h} for k, t, h in (('cw', 'Continue Watching', 'Remove'), ('mylist', 'My List', 'Remove'), ('trend', 'Trending Now', 'This product uses the TMDB API but is not endorsed or certified by TMDB'), ('c1', 'Telugu Movies', ''), ('c2', 'Hindi Series', ''))]
m = {'nav': nav, 'clk': '1:18 AM', 'rows': rows, 'f': {'r': 0, 'on': True, 'x': {'cw': [0, 0]}}, 'bg': {'u': pics[0], 'm': 'b'},
     'bb': {'t': 'A Film With a Name', 'm': {'q': 'CAM', 'i': '7.4', 'x': '2026  Â·  3h 20m  Â·  Action, Drama'}, 'p': 43, 's': '1:52:10 left', 'd': 'A long description that goes over two lines so we can see how the text wraps here and whether the end of it is cut off cleanly with three dots, as it should be on the television screen.'}, 'v': 'home'}
for r in rows: m[r['k'] + ':0'] = [it(i) for i in range(20)]

print(post(m)); time.sleep(2); shot('s1.png')
post({'f': {'r': 0, 'on': True, 'x': {'cw': [1, 0]}}}); time.sleep(.07); shot('s2.png'); time.sleep(.5)
nav['f'] = 0; post({'nav': nav, 'f': {'r': 0, 'on': False, 'x': {'cw': [1, 0]}}}); time.sleep(.6); shot('s3.png')
nav['f'] = 1; post({'nav': nav}); time.sleep(.05); shot('s4.png'); time.sleep(.5)
nav['f'] = -1; post({'nav': nav, 'toast': 'Added to My List'}); time.sleep(.13); shot('s5.png'); time.sleep(.8); shot('s6.png'); post({'toast': None}); time.sleep(.5)
nav['c'] = 3; lib = {'k': 'm1', 'cats': ['Sort: Newest'] + ['Category %d' % i for i in range(1, 30)], 'li': 3, 'cat': 2, 'cs': 0, 'area': 'grid', 'top': 0, 'fi': 7, 'n': 60, 'lbl': 'Telugu Movies  ·  1,234 titles', 't': 'Some film title', 'm': {'q': '4K', 'i': '8.1', 'x': '2025  ·  Drama'}}
post({'nav': nav, 'lib': lib, 'L:0': [it(i) for i in range(60)], 'bg': {'u': pics[5], 'm': 'd'}, 'v': 'lib'}); time.sleep(1.5); shot('s7.png')
lib['area'] = 'cats'; post({'lib': lib}); time.sleep(.5); shot('s8.png'); lib['li'] = 4; post({'lib': lib}); time.sleep(.05); shot('s9.png'); time.sleep(.4)
dt = {'t': 'The Long Name of a Film Page That Wraps', 'm': {'q': 'CAM', 'i': '7.4', 'x': '2026  ·  3h 20m  ·  Action'}, 'd': 'Text of the film. ' * 24, 'c': 'Starring Somebody One, Somebody Two, Somebody Three', 'b': [['Resume 1:03:20', 'play'], ['Start Over', ''], ['My List', 'plus'], ['4K', ''], ['Not for me', '']], 'f': 0, 'ser': 1}
eps = {'k': 's1', 's': 'Season 1', 'sn': 1, 'sf': 0, 'n': 30, 'ei': 0, 'top': 0, 'on': False}
post({'dt': dt, 'eps': eps, 'E:0': [['%d.  Episode name %d' % (i + 1, i + 1), '45m  ·  Wed, Oct 21', 30 if i == 2 else 0] for i in range(30)], 'bg': {'u': pics[7], 'm': 'a'}, 'v': 'dt'}); time.sleep(.16); shot('s10.png'); time.sleep(1.2); shot('s11.png')
dt['f'] = 1; post({'dt': dt}); time.sleep(.06); shot('s12.png'); time.sleep(.4)
dt['f'] = -1; eps.update(ei=3, on=True); post({'dt': dt, 'eps': eps}); time.sleep(.6); shot('s13.png')
post({'pin': {'n': 2, 't': 'Enter your parental PIN'}, 'num': {'d': '215', 'n': 'Star Maa HD'}, 'rem': {'l': 'STARTING NOW', 't': 'India v Australia', 'c': 'Star Sports 1  ·  OK to watch  ·  Back to dismiss'}, 'v': 'lib'}); time.sleep(1); shot('s14.png')
nav['c'] = 1; lv = {'g': ['Favourites', 'All channels'] + ['Genre %d' % i for i in range(1, 25)], 'gi': 1, 'gs': 0, 'area': 'list', 'k': 'all', 'ci': 2, 'cs': 0, 'from': 0, 'empty': '', 'r': [[str(100 + i), 'Channel name %d' % i, i % 3 == 0, 'Programme on now %d' % i, (i * 13) % 100, i == 4] for i in range(18)],
  'i': {'t': 'Evening News', 'tm': '7:00 PM – 8:00 PM', 'none': 0, 'p': 40, 'd': 'What happened today, with a longer line that goes over two rows of text here.', 'nt': 'Late Film', 'ntm': '8:00 PM – 10:00 PM', 'fav': 'Red button: add to Favourites'}}
post({'pin': None, 'num': None, 'rem': None, 'nav': nav, 'lv': lv, 'lvm': 'Loading…', 'bg': {'u': '', 'm': 'd'}, 'v': 'live'}); time.sleep(1.2); shot('s15.png')
lv.update(ci=9, cs=2); post({'lv': lv, 'lvm': None}); time.sleep(.09); shot('s16.png'); time.sleep(.5)
nav['c'] = 2; T = 72000; rng = lambda i: [[T - 1800 + j * 2400 + (i % 3) * 600, T - 1800 + (j + 1) * 2400 + (i % 3) * 600, 'Programme %d-%d' % (i, j), '7:00 – 7:40 PM', 1 if j == 1 else 0, 1 if (i, j) == (2, 2) else 0] for j in range(4)]
gd = {'day': 'Today, Dec 26', 'ask': 'Remind me', 'start': T, 'ri': 2, 'rs': 0, 'from': 0, 'fi': 2, 'ruler': [[T + k * 1800, '%d:%02d PM' % (8 + k // 2, 30 * (k % 2))] for k in range(-1, 6)], 'r': [{'n': str(100 + i), 't': 'Channel %d' % i, 'p': rng(i)} for i in range(16)], 'now': T + 1500}
post({'nav': nav, 'gd': gd, 'v': 'guide'}); time.sleep(1); shot('s17.png'); gd.update(ri=3, fi=1); post({'gd': gd}); time.sleep(.06); shot('s18.png')
nav['c'] = 5; sr = {'q': 'star', 'area': 'kb', 'ki': 8, 'foc': -1, 'ch': [['215', 'Star Maa HD'], ['216', 'Star Plus'], ['301', 'Star Sports 1 Hindi']], 'st': '14', 'rs': 0, 'k': 'star', 'more': 'Down for more results', 'hint': []}
post({'nav': nav, 'sr': sr, 'S:0': [it(i) for i in range(14)], 'v': 'search'}); time.sleep(1.2); shot('s19.png'); sr.update(area='res', foc=5); post({'sr': sr}); time.sleep(.7); shot('s20.png'); sr.update(foc=1); post({'sr': sr}); time.sleep(.6); shot('s21.png')
sr.update(q='', ch=[], hint=['Type with the keyboard on the left.', 'Channels appear as you type; movies and shows after 3 letters.', '', 'Tip: press a number on the remote anywhere to jump to that channel.'], area='kb', foc=-1); post({'sr': sr, 'S:0': []}); time.sleep(.6); shot('s22.png')
print(stat()); post({'v': ''}); time.sleep(.6); print(stat())
