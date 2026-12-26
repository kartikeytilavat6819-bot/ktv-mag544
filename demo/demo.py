"""K TV without the box: every screen with a made-up catalogue and free photos.

    python demo/demo.py page   out/   the web page in Chromium, drawing by itself (needs: pip install playwright; playwright install chromium)
    python demo/demo.py engine out/   the same screens from ktv-ui (Windows only, needs pillow; build it first: cd ktv-ui && cargo build --release,
                                      and put libEGL.dll, libGLESv2.dll and d3dcompiler_47.dll from a Chromium folder next to ktv-ui.exe)
"""
import io, json, mimetypes, os, subprocess, sys, time, urllib.request
from urllib.parse import parse_qs, urlparse

HERE = os.path.dirname(os.path.abspath(__file__)); HOME = os.path.join(HERE, "..", "home-screen-source"); WALL = os.path.abspath(os.path.join(HOME, "wallpapers")).replace("\\", "/")
src = open(os.path.join(HOME, "js", "wallpapers.js"), encoding="utf-8").read()
PHOTOS = [(p["file"], p["title"].split(",")[0]) for p in json.loads(src[src.index("["):src.rindex("]") + 1])]
CATS = ["Mountains", "Water and Coast", "Forests", "Night Skies", "Deserts", "Nature Series"]
CHANNELS = ["Summit HD", "Coastline", "Forest One", "Night Sky HD", "Desert Live", "Rivers", "Aurora TV", "Alpine News", "Wild Kids", "Ocean 4K", "Trail Sports"]
SHOWS = ["Morning Light", "The Long Walk", "Tides", "Above the Clouds", "Field Notes", "First Snow", "Quiet Places"]
TEXT = "A quiet hour with one of the most beautiful places on Earth, filmed at first light and left without a word of narration."
film = lambda n: PHOTOS[n % 12]


def page(out):
    from playwright.sync_api import sync_playwright
    t0 = int(time.time()) // 1800 * 1800
    vod = lambda n, c: {"id": str(n + 1), "name": film(n)[1], "screenshot_uri": "/wallpapers/" + film(n)[0], "description": TEXT, "year": "2026", "time": "132", "genres_str": "Nature, Documentary", "rating_imdb": "8.1", "is_series": 0, "category_id": c, "censored": 0}

    def reply(q):
        a = q.get("action")
        if a == "handshake": return {"token": "demo"}
        if a == "get_profile": return {"status": 0}
        if a == "get_categories": return [{"id": str(i + 1), "title": t} for i, t in enumerate(CATS)]
        if a == "get_genres": return [{"id": "*", "title": "All"}, {"id": "1", "title": "Nature"}, {"id": "2", "title": "News"}, {"id": "3", "title": "Sports"}, {"id": "4", "title": "Kids"}]
        if a == "get_all_channels": return {"data": [{"id": str(i + 1), "number": 101 + i, "name": c, "cmd": "x", "tv_genre_id": "1", "censored": 0} for i, c in enumerate(CHANNELS)]}
        if a == "get_epg_info": return {"data": {str(i + 1): [{"start_timestamp": s, "stop_timestamp": s + 2400, "name": SHOWS[(i + j) % 7], "descr": TEXT} for j in range(6) for s in [t0 - 1800 + (i % 3) * 600 + j * 2400]] for i in range(len(CHANNELS))}}
        if a == "create_link": return {"cmd": "demo", "error": ""}
        if a == "get_ordered_list" and q.get("movie_id", "0") == "0" and not q.get("search"):
            c = int(q["category"]) if q.get("category", "").isdigit() else 1; return {"data": [vod((c * 3 + i) % 12, str(c)) for i in range(12)], "total_items": 12, "max_page_items": 14}
        return {"data": [], "total_items": 0}

    def serve(route):
        u = urlparse(route.request.url)
        if u.hostname != "demo": return route.abort()
        if u.path.endswith("load.php"): return route.fulfill(json={"js": reply({k: v[0] for k, v in parse_qs(u.query).items()})})
        f = os.path.join(HOME, u.path.strip("/") or "index.html")
        if u.path == "/js/config.js": return route.fulfill(body="var KTV = { portal: 'http://demo', tv: '' };", content_type="text/javascript")
        return route.fulfill(path=f, content_type=mimetypes.guess_type(f)[0] or "application/octet-stream") if os.path.isfile(f) else route.fulfill(status=404)

    seen = lambda n, pos: {"key": "v%d" % (n + 1), "id": str(n + 1), "cat": "1", "title": film(n)[1], "kind": "movie", "pic": "/wallpapers/" + film(n)[0], "pos": pos, "len": 7920, "t": int(time.time() * 1000) - n, "cmd": "/media/file_1.mpg", "alts": [], "vers": [], "ver": "", "desc": TEXT, "year": "2026"}
    files = {"glasshome.json": json.dumps({"resume": [seen(0, 4900), seen(8, 1500)], "cats": [{"id": str(i + 1), "title": t} for i, t in enumerate(CATS)]})}
    box = """(() => { const files = %s, has = { LoadUserData: f => files[f] || '', SaveUserData: (f, s) => { files[f] = s; }, RDir: () => '', GetVolume: () => 50, Version: () => '1', GetPosTime: () => 0,
        GetMediaLen: () => 0, SupportedStandByModes: [1], StandByMode: 1, GetStandByStatus: () => false, GetMute: () => 0 }; window.gSTB = new Proxy(has, { get: (o, k) => k in o ? o[k] : () => '' }); })()""" % json.dumps(files)
    with sync_playwright() as p:
        b = p.chromium.launch(); g = b.new_page(viewport={"width": 1920, "height": 1080}); g.on("pageerror", lambda e: print("page error:", e)); g.add_init_script(box); g.route("**/*", serve); g.goto("http://demo/"); g.add_style_tag(content="html{background:#000!important}")  # the video would show through here
        keys = lambda *l: [(g.keyboard.press(k), g.wait_for_timeout(150)) for k in l]; shot = lambda n: (g.wait_for_timeout(1500), g.screenshot(path=os.path.join(out, n + ".png")))
        g.wait_for_timeout(2500); shot("home")
        for n, right in (("live", 1), ("guide", 1), ("movies", 1)): keys(*["ArrowUp"] * 9, *["ArrowLeft"] * (9 if n == "movies" else 0), *["ArrowRight"] * (3 if n == "movies" else right), "Enter"); keys("ArrowDown"); shot(n)
        b.close()


def engine(out):
    from PIL import Image
    d = os.path.join(HERE, "..", "ktv-ui", "target", "release"); url = "http://127.0.0.1:8097/"; e = subprocess.Popen([os.path.join(d, "ktv-ui"), "8097"], cwd=d); time.sleep(1.2)
    post = lambda o, wait=1.6: (urllib.request.urlopen(urllib.request.Request(url, json.dumps(o).encode()), timeout=20).read(), time.sleep(wait))
    shot = lambda n: Image.open(io.BytesIO(urllib.request.urlopen(url + "shot", timeout=20).read())).convert("RGB").save(os.path.join(out, n + ".png"))
    pic = lambda n: WALL + "/" + film(n)[0]; it = lambda n, p=0: [pic(n), film(n)[1], p, "", 0, "4K" if n % 5 == 4 else "", 0]
    nav = {"t": [["Home", ""], ["Live TV", ""], ["Guide", ""], ["Movies", ""], ["Series", ""], ["Search", "search"], ["Sleep", "moon"]], "c": 0, "f": -1}; meta = {"q": "4K", "i": "8.1", "x": "2026  ·  2h 12m  ·  Nature, Documentary"}
    try:
        rows = [{"k": k, "t": t, "h": h} for k, t, h in (("cw", "Continue Watching", "Remove"), ("c1", CATS[0], ""), ("c2", CATS[1], ""))]
        post({"nav": nav, "clk": "10:42 AM", "rows": rows, "f": {"r": 0, "on": True, "x": {"cw": [0, 0]}}, "bg": {"u": pic(0), "m": "b"}, "bb": {"t": film(0)[1], "m": meta, "p": 62, "s": "50:20 left", "d": TEXT}, "v": "home",
              "cw:0": [it(0, 62), it(8, 19)], "c1:0": [it(3 + i) for i in range(12)], "c2:0": [it(6 + i) for i in range(12)]}, 2.2); shot("home")
        nav["f"] = 0; post({"nav": nav, "f": {"r": 0, "on": False, "x": {"cw": [0, 0]}}}, .7); nav["f"] = 3; post({"nav": nav}, .09); shot("moving"); time.sleep(.6); nav["f"] = -1
        nav["c"] = 1; post({"nav": nav, "bg": {"u": pic(0), "m": "d"}, "v": "live", "lv": {"g": ["Favourites", "All", "Nature", "News", "Sports", "Kids"], "gi": 1, "gs": 0, "area": "list", "k": "all", "ci": 1, "cs": 0, "from": 0, "empty": "",
              "r": [[str(101 + i), c, False, SHOWS[i % 7], (i * 23 + 35) % 100, i == 0] for i, c in enumerate(CHANNELS)], "i": {"t": SHOWS[1], "tm": "10:30 AM – 11:10 AM", "none": 0, "p": 58, "d": TEXT, "nt": SHOWS[2], "ntm": "11:10 AM – 11:50 AM", "fav": "Red button: add to Favourites"}}}); shot("live")
        T = 72000; clock = lambda s: "%d:%02d" % ((37800 + s - T) // 3600, (37800 + s - T) % 3600 // 60)
        prog = lambda i: [[s, s + 2400, SHOWS[(i + j) % 7], "%s – %s" % (clock(s), clock(s + 2400)), 1 if j == 1 else 0, 0] for j in range(4) for s in [T - 1800 + (i % 3) * 600 + j * 2400]]
        nav["c"] = 2; post({"nav": nav, "v": "guide", "gd": {"day": "Today", "ask": "Remind me", "start": T, "ri": 1, "rs": 0, "from": 0, "fi": 1, "ruler": [[T + k * 1800, clock(T + k * 1800) + (" AM" if k < 3 else " PM")] for k in range(-1, 5)], "r": [{"n": str(101 + i), "t": c, "p": prog(i)} for i, c in enumerate(CHANNELS)], "now": T + 720}}); shot("guide")
        nav["c"] = 3; post({"nav": nav, "bg": {"u": pic(4), "m": "d"}, "v": "lib", "L:0": [it(3 + i) for i in range(12)], "lib": {"k": "m1", "cats": ["Sort: Newest"] + CATS[:5], "li": 1, "cat": 0, "cs": 0, "area": "grid", "top": 0, "fi": 1, "n": 12, "lbl": CATS[0] + "  ·  12 titles", "t": film(4)[1], "m": meta}}); shot("movies")
        post({"bg": {"u": pic(5), "m": "a"}, "v": "dt", "dt": {"t": film(5)[1], "m": meta, "d": TEXT, "c": "", "b": [["Play", "play"], ["My List", "plus"], ["4K", ""]], "f": 0, "ser": 0}}); shot("film")
    finally: e.kill()


if len(sys.argv) != 3 or sys.argv[1] not in ("page", "engine"): sys.exit(__doc__)
os.makedirs(sys.argv[2], exist_ok=True); globals()[sys.argv[1]](sys.argv[2])
