// K TV's screens. app.js decides everything and sends each part as JSON when it changes (see GX in app.js); here it is drawn and moved.
// Every frame is drawn afresh from what app.js said last. Movement: spring() for places, ease() for sizes and fades. Nothing runs while nothing moves.
use crate::{gpu::*, json::J, pics::Pics, text::*};
use std::collections::HashMap;
struct Spring { x: f32, v: f32, seen: u32 }
struct Ease { from: f32, to: f32, t: f32, x: f32, seen: u32 }
#[derive(Clone, Default)] struct Item { pic: String, name: String, pct: f32, tag: String, fresh: bool, q: String, lock: bool }
struct Hero { it: Item, from: [f32; 4], open: bool }
pub struct Scene {
    m: HashMap<String, J>, items: HashMap<String, Vec<Item>>, eps: Vec<(String, String, f32)>, view: String, last: String,
    springs: HashMap<String, Spring>, eases: HashMap<String, Ease>, pub frame: u32, dt: f32, pub now: f64, pub moving: bool,
    bb: J, hero: Option<Hero>, art: (String, String), lens: [f32; 4], pub text: Text, pub pics: Pics, warm: usize, up: bool, wait: bool, // up = a panel over the film was visible in the last picture; wait = the page has to go first
}
const WHITE: C = C(244. / 255., 244. / 255., 245. / 255., 1.); const ON: C = C(1., 1., 1., 1.); const SUB: C = C(0.93, 0.93, 0.96, 1.); // ON, SUB = letters on the focus
fn red() -> C { rgb(0xe50914) } fn out(t: f32) -> f32 { 1. - (1. - t).powi(3) }
fn flow(t: f32) -> f32 { (1. - (1. + 7. * t) * (-7. * t).exp()) / 0.99271 } // a spring without overshoot, as a curve: for the big moves
fn place(v: &str) -> u8 { ["home", "live", "guide", "lib", "search"].iter().position(|x| *x == v).unwrap_or(9) as u8 }
fn edge(y: f32, h: f32, top: f32, bottom: f32) -> f32 { ((y + h - top) / h).min((bottom - y) / h).clamp(0., 1.) } // things fade where a list ends

impl Scene {
    pub fn new(g: &Gpu) -> Scene { Scene { m: HashMap::new(), items: HashMap::new(), eps: vec![], view: String::new(), last: String::new(), springs: HashMap::new(), eases: HashMap::new(), frame: 1, dt: 0., now: 0., moving: false, bb: J::Null, hero: None, art: Default::default(), lens: [0.; 4], text: Text::new(g), pics: Pics::new(), warm: 0, up: false, wait: false } }
    fn page(&self) -> bool { !matches!(&self.view[..], "" | "play") } // "play" = a film is on: only panels are drawn, and no window is open while there are none
    pub fn shown(&self) -> bool { self.page() || !self.last.is_empty() || (self.view == "play" && (self.up || ["osd", "sk", "un", "mg", "tr", "toast", "rem", "num", "pin"].iter().any(|k| self.m.get(*k).map_or(false, |v| v.yes())))) }

    // ---------- what app.js says ----------
    pub fn apply(&mut self, m: J) {
        let J::Obj(m) = m else { return }; let old = |s: &Scene, k: &str| s.m.get(k).map_or(String::new(), |j| j.s("k").to_string());
        for (k, v) in &m { if k == "lib" && v.s("k") != old(self, "lib") { self.items.remove("L"); } if k == "eps" && v.s("k") != old(self, "eps") { self.eps.clear() } }
        let mut to = None;
        for (k, v) in m {
            if let Some((list, at)) = k.split_once(':') { // a part of a list, from entry `at` on; a part shorter than 20 is its end
                let at: usize = at.parse().unwrap_or(0).min(100_000); let n = v.list().len();
                if list == "E" { self.eps.resize(self.eps.len().max(at), Default::default()); if n < 20 { self.eps.truncate(at + n) } for (i, e) in v.list().iter().enumerate() { let e = (e.at(0).str().into(), e.at(1).str().into(), e.at(2).num()); if at + i < self.eps.len() { self.eps[at + i] = e } else { self.eps.push(e) } } continue }
                let l = self.items.entry(list.into()).or_default(); l.resize(l.len().max(at), Item::default()); if n < 20 { l.truncate(at + n) }
                for (i, e) in v.list().iter().enumerate() { let e = Item { pic: e.at(0).str().into(), name: e.at(1).str().into(), pct: e.at(2).num(), tag: e.at(3).str().into(), fresh: e.at(4).yes(), q: e.at(5).str().into(), lock: e.at(6).yes() }; if at + i < l.len() { l[at + i] = e } else { l.push(e) } }
            } else if k == "v" { to = Some(v.str().to_string()) } else { self.m.insert(k, v); }
        }
        let rows: Vec<&str> = self.m.get("rows").map_or(vec![], |r| r.list().iter().map(|r| r.s("k")).collect()); self.items.retain(|k, _| k == "L" || k == "S" || rows.contains(&&k[..])); // rows that are gone
        if let Some(to) = to { self.go(to) }
    }
    fn part(&self, k: &str) -> J { self.m.get(k).cloned().unwrap_or(J::Null) }
    fn go(&mut self, to: String) {
        if to == self.view { return }
        let on = if self.view == "home" { let (f, rows) = (self.part("f"), self.part("rows")); let k = rows.at(f.n("r") as usize).s("k"); self.items.get(k).and_then(|l| l.get(f.get("x").get(k).at(0).num() as usize)).cloned() } else if self.view == "lib" { let l = self.part("lib"); self.items.get("L").and_then(|i| i.get(l.n("fi") as usize)).cloned() } else if self.view == "search" { let d = self.part("sr"); self.items.get("S").and_then(|i| i.get((d.n("foc") - d.get("ch").list().len() as f32).max(0.) as usize)).cloned() } else { None };
        if to == "dt" { self.hero = on.map(|it| Hero { it, from: self.lens, open: true }); self.start("hero", 0., 1.) } else if self.view == "dt" { if to == "play" || to == "ss" { self.hero = None } if let Some(h) = &mut self.hero { h.open = false; self.start("hero", 0., 1.) } }
        if to == "ss" && self.view == "play" { self.art = Default::default() } if !self.view.is_empty() { self.last = self.view.clone() } self.view = to;
    }

    // ---------- movement ----------
    // Follows `to` like a spring that never overshoots; a new target on the way keeps the speed. Not drawn in the last frame = starts at its place.
    fn spring(&mut self, k: &str, to: f32, w: f32) -> f32 {
        let (dt, now) = (self.dt, self.frame); if !self.springs.contains_key(k) { self.springs.insert(k.into(), Spring { x: to, v: 0., seen: now }); } let s = self.springs.get_mut(k).unwrap();
        if now.wrapping_sub(s.seen) > 1 { s.x = to; s.v = 0. } s.seen = now; let d = s.x - to; if d == 0. && s.v == 0. { return to }
        let c = (s.v + w * d) * dt; let e = (-w * dt).exp(); s.v = (s.v - w * c) * e; let d = (d + c) * e;
        if d.abs() < 0.15 && s.v.abs() < 5. { s.x = to; s.v = 0. } else { s.x = to + d; self.moving = true } s.x
    }
    // A spring that swings a little past its place, like jelly: place and speed. z = 1 would not swing.
    fn bounce(&mut self, k: &str, to: f32, w: f32, z: f32) -> (f32, f32) {
        let (dt, now) = (self.dt, self.frame); if !self.springs.contains_key(k) { self.springs.insert(k.into(), Spring { x: to, v: 0., seen: now }); } let s = self.springs.get_mut(k).unwrap();
        if now.wrapping_sub(s.seen) > 1 { s.x = to; s.v = 0. } s.seen = now; let d = s.x - to; if d == 0. && s.v == 0. { return (to, 0.) }
        let wd = w * (1. - z * z).sqrt(); let (e, c, n, q) = ((-z * w * dt).exp(), (wd * dt).cos(), (wd * dt).sin(), (s.v + z * w * d) / wd); let d2 = e * (d * c + q * n); s.v = -z * w * d2 + e * wd * (q * c - d * n);
        let small = if to.abs() <= 1. && d.abs() <= 1.5 { 0.002 } else { 0.15 }; if d2.abs() < small && s.v.abs() < small * 40. { s.x = to; s.v = 0. } else { s.x = to + d2; self.moving = true } (s.x, s.v)
    }
    fn ease(&mut self, k: &str, to: f32, secs: f32) -> f32 {
        let (dt, now) = (self.dt, self.frame); if !self.eases.contains_key(k) { self.eases.insert(k.into(), Ease { from: to, to, t: 1., x: to, seen: now }); } let s = self.eases.get_mut(k).unwrap();
        if now.wrapping_sub(s.seen) > 1 { s.x = to; s.to = to; s.t = 1. } s.seen = now; if s.to != to { s.from = s.x; s.to = to; s.t = 0. }
        if s.t < 1. { s.t = (s.t + dt / secs).min(1.); s.x = s.from + (s.to - s.from) * if secs < 0.3 { out(s.t) } else { flow(s.t) }; if s.t < 1. { self.moving = true } else { s.x = to } } s.x
    }
    fn start(&mut self, k: &str, from: f32, to: f32) { let seen = self.frame; self.eases.insert(k.into(), Ease { from, to, t: 0., x: from, seen }); self.moving = true }

    // ---------- pieces ----------
    fn meta(&mut self, g: &mut Gpu, x: f32, y: f32, max: f32, m: &J) { // "CAM  IMDb 7.4 · 2026 · 2h 10m · Drama"
        let (mut p, q, i) = (x, m.s("q"), m.s("i"));
        if !q.is_empty() { let cam = q == "CAM"; let w = self.text.width(g, f(BOLD, 19), q) + 20.; if cam { g.rect(p, y + 2., w, 30., 6., rgb(0xf5c518)) } else { g.line(p, y + 2., w, 30., 6., 2., rgb(0xc2c2cb)) } self.text.line(g, p + 10., y + 2., 30., f(BOLD, 19), if cam { INK } else { rgb(0xd4d4da) }, 200., q); p += w + 16. }
        if !i.is_empty() { let w = self.text.width(g, f(BOLD, 20), "IMDb") + 16.; g.rect(p, y + 3., w, 28., 6., rgb(0xf5c518)); self.text.line(g, p + 8., y + 3., 28., f(BOLD, 20), INK, 200., "IMDb"); p += w + 8. }
        let s = format!("{}{}{}", i, if !i.is_empty() && !m.s("x").is_empty() { "  ·  " } else { "" }, m.s("x")); self.text.line(g, p, y, 34., f(MEDIUM, 26), rgb(0xd4d4da), max - (p - x), &s);
    }
    fn card(&mut self, g: &mut Gpu, it: &Item, x: f32, y: f32, w: f32, h: f32, lift: f32, a: f32) {
        let s = 1. + 0.08 * lift; g.push(x + w / 2. - 105. * s * w / 210., y + h / 2. - 157.5 * s * w / 210., s * w / 210., a); // from here on 210 x 315
        let key = format!("p/{}", it.pic); let p = self.pics.get(&key, self.frame); let t = p.map_or(0., |p| (((self.now - p.1) / 0.22) as f32).clamp(0., 1.)); if p.is_some() && t < 1. { self.moving = true }
        if t < 1. { g.rect(0., 0., 210., 315., 14., rgb(0x18181d)); if it.pic.is_empty() || self.pics.bad(&key) { self.text.para(g, 18., if it.q.is_empty() && it.tag.is_empty() && !it.lock { 22. } else { 54. }, 34., f(SEMI, 26), rgb(0xdcdce2), 174., 7, &it.name); } }
        if let Some((id, _)) = p { g.quad(K::Pic, id, [0., 0., 210., 315.], [0., 0., 1., 1.], [white(out(t)); 4], 14., 0.) }
        if it.pct > 0. { g.rect(16., 282., 178., 6., 3., white(0.3)); g.rect(16., 282., 1.78 * it.pct.min(100.), 6., 3., red()) }
        let mut badge = |me: &mut Scene, s: &str, right: bool, fill: C, edge: C, c: C| { let w = me.text.width(g, f(BOLD, 19), s) + 22.; let x = if right { 200. - w } else { 10. }; g.rect(x, 10., w, 31., 8., fill); g.line(x, 10., w, 31., 8., 1., edge); me.text.line(g, x + 11., 10., 31., f(BOLD, 19), c, 200., s); };
        let dark = C(16. / 255., 16. / 255., 20. / 255., 0.62);
        if !it.tag.is_empty() { if it.fresh { badge(self, &it.tag, false, red(), rgb(0xff4a52), WHITE) } else { badge(self, &it.tag, false, dark, white(0.22), WHITE) } }
        if it.lock { badge(self, "PIN", true, rgb(0x7a1420), red(), white(1.)) } else if it.q == "CAM" { badge(self, "CAM", true, rgb(0xf5c518), rgb(0xf5c518), INK) } else if !it.q.is_empty() { badge(self, &it.q, true, dark, white(0.22), rgb(0xe4e4ea)) }
        g.pop();
    }
    fn lens(&mut self, g: &mut Gpu, x: f32, y: f32, w: f32, a: f32, near: f32, v: (f32, f32)) { // a frame of clear glass around the focused poster; it bends the poster's edges
        let s = 1.08 * w / 210.; let (w2, h2) = (210. * s, 315. * s); let (x, y) = (x + w / 2. - w2 / 2., y + w * 0.75 - h2 / 2.); self.lens = [x, y, w2, h2]; let (sx, sy) = ((v.0.abs() * 0.006).min(16.), (v.1.abs() * 0.006).min(16.));
        g.push(0., 0., 1., a); g.quad(K::Shape, 0, [x, y, w2, h2], [0.; 4], [white(0.24 * near), white(0.), white(0.), white(0.)], 15., 0.); g.pop();
        g.layer = 2; g.lens(Glass { rim: 24., bend: 22. + 24. * (1. - near), ring: 0.7, hollow: true, light: ((x + w2 / 2.) / 960. - 1.) * 0.75, ..Glass::drop(a) }.add(x - 5. - sx / 2., y - 5. - sy / 2., w2 + 10. + sx, h2 + 10. + sy, 20.)); g.layer = 0;
    }
    fn shade(g: &mut Gpu, x: f32, y: f32, w: f32, a: f32) { let (cx, cy) = (x + w / 2., y + w * 0.75); g.shadow(cx - w / 2. + 6., cy - w * 0.75 + 22., w - 12., w * 1.5 - 12., 30., 46., C(0., 0., 0., 0.62 * a)) }
    // How much is left of the letters under the focus: where it stops they give way to the ones on it, so none are seen double through the glass.
    fn below(&self, k: &str) -> f32 { let x = |s: &str| self.eases.get(&format!("{k}{s}")).map_or(0., |e| e.x); 1. - x("a") * (1. - 3. * x("m")).max(0.) }
    // The focus: a drop of clear glass. On its way it stretches, magnifies and bends what is under it; where it stops it brightens. Returns how solid the letters on it are.
    // It appears in place, without gliding, when the focus comes here. Whoever draws on it sets the layer back to 0.
    fn pill(&mut self, g: &mut Gpu, k: &str, on: bool, b: [f32; 4], r: f32) -> f32 {
        let a = self.ease(&format!("{k}a"), on as u8 as f32, 0.16); g.layer = 2; if a <= 0. { return 0. }
        let (x, vx) = self.bounce(&format!("{k}x"), b[0], 23., 0.8); let (y, vy) = self.bounce(&format!("{k}y"), b[1], 23., 0.8); let (w, _) = self.bounce(&format!("{k}w"), b[2], 23., 0.8);
        let go = (x - b[0]).abs() + (y - b[1]).abs() > 5.; let go = self.ease(&format!("{k}m"), go as u8 as f32, if go { 0.08 } else { 0.26 }); let (sx, sy) = ((vx.abs() * 0.011).min(w * 0.3), (vy.abs() * 0.011).min(b[3] * 0.4));
        let (w2, h2) = ((w + sx - sy * 0.3 + go * 4.).max(20.), (b[3] + sy - sx * 0.16 + go * 6.).max(20.)); let (x, y) = (x + (w - w2) / 2., y + (b[3] - h2) / 2.);
        g.shadow(x + 5., y + 9., w2 - 10., h2 - 10., r, 26., C(0., 0., 0., 0.42 * a)); g.lens(Glass { tint: white(0.36 - 0.22 * go), zoom: 1. + (16. / w2).min(0.07) * go, bend: 33. + 9. * go, light: ((x + w2 / 2.) / 960. - 1.) * 0.75, ..Glass::drop(a) }.add(x, y, w2, h2, r + (h2 - b[3]).max(0.) / 2.)); a * (1. - 3. * go).max(0.)
    }
    fn icon(g: &mut Gpu, n: &str, x: f32, y: f32, s: f32, c: C) { // in a square of side s, from shapes
        g.push(x, y, s / 24., 1.); let bar = |g: &mut Gpu, x: f32, y: f32, w: f32, h: f32| g.rect(x, y, w, h, 1.4, c);
        match n {
            "plus" => { bar(g, 3.6, 10.6, 16.8, 2.8); bar(g, 10.6, 3.6, 2.8, 16.8) }
            "check" => for i in 0..22 { let t = i as f32; let (x, y) = if t < 7. { (4.5 + t * 5. / 7., 12.5 + t * 5. / 7.) } else { (9.5 + (t - 7.) * 10. / 14., 17.5 - (t - 7.) * 11. / 14.) }; g.rect(x - 1.4, y - 1.4, 2.8, 2.8, 1.4, c) },
            "play" => for i in 0..32 { let t = i as f32 / 32.; let h = 16.8 * (1. - t) + 0.8; g.rect(7. + t * 13.6, 12. - h / 2., 0.6, h, 0.25, c) },
            "search" => { g.line(3.2, 3.2, 15.6, 15.6, 7.8, 2.6, c); for i in 0..9 { let t = i as f32 * 0.56; g.rect(15.2 + t, 15.2 + t, 2.6, 2.6, 1.3, c) } }
            "moon" => for i in 0..34 { let y = 3.6 + i as f32 * 0.5; let a = (72.2 - (y - 12.2f32).powi(2)).max(0.).sqrt(); let (l, mut r) = (12. - a, 12. + a); let b = 56.2 - (y - 8.4f32).powi(2); if b > 0. { r = r.min(16.6 - b.sqrt()) } if r > l { g.rect(l, y, r - l, 0.6, 0.25, c) } },
            _ => {}
        }
        g.pop();
    }

    // ---------- a frame ----------
    pub fn draw(&mut self, g: &mut Gpu, dt: f32) {
        self.dt = dt; self.now += dt as f64; self.moving = false; self.text.tidy();
        if self.warm < 21 { // the letters most screens use, a few per frame right after the start, so none is made in the middle of an animation
            const L: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,:'-·&()…"; let s = [f(BOLD, 72), f(MEDIUM, 26), f(NORMAL, 26), f(SEMI, 31), f(SEMI, 28), f(SEMI, 24), f(BOLD, 19), f(BOLD, 46), f(MEDIUM, 25), f(BOLD, 80), f(NORMAL, 27), f(SEMI, 29), fg(BOLD, 42, -0.5), f(NORMAL, 21), f(SEMI, 27), f(BOLD, 32), f(NORMAL, 23), f(SEMI, 26), f(BOLD, 28), f(BOLD, 34), f(NORMAL, 24)][self.warm]; self.text.warm(g, s, L); self.warm += 1; self.moving = true;
        }
        let (page, over) = (self.page(), self.view == "play"); let v = if page { self.view.clone() } else { self.last.clone() }; let ui = self.ease("ui", page as u8 as f32, if page { 0.24 } else { 0.18 });
        g.film = false; g.fade = ui; self.up = false; self.wait = !page && ui > 0.; // first the page leaves, then a film's panels come: both at once are too much for one picture
        if ui > 0. { self.screens(g, v) } else { self.last.clear(); if over { g.film = true; self.play(g); self.nav(g, 0.); self.top(g) } } self.finish();
    }
    fn screens(&mut self, g: &mut Gpu, v: String) {
        self.backdrop(g);
        let deep = self.ease("deep", (v == "dt") as u8 as f32, 0.4);
        for s in ["home", "live", "guide", "lib", "search"] { // screens slide in from the side their tab is on
            let a = self.ease(s, (v == s) as u8 as f32, match &v[..] { "dt" => 0.18, "ss" => 0.5, _ => 0.26 }); if a == 0. { continue }
            let from = if place(s) < place(if v == s { &self.last } else { &v }) { -90. } else { 90. }; let side = if ["dt", "ss"].iter().any(|s| v == *s || self.last == *s) { 0. } else { from * (1. - a) }; g.push(side, 0., 1., 1.); g.zoom(960., 540., 1. + 0.07 * deep, a);
            let on = v == s; match s { "home" => self.home(g, on), "lib" => self.library(g, on), "live" => self.live(g, on), "guide" => self.guide(g, on), _ => self.search(g, on) } g.pop(); g.pop();
        }
        let a = self.ease("hole", (v == "live") as u8 as f32, 0.2); if v == "live" && !self.moving_in(&v) && a > 0. { g.hole(1224., 160., 600., 338., 20.); self.hole_edge(g) }
        self.hero(g); let a = self.ease("film", (v == "dt") as u8 as f32, if v == "dt" { 0.48 } else { 0.18 }); if a > 0. { self.film(g, a) }
        let a = self.ease("ss", (v == "ss") as u8 as f32, if v == "ss" { 0.9 } else { 0.2 }); if a > 0. { // the screensaver: the screen melts away, its background turns into a photo (see backdrop), and the clock comes
            let (s, c) = (self.part("ss"), self.part("clk")); g.fade(0., 760., W, 320., 0., C(0., 0., 0., 0.), C(0., 0., 0., 0.5 * a)); let w = self.text.width(g, f(SEMI, 96), c.str());
            for (d, k) in [(2., C(0., 0., 0., 0.4 * a)), (0., WHITE.a(a))] { self.text.line(g, 96. + d / 2., 961. + d, 29., f(MEDIUM, 24), k, 1200., s.s("c")); self.text.line(g, 1824. - w + d / 2., 884. + d, 116., f(SEMI, 96), k, 900., c.str()); } // readable on a bright photo too
        }
        self.nav(g, (1. - deep).min(1. - a)); self.top(g)
    }
    fn finish(&mut self) { self.pics.ask(); let f = self.frame; if f % 600 == 0 { self.springs.retain(|_, s| f.wrapping_sub(s.seen) < 600); self.eases.retain(|_, s| f.wrapping_sub(s.seen) < 600) } self.frame = f.wrapping_add(1) }

    fn backdrop(&mut self, g: &mut Gpu) {
        let saver = self.view == "ss"; let bg = self.part(if saver { "ss" } else { "bg" }); let want = if bg.s("u").is_empty() { "d//mnt/Userfs/home/wallpapers/nature-01.jpg".into() } else { format!("{}/{}", if self.view == "live" { "d" } else { bg.s("m") }, bg.s("u")) }; // Live TV: only its colours, blurred; without any art those of a photo, so the glass has something to bend
        let t = self.ease("art", 1., if saver { 2. } else { 0.4 }); let ready = want.is_empty() || self.pics.get(&want, self.frame).is_some();
        if t >= 1. && want != self.art.1 && ready { self.art = (std::mem::take(&mut self.art.1), want); self.start("art", 0., 1.); }
        let t = self.eases.get("art").map_or(1., |e| e.x); let (old, new) = self.art.clone();
        for (k, a) in [(old, if t < 1. { 1. } else { 0. }), (new, t)] { if a > 0. { if let Some((id, _)) = self.pics.get(&k, self.frame) { g.quad(K::Full, id, [0., 0., W, H], [0., 0., 1., 1.], [white(a); 4], 0., 0.) } } }
        if self.art.1.is_empty() && t < 1. { g.rect(0., 0., W, H, 0., INK.a(t)) } // the art goes away
    }

    fn home(&mut self, g: &mut Gpu, on: bool) {
        let bb = self.part("bb"); let same = bb.s("t") == self.bb.s("t"); // another title: the old text leaves quickly, the new one rises in
        if same { self.bb = bb.clone() } let a = self.ease("bb", same as u8 as f32, if same { 0.28 } else { 0.09 }); if !same && a == 0. { self.bb = bb } if !same { self.moving = true }
        let b = self.bb.clone(); g.push(96., 168. + (1. - a) * 16., 1., a); let mut y = self.text.para(g, 0., 0., 78., fg(BOLD, 72, -1.5), WHITE, 900., 2, b.s("t")) + 20.;
        if b.get("m").yes() { self.meta(g, 0., y, 900., b.get("m")); y += 34. + 18. }
        if b.n("p") > 0. { g.rect(0., y, 420., 6., 3., white(0.24)); g.rect(0., y, 4.2 * b.n("p").min(100.), 6., 3., red()); y += 16. } if !b.s("s").is_empty() { self.text.line(g, 0., y, 30., f(SEMI, 24), rgb(0xd4d4da), 900., b.s("s")); y += 30. } if b.n("p") > 0. || !b.s("s").is_empty() { y += 18. }
        self.text.para(g, 0., y, 38., f(NORMAL, 26), rgb(0xdcdce2), 900., 2, b.s("d")); g.pop();

        let (rows, fo) = (self.part("rows"), self.part("f")); let r = fo.n("r"); let down = self.spring("down", r * 392., 20.); let hot = on && fo.get("on").yes(); let mut late = None;
        for (i, row) in rows.list().iter().enumerate() {
            let y = 596. + i as f32 * 392. - down; let a = 1. + (y - 596.) / 200.; if a <= 0. || y > H + 392. { continue }
            let k = row.s("k"); let p = fo.get("x").get(k); let (idx, off) = (p.at(0).num(), p.at(1).num()); let along = self.spring(&format!("r{k}"), off * 234., 22.); g.push(0., y, 1., a.min(1.));
            let w = self.text.line(g, 96., 0., 44., f(SEMI, 31), WHITE, 1400., row.s("t")); let h = row.s("h"); if !h.is_empty() { let mut x = 96. + w + 18.; if h == "Remove" { g.rect(x, 17., 14., 14., 7., red()); x += 22. } self.text.line(g, x, 2., 44., f(MEDIUM, 22), rgb(0xb2b2bd), W - 96. - x, h); }
            let list = self.items.remove(k).unwrap_or_default(); let (lo, hi) = (((along / 234.) as usize).saturating_sub(1), (along / 234.) as usize + 9);
            for (n, it) in list.iter().enumerate().take(hi + 3).skip(lo) {
                if n >= hi || y > H { let key = format!("p/{}", it.pic); self.pics.get(&key, self.frame); continue } // not on screen yet: only fetch the poster
                let foc = hot && i as f32 == r && n as f32 == idx; let lk = format!("c{k}:{n}"); let lift = if foc || self.eases.contains_key(&lk) { self.ease(&lk, foc as u8 as f32, 0.2) } else { 0. }; if lift == 0. && !foc { self.eases.remove(&lk); }
                let x = 96. + n as f32 * 234. - along; if foc { late = Some((it.clone(), x, y + 62., lift)) } else { self.card(g, it, x, 62., 210., 315., lift, 1.) }
            }
            self.items.insert(k.into(), list); g.pop();
        }
        let a = self.ease("lens", (hot && !rows.list().is_empty()) as u8 as f32, 0.16); if a > 0. { // the light around the focused poster stays put while the posters glide under it
            let p = fo.get("x").get(rows.at(r as usize).s("k")); let (x, v) = self.bounce("lx", 96. + (p.at(0).num() - p.at(1).num()) * 234., 22., 0.82);
            let near = late.as_ref().map_or(0., |c| (1. - ((c.1 - x).abs() + (c.2 - 658.).abs()) / 90.).max(0.)); Self::shade(g, x, 658., 210., a * near); // while it is on its way: only the ring
            if let Some((it, x, y, l)) = &late { self.card(g, it, *x, *y, 210., 315., *l, 1.) } self.lens(g, x, 658., 210., a, near, (v, 0.));
        }
        g.fade(0., 990., W, 90., 0., INK.a(0.), INK.a(0.45));
    }

    fn library(&mut self, g: &mut Gpu, on: bool) {
        let l = self.part("lib"); let (cs, li, cat, area, k) = (l.n("cs") as i32, l.n("li") as i32, l.n("cat") as i32 + 1, l.s("area"), l.s("k")); let cy = |i: i32| if i <= 0 { 0. } else { 82. + (i - 1) as f32 * 70. };
        let sc = self.spring("cats", cy(cs), 22.); let y0 = 160. - sc; if cat >= cs && cat < cs + 12 { g.layer = 1; g.tile(96., y0 + cy(cat), 340., 64., 32., 0.08, 1.); g.layer = 0 } let sa = self.ease("sort", (cs == 0) as u8 as f32, 0.2); g.layer = 1; g.lens(Glass::panel(sa).add(96., y0, 340., 64., 32.)); g.layer = 0;
        for top in [false, true] { let ink = if top { self.pill(g, "cp", on && area == "cats", [96., 160. + cy(li) - cy(cs), 340., 64.], 32.) } else { 0. }; for (i, c) in l.get("cats").list().iter().enumerate() {
            let i = i as i32; if i < cs - 2 || i > cs + 13 || (top && i != li) { continue } let col = if top { ON.a(ink) } else { let a = self.ease(&format!("ct{i}"), (i >= cs && i < cs + 12) as u8 as f32, 0.14); g.layer = 1; if i == cat { WHITE } else { rgb(0xdcdce2) }.a(if i == li { a * self.below("cp") } else { a }) };
            self.text.line(g, 118., if top { 160. + cy(li) - cy(cs) } else { y0 + cy(i) }, 64., f(if i == cat { SEMI } else { MEDIUM }, 25), col, 296., c.str()); if !top { g.layer = 0 }
        } } g.layer = 0;
        self.text.line(g, 476., 160., 28., fg(BOLD, 22, 2.), rgb(0xb2b2bd), 1348., l.s("lbl")); self.text.line(g, 476., 193., 55., fg(BOLD, 46, -0.5), WHITE, 1348., l.s("t")); if l.get("m").yes() { self.meta(g, 476., 252., 1348., l.get("m")) }
        let fresh = format!("in{k}"); if !self.eases.contains_key(&fresh) { self.eases.retain(|k, _| !k.starts_with("in")); self.start(&fresh, 0., 1.) } let a = self.ease(&fresh, 1., 0.34);
        let (top, fi, hot) = (l.n("top"), l.n("fi") as usize, on && area == "grid" && l.n("n") > 0.); let sc = self.spring(&format!("g{k}"), top * 328., 20.); g.push(0., 316. + (1. - a) * 40., 1., a);
        let list = self.items.remove("L").unwrap_or_default(); let first = ((sc / 328.) as usize).saturating_sub(1) * 6; let mut late = None;
        for (n, it) in list.iter().enumerate().skip(first).take(36) {
            let (x, y) = (476. + (n % 6) as f32 * 230., (n / 6) as f32 * 328. - sc); let fade = 1. + y / 180.; if y > 764. || fade <= 0. { let key = format!("p/{}", it.pic); if y > 0. { self.pics.get(&key, self.frame); } continue }
            let foc = hot && n == fi; let lk = format!("cL{k}:{n}"); let lift = if foc || self.eases.contains_key(&lk) { self.ease(&lk, foc as u8 as f32, 0.2) } else { 0. }; if lift == 0. && !foc { self.eases.remove(&lk); }
            if foc { late = Some((it.clone(), x, y, lift)) } else { self.card(g, it, x, y, 196., 294., lift, fade.min(1.)) }
        }
        self.items.insert("L".into(), list); let a = self.ease("llens", hot as u8 as f32, 0.16);
        if a > 0. { let (x, vx) = self.bounce(&format!("gx{k}"), 476. + (fi % 6) as f32 * 230., 22., 0.82); let (y, vy) = self.bounce(&format!("gy{k}"), ((fi / 6) as f32 - top) * 328., 22., 0.82); let near = late.as_ref().map_or(0., |c| (1. - ((c.1 - x).abs() + (c.2 - y).abs()) / 90.).max(0.)); Self::shade(g, x, y, 196., a * near); if let Some((it, x, y, l)) = &late { self.card(g, it, *x, *y, 196., 294., *l, 1.) } self.lens(g, x, y, 196., a, near, (vx, vy)); self.lens[1] += 316. }
        g.pop(); g.fade(456., 990., 1464., 90., 0., INK.a(0.), INK.a(0.45));
    }

    fn moving_in(&self, v: &str) -> bool { self.eases.get(v).map_or(false, |e| e.t < 1.) }
    fn hole_edge(&mut self, g: &mut Gpu) { // the live picture shows through here; the video itself is on the layer below
        g.line(1222., 158., 604., 342., 22., 2., white(0.22)); let l = self.part("lvm"); let m = l.str(); if !m.is_empty() { self.text.mid(g, 1524., 310., 38., f(SEMI, 24), rgb(0xdcdce2), 560., m) }
    }
    fn live(&mut self, g: &mut Gpu, on: bool) {
        let l = self.part("lv"); let (gi, gs, cs, area) = (l.n("gi"), l.n("gs"), l.n("cs"), l.s("area")); if !on { g.line(1222., 158., 604., 342., 22., 2., white(0.22)) }
        let sc = self.spring("lg", gs * 70., 22.); g.layer = 1; g.tile(96., 160. + gi * 70. - sc, 424., 64., 32., 0.08, edge(gi * 70. - sc, 64., 0., 880.)); g.layer = 0;
        if l.get("g").list().is_empty() { self.text.line(g, 120., 184., 42., f(NORMAL, 28), rgb(0xc2c2cb), 380., "Loading…"); }
        for top in [false, true] { let ink = if top { self.pill(g, "lgp", on && area == "genres", [96., 160. + (gi - gs) * 70., 424., 64.], 32.) } else { 0. }; for (i, t) in l.get("g").list().iter().enumerate() {
            let me = i as f32 == gi; let y = if top { (gi - gs) * 70. } else { i as f32 * 70. - sc }; if !(-70. ..900.).contains(&y) || (top && !me) { continue } let a = edge(y, 64., -20., 850.) * if me && !top { self.below("lgp") } else { 1. }; if !top { g.layer = 1 } self.text.line(g, 118., 160. + y, 64., f(if me { SEMI } else { MEDIUM }, 25), if top { ON.a(ink) } else if me { WHITE.a(a) } else { rgb(0xdcdce2).a(a) }, 380., t.str());
        } } g.layer = 0;
        let k = l.s("k"); let sc = self.spring(&format!("lc{k}"), cs * 108., 22.); let from = l.n("from"); let empty = l.s("empty"); if !empty.is_empty() { self.text.para(g, 568., 185., 42., f(NORMAL, 28), rgb(0xc2c2cb), 600., 4, empty); }
        g.layer = 1; let cells: Vec<_> = (0..l.get("r").list().len()).map(|i| (from + i as f32) * 108. - sc).filter(|y| (-108. ..900.).contains(y)).map(|y| ([544., 161. + y, 648., 98.], 18., 0.05, edge(y, 98., -20., 880.))).collect(); g.tiles(&cells);
        self.channels(g, &l, "lcp", sc, on && area == "list", [544., 161., 648.], (-20., 880.)); g.layer = 0;
        let i = l.get("i"); if !i.yes() { return } let a = self.swap(g, "li", i.s("t")); let mut y = 528.; g.push(0., (1. - a) * 14., 1., a); // now and next
        self.text.line(g, 1224., y, 28., fg(BOLD, 22, 2.), if i.yes() && !i.get("none").yes() { red() } else { rgb(0xb2b2bd) }, 600., "NOW"); y += 38.; y += self.text.para(g, 1224., y, 40., f(SEMI, 33), WHITE, 600., 2, i.s("t")) + 8.; self.text.line(g, 1224., y, 30., f(NORMAL, 24), rgb(0xc2c2cb), 600., i.s("tm")); y += 46.;
        if i.n("p") > 0. { g.rect(1224., y, 600., 6., 3., white(0.24)); g.rect(1224., y, 6. * i.n("p").min(100.), 6., 3., red()); y += 20. } if !i.s("d").is_empty() { y += self.text.para(g, 1224., y, 35., f(NORMAL, 24), rgb(0xdcdce2), 600., 3, i.s("d")) }
        if !i.s("nt").is_empty() { y += 36.; self.text.line(g, 1224., y, 28., fg(BOLD, 22, 2.), rgb(0xb2b2bd), 600., "NEXT"); y += 38.; y += self.text.para(g, 1224., y, 40., f(SEMI, 33), WHITE, 600., 2, i.s("nt")) + 8.; self.text.line(g, 1224., y, 30., f(NORMAL, 24), rgb(0xc2c2cb), 600., i.s("ntm")); y += 32. }
        y += 14.; g.rect(1224., y + 6., 16., 16., 8., red()); self.text.line(g, 1250., y, 28., f(MEDIUM, 21), rgb(0xb2b2bd), 570., i.s("fav")); g.pop();
    }
    // Channels one below the other: number, name, favourite, what is on, how far, playing now. `at` = left, top, width; they fade out where `ends` says.
    fn channels(&mut self, g: &mut Gpu, l: &J, k: &str, sc: f32, on: bool, at: [f32; 3], ends: (f32, f32)) {
        let (rows, from, ci, cs, x0, w) = (l.get("r").list(), l.n("from"), l.n("ci"), l.n("cs"), at[0], at[2]); let under = g.layer;
        for top in [false, true] { let ink = if top { self.pill(g, k, on && !rows.is_empty(), [x0, at[1] + (ci - cs) * 108., w, 98.], 18.) } else { 0. }; for (i, r) in rows.iter().enumerate() {
            let n = from + i as f32; let y = if top { (ci - cs) * 108. } else { n * 108. - sc }; if top && n != ci { continue } let (foc, a) = if top { (1., ink) } else { (0., edge(y, 98., ends.0, ends.1) * if n == ci { self.below(k) } else { 1. }) }; if a <= 0. { continue } let y = at[1] + y;
            self.text.line(g, x0 + 24., y, 98., f(SEMI, 26), if r.at(5).yes() { red() } else { rgb(0xc2c2cb).to(SUB, foc) }.a(a), 90., r.at(0).str()); let mut x = x0 + 116.; if r.at(2).yes() { x += self.text.line(g, x, y + 16., 36., f(SEMI, 29), rgb(0xf5c518).a(a), 60., "★") + 10. }
            self.text.line(g, x, y + 16., 36., f(SEMI, 29), WHITE.to(ON, foc).a(a), x0 + w - 24. - x, r.at(1).str()); self.text.line(g, x0 + 116., y + 52., 30., f(NORMAL, 23), rgb(0xdcdce2).to(SUB, foc).a(a), w - 140., r.at(3).str());
            if r.at(4).num() > 0. { g.rect(x0 + 116., y + 86., w - 140., 3., 1.5, white(0.16).to(white(0.3), foc).a(a)); g.rect(x0 + 116., y + 86., (w - 140.) / 100. * r.at(4).num().min(100.), 3., 1.5, red().a(a)) }
        } } g.layer = under;
    }
    // 1 while `what` stays the same; when it changes it starts again from 0, so new text rises in.
    fn swap(&mut self, _: &Gpu, k: &str, what: &str) -> f32 { let same = self.m.get(k).map_or(false, |v| v.str() == what); if !same { self.m.insert(k.into(), J::Str(what.into())); self.start(k, 0.25, 1.) } self.ease(k, 1., 0.24) }

    fn guide(&mut self, g: &mut Gpu, on: bool) { // two hours across, eight channels down; times come in seconds from midnight UTC
        let d = self.part("gd"); let pps = 1368. / 7200.; let start = self.spring("gst", d.n("start") * pps, 20.); let (rs, ri, from) = (d.n("rs"), d.n("ri"), d.n("from")); let sc = self.spring("grs", rs * 104., 22.);
        let w = self.text.line(g, 96., 168., 40., f(SEMI, 28), WHITE, 340., d.s("day")); let ask = d.s("ask"); if !ask.is_empty() { let x = 96. + w + 18.; g.rect(x, 181., 16., 16., 8., red()); self.text.line(g, x + 26., 168., 42., f(MEDIUM, 21), rgb(0xb2b2bd), 448. - x - 26., ask); }
        for t in d.get("ruler").list() { let x = 456. + t.at(0).num() * pps - start; let a = edge(x, 90., 440., 1880.); if a > 0. { self.text.line(g, x, 168., 40., f(NORMAL, 24), rgb(0xc2c2cb).a(a), 200., t.at(1).str()); } }
        let rows = d.get("r").list(); if rows.is_empty() { self.text.line(g, 120., 246., 42., f(NORMAL, 28), rgb(0xc2c2cb), 900., "Loading channels…"); return }
        g.layer = 1; let fo = d.n("fi"); let mut pill = None; let mut cells = vec![];
        for (i, r) in rows.iter().enumerate() {
            let n = from + i as f32; let y = 222. + n * 104. - sc; let a = edge(y, 94., 214., 1080.); if a <= 0. { continue } cells.push(([96., y, 340., 94.], 16., 0.05, a));
            for (j, p) in r.get("p").list().iter().enumerate() { // start, end, title, times, on now, reminder
                let (l, e) = ((456. + p.at(0).num() * pps - start).max(456.), (456. + p.at(1).num() * pps - start).min(1824.) - 6.); if e - l < 8. { continue } let foc = on && n == ri && j as f32 == fo;
                if foc { pill = Some([l, 222. + (ri - rs) * 104., e - l, 94.]) } cells.push(([l, y, e - l, 94.], 14., if p.at(4).yes() { 0.12 } else { 0.02 }, a))
            }
        }
        g.tiles(&cells); for (i, r) in rows.iter().enumerate() { let y = 222. + (from + i as f32) * 104. - sc; let a = edge(y, 94., 214., 1080.); if a > 0. { self.text.line(g, 116., y, 94., f(SEMI, 24), rgb(0xc2c2cb).a(a), 76., r.s("n")); self.text.line(g, 196., y, 94., f(SEMI, 27), WHITE.a(a), 222., r.s("t")); } }
        let b = pill.unwrap_or([456., 222. + (ri - rs) * 104., 100., 94.]);
        for top in [false, true] { let ink = if top { self.pill(g, "gp", pill.is_some(), b, 14.) } else { 0. }; for (i, r) in rows.iter().enumerate() {
            let n = from + i as f32; if top && n != ri { continue } let y = if top { b[1] } else { 222. + n * 104. - sc }; let (t, a) = if top { (1., ink) } else { (0., edge(y, 94., 214., 1080.)) }; if a <= 0. { continue }
            for (j, p) in r.get("p").list().iter().enumerate() {
                let (l, e) = ((456. + p.at(0).num() * pps - start).max(456.), (456. + p.at(1).num() * pps - start).min(1824.) - 6.); if e - l < 60. || (top && j as f32 != fo) { continue } let a = if !top && n == ri && j as f32 == fo { a * self.below("gp") } else { a };
                let mut x = l + 18.; if p.at(5).yes() { g.rect(x, y + 24., 16., 16., 8., red().a(a)); x += 26. } self.text.line(g, x, y + 14., 36., f(SEMI, 26), WHITE.to(ON, t).a(a), e - x - 14., p.at(2).str()); self.text.line(g, l + 18., y + 52., 28., f(NORMAL, 21), rgb(0xc2c2cb).to(SUB, t).a(a), e - l - 32., p.at(3).str());
            }
        } } g.layer = 0;
        let x = 456. + d.n("now") * pps - start; let a = edge(x, 20., 440., 1840.); if d.n("now") > 0. && a > 0. { g.layer = 1; g.rect(x, 210., 3., 850., 1.5, red().a(a)); g.layer = 0 }
    }

    fn search(&mut self, g: &mut Gpu, on: bool) {
        let d = self.part("sr"); let (q, kb) = (d.s("q"), on && d.s("area") == "kb"); g.layer = 1; g.lens(Glass::panel(1.).add(96., 168., 640., 84., 42.));
        let x = 124. + if q.is_empty() { self.text.line(g, 128., 168., 84., f(MEDIUM, 36), rgb(0xb2b2bd), 590., "Channels, movies, shows"); 0. } else { self.text.line(g, 124., 168., 84., f(SEMI, 36), WHITE, 580., q) + 3. }; let x = self.spring("sx", x, 30.); g.rect(x, 189., 3., 42., 1.5, red()); g.layer = 0;
        const KEYS: &str = "abcdefghijklmnopqrstuvwxyz1234567890"; let ki = d.n("ki") as usize; let key = |i: usize| if i < 36 { [96. + (i % 6) as f32 * 112., 278. + (i / 6) as f32 * 96., 100., 84.] } else { let (c, s) = [(0., 3.), (3., 2.), (5., 1.)][(i - 36).min(2)]; [96. + c * 112., 854., s * 112. - 12., 84.] };
        g.layer = 1; let cells: Vec<_> = (0..39).map(|i| (key(i), 20., 0.05, 1.)).collect(); g.tiles(&cells); let kb4 = key(ki);
        for top in [false, true] { let ink = if top { self.pill(g, "kp", kb, [kb4[0] - 3., kb4[1] - 3., kb4[2] + 6., 90.], 22.) } else { 0. }; for i in 0..39 { let b = key(i); if top && i != ki { continue } let c = if top { ON.a(ink) } else if i == ki { WHITE.a(self.below("kp")) } else { WHITE }; if i < 36 { self.text.mid(g, b[0] + 50., b[1], 84., f(SEMI, 32), c, 90., &KEYS[i..i + 1].to_uppercase()) } else { self.text.mid(g, b[0] + b[2] / 2., b[1], 84., f(SEMI, 24), c, b[2], ["Space", "Delete", "Clear"][i - 36]) } } } g.layer = 0;
        let foc = if on { d.n("foc") } else { -1. }; let mut y = 168.; if !d.get("hint").list().is_empty() { for l in d.get("hint").list() { y += self.text.para(g, 840., y, 39., f(NORMAL, 26), rgb(0xc2c2cb), 980., 3, l.str()) + 8.; if l.str().is_empty() { y += 20. } } return }
        let ch = d.get("ch").list(); let head = |me: &mut Scene, g: &mut Gpu, y: f32, a: &str, b: &str| { let w = me.text.line(g, 840., y, 38., f(SEMI, 30), WHITE, 500., a); me.text.line(g, 840. + w + 12., y + 3., 38., f(MEDIUM, 24), rgb(0xb2b2bd), 500., b); };
        if !ch.is_empty() {
            head(self, g, y, "Channels", &ch.len().to_string()); y += 56.; let mut x = 840.; let mut at: Vec<[f32; 4]> = vec![];
            for c in ch { let w = (self.text.width(g, f(SEMI, 26), c.at(0).str()) + 12. + self.text.width(g, f(SEMI, 26), c.at(1).str()) + 56.).min(420.); if x + w > 1840. { x = 840.; y += 86. } at.push([x, y, w, 72.]); x += w + 12. } y += 86.;
            g.layer = 1; let cells: Vec<_> = at.iter().map(|b| (*b, 36., 0.05, 1.)).collect(); g.tiles(&cells); let me = (foc.max(0.) as usize).min(at.len() - 1);
            for top in [false, true] { let (t, a) = if top { (1., self.pill(g, "scp", foc >= 0. && foc < at.len() as f32, at[me], 36.)) } else { (0., 1.) }; for (i, (b, c)) in at.iter().zip(ch).enumerate() {
                if top && i != me { continue } let a = if !top && i == me { self.below("scp") } else { a }; let w = self.text.line(g, b[0] + 28., b[1], 72., f(SEMI, 26), rgb(0xb2b2bd).to(SUB, t).a(a), 120., c.at(0).str()) + 12.; self.text.line(g, b[0] + 28. + w, b[1], 72., f(SEMI, 26), WHITE.to(ON, t).a(a), b[2] - 56. - w, c.at(1).str());
            } } g.layer = 0;
        }
        y += 22.; head(self, g, y, "Movies & Shows", d.s("st")); y += 56.; let list = self.items.remove("S").unwrap_or_default(); let n = ch.len() as f32; let k = d.s("k"); let sc = self.spring(&format!("ss{k}"), d.n("rs") * 290., 20.); let mut late = None; let hot = foc >= n && !list.is_empty(); let fi = (foc - n).max(0.) as usize;
        for (i, it) in list.iter().enumerate() {
            let (cx, cy) = (840. + (i % 5) as f32 * 200., y + (i / 5) as f32 * 290. - sc); if cy > H || cy < y - 290. { if cy > 0. && cy < H + 300. { let key = format!("p/{}", it.pic); self.pics.get(&key, self.frame); } continue } let a = (1. + (cy - y) / 180.).clamp(0., 1.);
            let f = hot && i == fi; let lk = format!("cS{k}:{i}"); let lift = if f || self.eases.contains_key(&lk) { self.ease(&lk, f as u8 as f32, 0.2) } else { 0. }; if lift == 0. && !f { self.eases.remove(&lk); } if f { late = Some((it.clone(), cx, cy, lift)) } else { self.card(g, it, cx, cy, 172., 258., lift, a) }
        }
        let shown = list.len(); self.items.insert("S".into(), list); let a = self.ease("slens", hot as u8 as f32, 0.16);
        if a > 0. { let (lx, vx) = self.bounce(&format!("sx{k}"), 840. + (fi % 5) as f32 * 200., 22., 0.82); let (ly, vy) = self.bounce(&format!("sy{k}"), y + ((fi / 5) as f32 - d.n("rs")) * 290., 22., 0.82); let near = late.as_ref().map_or(0., |c| (1. - ((c.1 - lx).abs() + (c.2 - ly).abs()) / 90.).max(0.)); Self::shade(g, lx, ly, 172., a * near); if let Some((it, x, y, l)) = &late { self.card(g, it, *x, *y, 172., 258., *l, 1.) } self.lens(g, lx, ly, 172., a, near, (vx, vy)) }
        let m = d.s("more"); if !m.is_empty() { let rows = (shown as f32 / 5.).ceil() - d.n("rs"); if rows <= 2. { self.text.line(g, 840., (y + rows * 290. - 6.).min(1030.), 39., f(NORMAL, 26), rgb(0xc2c2cb), 980., m); } }
    }

    fn hero(&mut self, g: &mut Gpu) { // the poster you open grows towards you and melts into the film page; Back brings it home
        let Some(h) = &self.hero else { return }; let (it, f0, open) = (h.it.clone(), h.from, h.open); let t = self.ease("hero", 1., if open { 0.46 } else { 0.3 }); if t >= 1. { if !open { self.hero = None } return }
        let far = [f0[0] + (960. - f0[0] - f0[2] / 2.) * 0.45 - 190., 60., 640., 960.]; let k = if open { t } else { 1. - t }; let b: Vec<f32> = (0..4).map(|i| f0[i] + (far[i] - f0[i]) * k).collect();
        let a = if open { 1. - t.powi(2) } else { 0.75 * (1. - t.powi(3)) }; if let Some((id, _)) = self.pics.get(&format!("p/{}", it.pic), self.frame) { g.quad(K::Pic, id, [b[0], b[1], b[2], b[3]], [0., 0., 1., 1.], [white(a); 4], 14. + 14. * k, 0.) }
    }

    fn film(&mut self, g: &mut Gpu, t: f32) {
        let d = self.part("dt"); let part = |i: f32| ((t * 1.6 - i * 0.12).clamp(0., 1.), (1. - t) * (24. + i * 12.)); let mut y = 200.; // the lines come in one after the other
        let (a, s) = part(0.); g.push(96., s, 1., a); y += self.text.para(g, 0., y, 85., fg(BOLD, 80, -2.), WHITE, 880., 2, d.s("t")) + 24.; g.pop();
        if d.get("m").yes() { let (a, s) = part(1.); g.push(96., s, 1., a); self.meta(g, 0., y, 880., d.get("m")); y += 34.; g.pop() }
        if !d.s("d").is_empty() { let (a, s) = part(2.); g.push(96., s, 1., a); y += 22. + self.text.para(g, 0., y + 22., 40., f(NORMAL, 27), rgb(0xdcdce2), 880., 5, d.s("d")); g.pop() }
        if !d.s("c").is_empty() { let (a, s) = part(3.); g.push(96., s, 1., a); y += 16. + self.text.para(g, 0., y + 16., 30., f(NORMAL, 23), rgb(0xb2b2bd), 880., 2, d.s("c")); g.pop() }
        y += 40.; let (a, s) = part(4.); g.push(96., s, 1., a); let (mut x, foc) = (0., d.n("f")); let mut at: Vec<[f32; 4]> = vec![];
        for b in d.get("b").list() { let w = self.text.width(g, f(SEMI, 29), b.at(0).str()) + 84. + if b.at(1).yes() { 40. } else { 0. }; if x > 0. && x + w > 900. { x = 0.; y += 92. } at.push([x, y, w, 74.]); x += w + 18. }
        let gap = 1. - (t * 1.25 - 0.1).clamp(0., 1.); g.layer = 1; for l in at.chunks(8) { let mut p = Glass { melt: 6. + 44. * gap, ..Glass::panel(1.) }; for b in l { p = p.add(b[0] * (1. - 0.55 * gap), b[1], b[2], b[3], 37.) } g.lens(p) } // one drop that splits into the buttons
        let me = foc.max(0.) as usize; for top in [false, true] { let ink = if top { match at.get(me) { Some(b) => self.pill(g, "bt", foc >= 0., [b[0] - 3., b[1] - 3., b[2] + 6., 80.], 40.), None => 0. } } else { 0. }; for (i, (b, j)) in at.iter().zip(d.get("b").list()).enumerate() { if top && i != me { continue } let b = [if top { b[0] } else { b[0] * (1. - 0.55 * gap) }, b[1]]; let c = if top { ON.a(ink) } else if i == me { WHITE.a(self.below("bt")) } else { WHITE }; let mut x = b[0] + 42.; if j.at(1).yes() { Self::icon(g, j.at(1).str(), x, b[1] + 24., 26., c); x += 40. } self.text.line(g, x, b[1], 74., f(SEMI, 29), c, 800., j.at(0).str()); } }
        g.layer = 0; g.pop(); if !d.get("ser").yes() { return }

        let e = self.part("eps"); let (a, _) = part(1.); g.push(1060. + (1. - t) * 90., 130., 1., a); g.layer = 1; g.shadow(0., 14., 764., 860., 34., 50., C(0., 0., 0., 0.4)); g.lens(Glass { rim: 34., bend: 88., tint: C(0.05, 0.05, 0.08, 0.3), ..Glass::panel(1.) }.add(0., 0., 764., 860., 34.));
        g.chip(16., 16., 732., 74., 37., 0.6); let s = e.s("s"); let s = if e.get("sn").yes() && !s.is_empty() { format!("‹     {s}     ›") } else { s.into() }; let c = WHITE.a(self.below("sp")); self.text.mid(g, 382., 16., 74., f(SEMI, 29), c, 700., &s); let ink = self.pill(g, "sp", e.get("sf").yes(), [16., 16., 732., 74.], 37.); self.text.mid(g, 382., 16., 74., f(SEMI, 29), ON.a(ink), 700., &s); g.layer = 1;
        let (k, n, top, ei) = (e.s("k"), self.eps.len(), e.n("top"), e.n("ei")); if n == 0 || e.n("n") == 0. { self.text.para(g, 40., 130., 42., f(NORMAL, 28), rgb(0xc2c2cb), 684., 4, e.s("msg")); g.layer = 0; g.pop(); return }
        let sc = self.spring(&format!("es{k}"), top * 118., 22.); let list = std::mem::take(&mut self.eps); let seen = |y: f32| ((y + 60.) / 60.).min((760. - y) / 60.).clamp(0., 1.); g.push(16., 106., 1., 1.);
        for up in [false, true] { let ink = if up { self.pill(g, "ep", e.get("on").yes(), [0., (ei - top) * 118., 732., 112.], 22.) } else { 0. }; for (i, ep) in list.iter().enumerate().skip(((sc / 118.) as usize).saturating_sub(1)).take(9) {
            if up && i as f32 != ei { continue } let y = if up { (ei - top) * 118. } else { i as f32 * 118. - sc }; let (on, a) = if up { (1., ink) } else { (0., seen(y) * if y > 700. { 0. } else if i as f32 == ei { self.below("ep") } else { 1. }) }; if a <= 0. { continue }
            self.text.line(g, 24., y + 20., 36., f(SEMI, 28), WHITE.to(ON, on).a(a), 684., &ep.0); self.text.line(g, 24., y + 62., 28., f(NORMAL, 22), rgb(0xc2c2cb).to(SUB, on).a(a), 684., &ep.1);
            if ep.2 > 0. { g.rect(24., y + 95., 684., 5., 2.5, white(0.24).to(white(0.3), on).a(a)); g.rect(24., y + 95., 6.84 * ep.2.min(100.), 5., 2.5, red().a(a)) }
        } }
        g.layer = 0; self.eps = list; g.pop(); g.pop();
    }

    fn nav(&mut self, g: &mut Gpu, a: f32) { // the bar, and the short message that drops out of it (or from the top edge, on a film page)
        let (ta, tk, text) = self.panel("toast", 0.2, 13., 0.72);
        let n = self.part("nav"); let (cur, foc) = (n.n("c"), n.n("f")); let mut x = 297.; let mut at: Vec<[f32; 4]> = vec![]; let up = -40. * (1. - a); let bar = a > 0. && !n.get("t").list().is_empty();
        for t in n.get("t").list() { let w = self.text.width(g, f(if t.at(1).str() == "moon" { MEDIUM } else { SEMI }, 28), t.at(0).str()) + 52. + if t.at(1).yes() { 36. } else { 0. }; at.push([x, 41., w, 58.]); x += w + 2. }
        g.layer = 1; let mut p = Glass { rim: 30., melt: 6. + 46. * (1. - tk).clamp(0., 1.), ..Glass::panel(if bar { a } else { ta }) }; if bar { g.shadow(296., 44. + up, x - 297., 60., 30., 30., C(0., 0., 0., 0.3 * a)); p = p.add(290., 34. + up, x - 285., 72., 36.) }
        if tk > 0.01 { // while it hangs on the bar the two melt together
            let s = text; let w = self.text.width(g, f(SEMI, 28), s.str()).min(1500.) + 68.; let (from, to) = if bar { (38., 126.) } else { (-90., 60.) }; let (y, w) = (from + (to - from) * tk, 150. + (w - 150.) * tk.clamp(0., 1.04));
            if g.film { g.shadow(960. - w / 2., y + 8., w, 72., 36., 34., C(0., 0., 0., 0.4 * ta)) } g.lens(p.add(960. - w / 2., y, w, 72., 36.)); self.text.mid(g, 960., y, 72., f(SEMI, 28), WHITE.a(ta * ((tk - 0.5) * 2.).clamp(0., 1.)), 1500., s.str());
        } else { g.lens(p) }
        if !bar { g.layer = 0; return } g.push(0., up, 1., a); g.layer = 0; self.text.line(g, 96., 42., 64., fg(BEBAS, 64, 2.), red(), 300., "K TV"); let c = self.part("clk"); let w = self.text.width(g, f(SEMI, 32), c.str()); self.text.line(g, 1824. - w, 50., 39., f(SEMI, 32), rgb(0xd4d4da), 400., c.str()); g.layer = 1;
        if let Some(b) = at.get(cur.max(0.) as usize).filter(|_| cur >= 0.) { let (x, _) = self.bounce("tx", b[0], 20., 0.82); let (w, _) = self.bounce("tw", b[2], 20., 0.82); g.chip(x, 41., w, 58., 29., 1.) }
        let keep = self.eases.get("tabk").map_or(0., |e| e.to); let f1 = if foc >= 0. { foc } else { keep }; if let Some(e) = self.eases.get_mut("tabk") { e.to = f1 } else { self.eases.insert("tabk".into(), Ease { from: f1, to: f1, t: 1., x: f1, seen: self.frame }); } if let Some(e) = self.eases.get_mut("tabk") { e.seen = self.frame } // where the drop was, so it goes away there
        for top in [false, true] { let ink = if top { match at.get(f1 as usize) { Some(b) => self.pill(g, "np", foc >= 0., *b, 29.), None => 0. } } else { 0. }; for (i, (b, t)) in at.iter().zip(n.get("t").list()).enumerate() {
            if top && i as f32 != f1 { continue } let moon = t.at(1).str() == "moon"; let c = if top { ON.a(ink) } else if i as f32 == cur { WHITE } else if moon { rgb(0xc2c2cb) } else { rgb(0xdcdce2) }; let c = if !top && i as f32 == f1 { c.a(self.below("np")) } else { c }; let mut x = b[0] + 26.; if t.at(1).yes() { Self::icon(g, t.at(1).str(), x, 56., 28., c); x += 36. } self.text.line(g, x, 41., 58., f(if moon { MEDIUM } else { SEMI }, 28), c, 600., t.at(0).str());
        } } g.layer = 0; g.pop();
    }

    // A panel that comes and goes: how visible it is, how far in place (it swings a little past it) and what it shows, which it keeps while it leaves.
    fn panel(&mut self, k: &str, secs: f32, w: f32, z: f32) -> (f32, f32, J) {
        let v = self.part(k); let on = v.yes() && !self.wait; let old = format!("{k}+"); if on { self.m.insert(old.clone(), v); }
        let seen = self.frame; if self.eases.get(k).map_or(true, |e| seen.wrapping_sub(e.seen) > 1) { self.eases.insert(k.into(), Ease { from: 0., to: 0., t: 1., x: 0., seen }); self.springs.insert(format!("{k}k"), Spring { x: 0., v: 0., seen }); } // new here: it comes in from nothing
        let a = self.ease(k, on as u8 as f32, secs); let (t, _) = self.bounce(&format!("{k}k"), on as u8 as f32, w, z);
        if a > 0. { self.up = true } (a, t, self.part(&old))
    }
    fn thick(g: &mut Gpu, w: f32, h: f32, r: f32) { g.layer = 1; g.shadow(0., 12., w, h, r, 44., C(0., 0., 0., 0.4)); g.lens(Glass { rim: 30., bend: 60., tint: C(0.07, 0.07, 0.09, 0.5), ..Glass::panel(1.) }.add(0., 0., w, h, r)) }
    fn note(&mut self, g: &mut Gpu, k: &str) { // a reminder, or the next episode
        let (a, t, d) = self.panel(k, 0.26, 14., 0.74); if a <= 0. { return } g.push(1104. + (1. - t) * 90., 806., 1., a); Self::thick(g, 720., 178., 36.);
        self.text.line(g, 36., 28., 28., fg(BOLD, 22, 2.), red(), 640., d.s("l")); self.text.line(g, 36., 64., 44., f(BOLD, 34), WHITE, 648., d.s("t")); self.text.line(g, 36., 118., 32., f(NORMAL, 23), rgb(0xd4d4da), 648., d.s("c")); g.layer = 0; g.pop()
    }
    fn top(&mut self, g: &mut Gpu) { // reminder, channel number, PIN
        self.note(g, "rem");
        let (a, _, d) = self.panel("num", 0.16, 14., 0.74); if a > 0. { let (w1, w2) = (self.text.width(g, fg(BOLD, 84, 4.), d.s("d")), self.text.width(g, f(NORMAL, 26), d.s("n"))); let w = (w1.max(w2) + 72.).max(260.); let (w, _) = self.bounce("numw", w, 22., 0.8); g.push(1824. - w, 80. - (1. - a) * 16., 1., a); Self::thick(g, w, 176., 36.);
            self.text.line(g, w - 32. - w1, 20., 84., fg(BOLD, 84, 4.), WHITE, 800., d.s("d")); self.text.line(g, w - 36. - w2, 120., 32., f(NORMAL, 26), rgb(0xd4d4da), 900., d.s("n")); g.layer = 0; g.pop() }
        let (a, k, d) = self.panel("pin", 0.2, 15., 0.7); if a > 0. { g.rect(0., 0., W, H, 0., C(0., 0., 0., 0.55 * a)); g.zoom(960., 453., 0.84 + 0.16 * k, a); g.push(650., 340., 1., 1.); Self::thick(g, 620., 226., 40.); self.text.mid(g, 310., 36., 46., f(BOLD, 34), WHITE, 580., d.s("t"));
            for i in 0..4 { let t = self.ease(&format!("d{i}"), ((i as f32) < d.n("n")) as u8 as f32, 0.16); let (cx, r) = (310. + (i as f32 - 1.5) * 62., 14. + 3. * t); g.line(cx - r, 125. - r, 2. * r, 2. * r, r, 3., rgb(0xb2b2bd)); g.rect(cx - r, 125. - r, 2. * r, 2. * r, r, WHITE.a(t)) } self.text.mid(g, 310., 166., 30., f(NORMAL, 22), rgb(0xc2c2cb), 580., "Number buttons · Back to cancel"); g.layer = 0; g.pop(); g.pop() }
    }

    // ---------- on top of a film or channel ----------
    fn play(&mut self, g: &mut Gpu) {
        let tall = |d: &J| if d.s("n").is_empty() { 259. } else { 294. }; let now = self.part("osd"); let (a, k, d) = self.panel("osd", 0.24, 13., 0.78); // what plays and how far it is
        if a > 0. {
            let live = d.get("live").yes(); let h = self.spring("osdh", tall(&d), 22.); g.fade(0., 720., W, 360., 0., C(0., 0., 0., 0.), C(0., 0., 0., 0.45 * a)); g.push(96., H - 56. - h + (1. - k) * 70., 1., a); Self::thick(g, 1728., h, 34.);
            self.text.line(g, 40., 30., 51., fg(BOLD, 42, -0.5), WHITE, 1648., d.s("t")); self.text.line(g, 40., 87., 33., f(NORMAL, 27), rgb(0xd4d4da), 1648., d.s("s"));
            let (x, v) = self.bounce(&format!("osp{}", d.s("t")), 16.48 * d.n("f").clamp(0., 100.), 17., 0.84); let x = x.clamp(0., 1648.); g.rect(40., 146., 1648., 8., 4., white(0.28)); if x > 0. { g.rect(40., 146., x.max(8.), 8., 4., if live { red() } else { WHITE }) }
            self.text.line(g, 40., 166., 32., f(MEDIUM, 25), rgb(0xd4d4da), 400., d.s("p")); let w = self.text.width(g, f(MEDIUM, 25), d.s("l")); self.text.line(g, 1688. - w, 166., 32., f(MEDIUM, 25), rgb(0xd4d4da), 400., d.s("l"));
            if !d.s("n").is_empty() { self.text.line(g, 40., 204., 29., f(NORMAL, 24), rgb(0xb4b4be), 1648., d.s("n")); } self.text.line(g, 40., h - 51., 25., f(NORMAL, 21), rgb(0xb4b4be), 1648., d.s("k"));
            if !live { // the knob: a drop that clears and stretches while it jumps
                let go = v.abs() > 60.; let go = self.ease("osg", go as u8 as f32, if go { 0.1 } else { 0.28 }); let (w, h) = (22. + 22. * go + (v.abs() * 0.012).min(34.), 22. + 14. * go); g.layer = 2; g.lens(Glass { tint: WHITE.a(1. - 0.85 * go), rim: 11., bend: 14., ..Glass::drop(1.) }.add(40. + x - w / 2., 150. - h / 2., w, h, h / 2.)) }
            g.layer = 0; g.pop();
        }
        let (a, k, d) = self.panel("sk", 0.2, 15., 0.72); let y = self.spring("sky", if now.yes() { H - 56. - tall(&now) - 92. } else { 708. }, 18.); // Skip Intro: above the bar while that shows
        if a > 0. { let w = self.text.width(g, f(BOLD, 28), d.str()); let o = self.text.width(g, f(BOLD, 20), "OK") + 20.; let (x, all) = (1824. - w - o - 86., w + o + 86.); g.zoom(1824., y + 36., 0.8 + 0.2 * k, a); g.shadow(x, y + 10., all, 72., 36., 34., C(0., 0., 0., 0.42)); g.layer = 1; g.lens(Glass::panel(1.).add(x, y, all, 72., 36.));
            self.text.line(g, x + 34., y, 72., f(BOLD, 28), ON, 900., d.str()); g.rect(1790. - o, y + 21., o, 30., 8., WHITE); self.text.line(g, 1800. - o, y + 21., 30., f(BOLD, 20), INK, 90., "OK"); g.layer = 0; g.pop() }
        self.note(g, "un");
        let (a, k, d) = self.panel("mg", 0.2, 15., 0.76); if a > 0. { // the channels, over the one that plays
            let n = d.n("n").min(7.); g.zoom(96., 96., 0.88 + 0.12 * k, a); g.push(96., 96., 1., 1.); let h = 69. + n * 108.; Self::thick(g, 700., h, 34.); let sc = self.spring("mgs", d.n("cs") * 108., 22.); self.channels(g, &d, "mgp", sc, true, [20., 20., 660.], (-10., n * 108.)); self.text.line(g, 38., h - 41., 25., f(NORMAL, 21), rgb(0xc2c2cb), 640., d.s("h")); g.layer = 0; g.pop(); g.pop() }
        let (a, k, d) = self.panel("tr", 0.2, 15., 0.76); if a > 0. { // sound and subtitles; a list longer than the screen scrolls
            let l = d.get("r").list(); let (mut ys, mut y) = (vec![], 0f32); for r in l { ys.push(y); y += if r.at(0).str() == "h" { 51. } else { 64. } } let i = d.n("i").max(0.) as usize; let fy = ys.get(i).copied().unwrap_or(0.); let area = y.min(744.); let to = (fy + 32. - area / 2.).clamp(0., y - area);
            let sc = self.spring("trs", to, 20.); let ah = self.spring("trh", area, 20.); g.zoom(1824., 96., 0.88 + 0.12 * k, a); g.push(1264., 96., 1., 1.); Self::thick(g, 560., 144. + ah, 34.); self.text.line(g, 38., 26., 39., f(BOLD, 32), WHITE, 480., "Audio & Subtitles"); g.push(0., 75., 1., 1.);
            for top in [false, true] { let ink = if top { self.pill(g, "trp", !l.is_empty(), [20., fy - to, 520., 64.], 32.) } else { 0. }; for (j, r) in l.iter().enumerate() {
                if top && j != i { continue } let y = if top { fy - to } else { ys[j] - sc }; let a = if top { ink } else { (1. + y / 24.).min((ah - 40. - y) / 24.).clamp(0., 1.) * if j == i { self.below("trp") } else { 1. } }; if a <= 0. { continue } if r.at(0).str() == "h" { self.text.line(g, 38., y + 18., 25., fg(BOLD, 21, 2.), rgb(0xc2c2cb).a(a), 480., &r.at(1).str().to_uppercase()); continue }
                let dim = r.at(0).str() == "x"; let c = if top { ON } else if dim { rgb(0xc2c2cb) } else { WHITE }.a(a); if r.at(2).yes() { Self::icon(g, "check", 40., y + 20., 24., c) } self.text.line(g, 82., y, 64., f(if dim { MEDIUM } else { SEMI }, 27), c, 440., r.at(1).str());
            } } g.layer = 1; g.pop(); self.text.line(g, 38., 93. + ah, 25., f(NORMAL, 21), rgb(0xc2c2cb), 480., "OK select  ·  Back close"); g.layer = 0; g.pop(); g.pop() }
    }
}
