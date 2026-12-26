// Letters: drawn once per size into one picture on the graphics chip (2 MB), after that a word is a handful of small rectangles.
use crate::gpu::{Gpu, C, K};
use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use std::{collections::HashMap, rc::Rc};
pub const NORMAL: u8 = 0; pub const MEDIUM: u8 = 1; pub const SEMI: u8 = 2; pub const BOLD: u8 = 3; pub const BEBAS: u8 = 4;
const SIDE: i32 = 1024; const TALL: i32 = 2048;
#[derive(Clone, Copy)] struct G { uv: [f32; 4], x: f32, y: f32, w: f32, h: f32, adv: f32 } // x, y from the pen on the baseline
#[derive(Clone, Copy)] pub struct F { pub f: u8, pub px: u16, pub gap: f32 } // font, CSS size, letter spacing
pub fn f(f: u8, px: u16) -> F { F { f, px, gap: 0. } }
pub fn fg(f: u8, px: u16, gap: f32) -> F { F { f, px, gap } }
pub struct Text { fonts: Vec<FontRef<'static>>, spare: Option<FontRef<'static>>, tex: u32, have: HashMap<(u8, u16, char), G>, x: i32, y: i32, row: i32, full: bool, wrapped: HashMap<(String, u8, u16, u16, u8), Rc<Vec<String>>> }
impl Text {
    pub fn new(g: &Gpu) -> Text {
        let fonts = [&include_bytes!("../fonts/inter-400.ttf")[..], include_bytes!("../fonts/inter-500.ttf"), include_bytes!("../fonts/inter-600.ttf"), include_bytes!("../fonts/inter-700.ttf"), include_bytes!("../fonts/bebas.ttf")].map(|d| FontRef::try_from_slice(d).unwrap()).into();
        let spare = std::fs::read("/usr/share/fonts/truetype/DejaVuSans.ttf").ok().and_then(|d| FontRef::try_from_slice(Box::leak(d.into_boxed_slice())).ok()); // for the odd letter Inter doesn't have
        Text { fonts, spare, tex: g.texture(SIDE, TALL, true), have: HashMap::new(), x: 0, y: 0, row: 0, full: false, wrapped: HashMap::new() }
    }
    pub fn tidy(&mut self) { if self.full { self.have.clear(); self.x = 0; self.y = 0; self.row = 0; self.full = false } if self.wrapped.len() > 200 { self.wrapped.clear() } } // between frames
    fn glyph(&mut self, g: &Gpu, f: F, c: char) -> G {
        if let Some(g) = self.have.get(&(f.f, f.px, c)) { return *g }
        let mut font = &self.fonts[f.f as usize]; if font.glyph_id(c) == GlyphId(0) { if let Some(s) = &self.spare { font = s } }
        let id = font.glyph_id(c); let scale = PxScale::from(f.px as f32 * font.height_unscaled() / font.units_per_em().unwrap_or(1000.)); let sf = font.as_scaled(scale);
        let mut out = G { uv: [0.; 4], x: 0., y: 0., w: 0., h: 0., adv: if c < ' ' || id == GlyphId(0) { 0. } else { sf.h_advance(id) } };
        if id != GlyphId(0) { if let Some(o) = sf.outline_glyph(id.with_scale(scale)) {
            let b = o.px_bounds(); let (w, h) = (b.width() as i32, b.height() as i32);
            if self.x + w + 1 > SIDE { self.x = 0; self.y += self.row; self.row = 0 } if self.y + h + 1 > TALL { self.full = true; return out }
            let mut d = vec![0u8; (w * h) as usize]; o.draw(|x, y, v| if let Some(p) = d.get_mut(y as usize * w as usize + x as usize) { *p = (v.min(1.) * 255. + 0.5) as u8 });
            g.upload(self.tex, self.x, self.y, w, h, true, &d); let (s, t) = (SIDE as f32, TALL as f32);
            out = G { uv: [self.x as f32 / s, self.y as f32 / t, (self.x + w) as f32 / s, (self.y + h) as f32 / t], x: b.min.x, y: b.min.y, w: w as f32, h: h as f32, adv: out.adv };
            self.x += w + 1; self.row = self.row.max(h + 1);
        } }
        self.have.insert((f.f, f.px, c), out); out
    }
    pub fn warm(&mut self, g: &Gpu, f: F, s: &str) { for c in s.chars() { self.glyph(g, f, c); } }
    pub fn width(&mut self, g: &Gpu, f: F, s: &str) -> f32 { s.chars().map(|c| self.glyph(g, f, c).adv + f.gap).sum() }
    fn cut(&mut self, g: &Gpu, f: F, s: &str, max: f32) -> String { // "A long title th…"
        let dots = self.glyph(g, f, '…').adv; let (mut w, mut end) = (0., 0);
        for (i, c) in s.char_indices() { w += self.glyph(g, f, c).adv + f.gap; if w + dots > max { break } end = i + c.len_utf8() }
        format!("{}…", s[..end].trim_end())
    }
    // One line, in the middle of a box of height h, like CSS line-height. Longer than max: cut with "…". Returns its width.
    pub fn line(&mut self, g: &mut Gpu, x: f32, y: f32, h: f32, f: F, c: C, max: f32, s: &str) -> f32 {
        let full = self.width(g, f, s); let short; let s = if full > max + 1. { short = self.cut(g, f, s, max); &short[..] } else { s };
        let font = &self.fonts[f.f as usize]; let k = f.px as f32 / font.units_per_em().unwrap_or(1000.); let (a, d) = (font.ascent_unscaled() * k, -font.descent_unscaled() * k);
        let base = (y + (h - a - d) / 2. + a).round(); let mut pen = x;
        for ch in s.chars() { let q = self.glyph(g, f, ch); if q.w > 0. { g.quad(K::Glyph, self.tex, [(pen + q.x).round(), base + q.y, q.w, q.h], q.uv, [c; 4], 0., 0.) } pen += q.adv + f.gap }
        pen - x
    }
    pub fn mid(&mut self, g: &mut Gpu, cx: f32, y: f32, h: f32, f: F, c: C, max: f32, s: &str) { let w = self.width(g, f, s).min(max); self.line(g, (cx - w / 2.).round(), y, h, f, c, max, s); }
    pub fn wrap(&mut self, g: &Gpu, f: F, s: &str, max: f32, lines: usize) -> Rc<Vec<String>> {
        let key = (s.to_string(), f.f, f.px, max as u16, lines as u8); if let Some(r) = self.wrapped.get(&key) { return r.clone() }
        let words: Vec<&str> = s.split_whitespace().collect(); let (mut out, mut cur, mut i): (Vec<String>, String, usize) = (vec![], String::new(), 0);
        while i < words.len() {
            let try_ = if cur.is_empty() { words[i].to_string() } else { format!("{cur} {}", words[i]) };
            if cur.is_empty() || self.width(g, f, &try_) <= max { cur = try_; i += 1; continue }
            if out.len() + 1 == lines { cur = self.cut(g, f, &format!("{cur} {}", words[i..].join(" ")), max); break } // the last line takes the rest and is cut
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() { out.push(cur) } let r = Rc::new(out); self.wrapped.insert(key, r.clone()); r
    }
    pub fn para(&mut self, g: &mut Gpu, x: f32, y: f32, lh: f32, f: F, c: C, max: f32, lines: usize, s: &str) -> f32 { let l = self.wrap(g, f, s, max, lines); for (i, s) in l.iter().enumerate() { self.line(g, x, y + i as f32 * lh, lh, f, c, max, s); } l.len() as f32 * lh }
}
