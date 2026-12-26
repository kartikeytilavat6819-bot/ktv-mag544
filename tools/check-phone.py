"""The phone page in Safari's engine at iPhone size against a stand-in box: python check-phone.py [real state.json, ch.json folder] [folder for screenshots] [small] [1 or 2 = only that half; both halves can run at the same time]
Checks that every tap sends the right command and that the sheet, tabs, list, PIN, sleep and lost states work."""
import http.server, json, os, sys, threading, time, urllib.parse
from playwright.sync_api import sync_playwright
here = os.path.dirname(os.path.abspath(__file__)); data = sys.argv[1] if len(sys.argv) > 1 else ""; out = sys.argv[2] if len(sys.argv) > 2 else ""
it = lambda i, t, **k: dict({"id": str(i), "t": t, "pic": "", "s": "2026", "pct": 0}, **k)
SIZE = (402, 874) if "small" in sys.argv else (440, 956)  # iPhone 18 Pro, 17 Pro Max
S = json.load(open(data + "/home.json", encoding="utf8")) if data else {"at": 1, "standby": False, "sleep": 0, "pin": False, "chn": 300, "fav": ["7"], "cats": {"m": [["15", "Telugu Movies"], ["48", "4K Movies (Hindi)"], ["1", "Hindi Movies"], ["114", "Netflix"], ["7", "BluRay"]], "s": [["6", "Web Series (Hindi)"]], "l": [["1", "Sports"], ["2", "Hindi"]]}, "rows": {
    "cw": [it(1, "Trap (English)", pct=5, left=99), it(2, "Second")], "list": [], "trend": [it(3, "Harry <b>Potter</b>"), it(4, "Four")], "te": [it(5, "Five")], "hi": [], "picks": [it(6, "Six")]}}
CH = json.load(open(data + "/ch.json", encoding="utf8")) if data else [[str(i), i, f"Channel {i}", str(i % 2 + 1)] for i in range(1, 301)]
PART = [a for a in sys.argv[3:] if a in ("1", "2")]; S["chn"] = len(CH); base = json.dumps(S); got = []; down = mute = False

class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        if down: self.connection.close(); return
        p = self.path; body, kind = b"", "application/json"
        if p == "/": body, kind = open(here + "/../home-screen-source/phone.html", "rb").read(), "text/html; charset=utf-8"
        elif p.startswith("/font"): body, kind = open(here + f"/../ktv-ui/fonts/inter-{p[5:]}.ttf", "rb").read(), "font/ttf"  # stands in for the iPhone's own font
        elif p == "/s": body = json.dumps(S).encode()
        elif p == "/ch": body = json.dumps(CH).encode()
        elif p.startswith("/c?") and self.headers.get("X-KTV"):
            c = urllib.parse.unquote(p[3:])
            if c.startswith("lib:") and not mute:  # one page of a list: 14 titles, every other one a series; three pages
                k = c[4:]; page = int(k.split(":")[2]); pool = [x for r in S["rows"].values() for x in r]
                S.setdefault("libs", {})[k] = {"err": False, "n": 40, "more": page < 3, "items": [dict(pool[(page * 14 + i) % len(pool)], id=f"L{page}-{i}", sr=bool(i % 2), d="What it is about.") for i in range(14)]}
            if c != "hi": got.append(c)
        self.send_response(200); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)

srv = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
bad = 0
def ok(name, cond, info=""):
    global bad
    if not cond: bad += 1; print("FAIL", name, info)
def now(**k): S.clear(); S.update(json.loads(base)); S.update(k)

with sync_playwright() as p:
    W, H = SIZE; b = (p.chromium if out else p.webkit).launch()  # Safari's engine on a PC doesn't draw the blur, so the pictures come from Chrome's
    cx = b.new_context(viewport={"width": W, "height": H}, device_scale_factor=2 if out else 1, has_touch=True, is_mobile=True, user_agent="Mozilla/5.0 (iPhone; CPU iPhone OS 18_7 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Mobile/15E148 Safari/604.1")
    pg = cx.new_page(); errs = []; pg.on("pageerror", lambda e: errs.append(str(e)))
    n = [0]
    def shot(name, wait=700):
        pg.wait_for_timeout(wait); n[0] += 1
        if out: pg.screenshot(path=f"{out}/phone-{n[0]}-{name}.png")
    def want(name, f, cmds, need=False):
        if out and not need: return  # the screenshot run only opens the screens
        got.clear(); f(); end = time.time() + 4
        while time.time() < end and len(got) < len(cmds): time.sleep(.05)
        time.sleep(.1); g = [c for c in got if c in cmds or not c.startswith("lib:")]; ok(name, g == cmds, got)  # the next page of a list is fetched ahead
    def until(name, js):
        try: pg.wait_for_function(js, timeout=9000)
        except Exception: ok(name, False)
    tab = lambda t: pg.locator(f"[data-t={t}]").tap()
    mode = "SH.mode"; rows = S["rows"]; first, other = rows["cw"][0], rows["trend"][1]
    pg.add_init_script("addEventListener('DOMContentLoaded', () => { const s = document.createElement('style'); s.textContent = '@font-face{font-family:Inter;src:url(/font400);font-weight:400}@font-face{font-family:Inter;src:url(/font600);font-weight:600}@font-face{font-family:Inter;src:url(/font700);font-weight:700}:root{--top:62px;--bot:34px}'; document.head.append(s); })")  # opened from the Home Screen: clock above, bar below
    pg.goto(f"http://127.0.0.1:{srv.server_port}/"); until("home shows", "document.querySelector('#hero .card')"); pg.wait_for_load_state("networkidle"); shot("home", 1600)
    if PART != ["2"]:
        want("resume", lambda: pg.locator("#hero .pill").tap(), ["cw:" + first["id"]])
        # a title: its sheet opens at once, the buttons follow
        want("open a title", lambda: pg.get_by_role("button", name=other["t"]).first.tap(), ["item:" + other["id"]], True)
        ok("sheet at once", pg.evaluate(mode) == "dt")
        eps = [{"id": f"e{i}", "n": i, "t": t, "on": i == 2} for i, t in enumerate(["The Boy Who Lived", "The Sorting Hat", "The Midnight Duel", "The Mirror"], 1)]
        dt = {"id": other["id"], "t": other["t"], "pic": other["pic"], "m": "2026  ·  Action, Adventure", "d": "A long rivalry comes to a head when an old enemy returns and the heroes have one last chance to stop him.", "btns": ["Play S1:E2", "My List", "Trailer"], "season": "Season 1", "seasons": 2, "eps": eps}
        S["dt"] = dt; until("buttons arrive", "document.querySelectorAll('.acts .pill').length == 3"); shot("title", 1200)
        want("season", lambda: pg.get_by_label("Next season").tap(), ["season:1"])
        want("episode", lambda: pg.locator("#body .li").nth(2).tap(), ["ep:e3"], True)
        want("closing after play does not press Back", lambda: (pg.go_back(), time.sleep(.3)), [], True)
        ok("sheet closed by the phone's Back", pg.evaluate(mode) == "")
        pg.wait_for_timeout(600); pg.locator("#mini .o").tap(); pg.wait_for_timeout(600)
        want("pull down closes and leaves the title", lambda: (pg.mouse.move(206, pg.locator("#grab").bounding_box()["y"] + 15), pg.mouse.down(), pg.mouse.move(206, 700, steps=5), pg.mouse.up(), time.sleep(.3)), ["key:back"], True)
        # a film
        now(play={"t": first["t"], "s": "", "pic": first["pic"], "live": False, "paused": False, "skip": "", "next": False, "len": 6300, "pos": 1980}); until("film bar", "document.querySelector('#mini:not([hidden])')"); pg.wait_for_timeout(600)
        pg.evaluate("scrollTo(0,420)"); shot("home-playing", 900); pg.evaluate("scrollTo(0,0)")
        want("pause from the bar", lambda: pg.locator("#mini").get_by_label("Pause").tap(), ["key:play"])
        pg.locator("#mini .o").tap(); shot("now-playing", 1100)
        want("ahead 30", lambda: pg.get_by_label("Ahead 30 seconds").tap(), ["key:right"])
        want("scrub", lambda: pg.evaluate("(r=>{r.value=3000;r.oninput();r.onchange()})(document.getElementById('n-r'))"), ["seek:3000"])
        want("subtitles go to the remote", lambda: pg.locator("#body").get_by_label("Audio and subtitles").tap(), ["key:info"], True)
        until("remote tab", "cur == 'remote' && !SH.mode"); pg.wait_for_timeout(2600); shot("remote")
        fits = pg.evaluate("[document.getElementById('more').getBoundingClientRect().bottom, document.getElementById('dock').getBoundingClientRect().top]"); ok("remote fits above the bar", fits[0] <= fits[1], fits)
        for l, c in [("Up", "up"), ("OK", "ok"), ("Back", "back"), ("TV Home", "menu"), ("Volume up", "volup"), ("Play or pause", "play"), ("Mute", "mute"), ("Guide", "epg"), ("Live TV", "tv"), ("Red button", "red")]:
            want(l, lambda: pg.locator("#t-remote").get_by_role("button", name=l, exact=True).tap(), ["key:" + c])
        def held(): u = pg.locator("#pad .down").bounding_box(); pg.mouse.move(u["x"] + 20, u["y"] + 20); pg.mouse.down(); time.sleep(1); pg.mouse.up()
        got.clear(); held(); time.sleep(.3); out or ok("held arrow repeats, then stops", 3 <= len(got) <= 5 and set(got) == {"key:down"}, got)
    if PART != ["1"]:
        n[0] = 5
        # channels
        c = CH[4]; now(play={"t": f"{c[1]}   {c[2]}", "s": "Evening News", "pic": "", "live": True, "paused": False, "skip": "", "next": False, "ch": c[0]}); tab("live"); until("genres", "document.querySelectorAll('#cl .tile').length > 2"); shot("channels", 900); pg.locator("#cl .tile").first.tap(); until("on now", "document.querySelector('#cl .li.on')"); shot("channel-list", 700)
        pg.evaluate("scrollTo(0,99999)"); until("more channels follow", "document.querySelectorAll('#cl .li').length > 100"); pg.evaluate("scrollTo(0,0)")
        pg.locator("#cq").fill(str(CH[1][2])); until("filter", "document.querySelectorAll('#cl .li').length < 200"); want("a channel", lambda: pg.locator("#cl .li").first.tap(), ["ch:" + next(x[0] for x in CH if CH[1][2].lower() in x[2].lower())]); pg.locator("#cq").fill("")
        want("next channel", lambda: pg.locator("#mini").get_by_label("Next channel").tap(), ["key:up"])
        pg.locator("#mini .o").tap(); shot("channel-playing", 1000); pg.locator("#x").tap(); pg.wait_for_timeout(500)
        want("back to the genres", lambda: pg.go_back(), [], True); until("genres again", "document.querySelector('#cl .tile') && document.getElementById('ti').textContent == 'Channels'")
        # movies and series, while a film plays: nothing but list requests may leave the phone
        film = {"t": first["t"], "s": "", "pic": first["pic"], "live": False, "paused": False, "skip": "", "next": False, "len": 6300, "pos": 1980}; now(play=film); tab("series"); until("series categories", "document.querySelectorAll('#c-series .tile').length > 1"); shot("series", 900)
        tab("movies"); until("movie categories", "document.querySelectorAll('#c-movies .tile').length > 4"); shot("movies", 900); got.clear()
        pg.locator("#c-movies .tile", has_text="Netflix").tap(); until("titles", "document.querySelectorAll('#l-movies .p').length >= 7"); shot("category", 1500); pg.evaluate("scrollTo(0,99999)"); until("all pages", "document.querySelector('#l-movies .foot').textContent == 'That’s all'")
        ok("Netflix under Movies has movies only, page by page", got == ["lib:114:0:1:", "lib:114:0:2:", "lib:114:0:3:"] and pg.evaluate("document.querySelectorAll('#l-movies .p').length") == 21, got)
        pg.evaluate("scrollTo(0,0)"); want("sort", lambda: pg.get_by_role("button", name="A–Z").tap(), ["lib:114:1:1:"], True); until("sorted", "document.querySelectorAll('#l-movies .p').length >= 7")
        want("a title asks before it stops the film", lambda: pg.locator("#l-movies .p").first.tap(), [], True); until("question", "SH.mode == 'ask'"); shot("ask", 900)
        want("keep watching", lambda: pg.get_by_text("Keep watching").tap(), [], True); pg.wait_for_timeout(700); pg.locator("#l-movies .p").first.tap(); pg.wait_for_timeout(700)
        want("open anyway", lambda: pg.get_by_text("Open on the TV", exact=True).last.tap(), ["item:L1-0"], True); S.pop("play"); ok("its page", pg.evaluate(mode) == "dt"); pg.wait_for_timeout(500); pg.locator("#x").tap(); pg.wait_for_timeout(700)
        want("back to the categories", lambda: pg.locator("#bk").tap(), [], True); until("categories again", "document.querySelector('#c-movies .tile')")
        if not out:
            mute = True; pg.locator("#c-movies .tile", has_text="Telugu").first.tap(); pg.evaluate("LS.movies.t = 0; LS.movies.tries = 2"); until("no answer: a way to ask again", "document.querySelector('#l-movies .foot button')"); mute = False; pg.locator("#l-movies .foot button").tap(); until("asked again", "document.querySelectorAll('#l-movies .p').length >= 7"); pg.locator("#bk").tap()
        # search
        now(play=film); tab("find"); pg.wait_for_timeout(300); want("search while typing, the film goes on", lambda: pg.locator("#q").fill("harry"), ["lib:*:0:1:harry"], True); until("results", "document.querySelectorAll('#sl .p').length >= 7")
        want("only series", lambda: pg.locator("#sl").get_by_role("button", name="Series", exact=True).tap(), ["lib:*:0:1:harry"], True); until("series only", "document.querySelectorAll('#sl .p').length >= 7"); pg.locator("#sl").get_by_role("button", name="All", exact=True).tap(); shot("search", 1500)
        ok("titles are text, not HTML", pg.evaluate("document.querySelectorAll('.p b b, .li b, .tile b b').length") == 0)
        # power, numbers, PIN
        now(); tab("home"); pg.locator("#pw").tap(); shot("power", 900); want("sleep timer", lambda: pg.get_by_text("Sleep timer").tap(), ["sleep"]); want("turn off", lambda: pg.get_by_text("Turn off the TV").tap(), ["power"], True); pg.wait_for_timeout(600)
        S["pin"] = True; until("PIN opens the numbers", "SH.mode == 'num'"); shot("pin", 900); want("PIN", lambda: [pg.locator(".nums button").nth(i).tap() for i in (0, 1)], ["key:1", "key:2"]); S["pin"] = False; until("PIN done", "!SH.mode"); pg.wait_for_timeout(700)
        S["standby"] = True; until("asleep", "!document.getElementById('off').hidden"); shot("asleep", 900); want("wake", lambda: pg.get_by_label("Turn on the TV").tap(), ["power"]); S["standby"] = False
        down = True; until("lost", "document.getElementById('st').textContent == 'No connection'"); down = False; until("found again", "!document.getElementById('dock').hidden")
        for w, h in ((375, 667), (320, 568), (440, 956), (402, 874)):
            pg.set_viewport_size({"width": w, "height": h}); tab("remote"); pg.wait_for_timeout(300)
            ok(f"no sideways scroll {w}", pg.evaluate("document.documentElement.scrollWidth <= innerWidth"), pg.evaluate("document.documentElement.scrollWidth"))
            f = pg.evaluate("[document.getElementById('more').getBoundingClientRect().bottom + scrollY, document.documentElement.scrollHeight - 100]"); ok(f"remote reachable {w}x{h}", f[0] <= f[1], f)
    ok("no page errors", not errs, errs); b.close()
print("phone page:", "all checks passed" if not bad else f"{bad} failed"); sys.exit(bool(bad))
