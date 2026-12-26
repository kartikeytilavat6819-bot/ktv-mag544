// Pictures: fetched and prepared on two background threads at the size they are shown, then handed to the graphics chip a slice per frame,
// so a picture arriving never makes an animation stumble. Only what is on or near the screen is kept.
use crate::gpu::Gpu;
use std::{collections::{HashMap, HashSet}, io::{Read, Write}, net::{TcpStream, ToSocketAddrs}, sync::{Condvar, Mutex}, time::{Duration, Instant}};
pub struct Img { pub w: usize, pub h: usize, pub d: Vec<u8> }
struct Todo { list: Vec<String>, busy: HashSet<String> }
static TODO: Mutex<Option<Todo>> = Mutex::new(None); static CV: Condvar = Condvar::new();

fn get(url: &str, hops: u8) -> Option<Vec<u8>> { // a file, or http; an answer "go there" is followed twice
    if !url.starts_with("http://") { return std::fs::read(url).ok() }
    let (host, path) = url[7..].split_once('/').unwrap_or((&url[7..], "")); let addr = if host.contains(':') { host.to_string() } else { format!("{host}:80") };
    let mut s = TcpStream::connect_timeout(&addr.to_socket_addrs().ok()?.find(|a| a.is_ipv4())?, Duration::from_secs(8)).ok()?; s.set_read_timeout(Some(Duration::from_secs(15))).ok()?;
    write!(s, "GET /{path} HTTP/1.0\r\nHost: {host}\r\nConnection: close\r\n\r\n").ok()?; let mut d = vec![]; s.take(12 << 20).read_to_end(&mut d).ok()?;
    let e = d.windows(4).position(|w| w == b"\r\n\r\n")?; let h = String::from_utf8_lossy(&d[..e]).to_string(); let code = h.split(' ').nth(1)?;
    if code.starts_with('3') && hops > 0 { let l = h.lines().find(|l| l.to_ascii_lowercase().starts_with("location:"))?; return get(l[9..].trim(), hops - 1) }
    let want = h.lines().find(|l| l.to_ascii_lowercase().starts_with("content-length:")).and_then(|l| l[15..].trim().parse::<usize>().ok()); let body = d.split_off(e + 4);
    if code == "200" && want.map_or(true, |n| n == body.len()) { Some(body) } else { None }
}
fn enc(u: &str) -> String { u.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
fn jpeg(d: &[u8]) -> Option<Img> {
    use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let o = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGB).set_max_width(4000).set_max_height(6000); let mut j = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(d), o);
    let d = j.decode().ok()?; let (w, h) = j.dimensions()?; if d.len() == w * h * 3 && w > 0 && h > 0 { Some(Img { w, h, d }) } else { None }
}
// Which source pixels make up each target pixel, and how much of each: an average when it gets smaller, a blend when it gets bigger.
fn spans(from: f32, len: f32, n: usize, max: usize) -> Vec<(usize, Vec<u32>)> {
    let k = len / n as f32; (0..n).map(|i| {
        let (c, r) = (from + (i as f32 + 0.5) * k, (k / 2.).max(0.5)); let (a, b) = ((c - r).max(0.), (c + r).min(max as f32)); let first = (a as usize).min(max - 1); let last = ((b.ceil() as usize).max(first + 1)).min(max);
        let w: Vec<f32> = (first..last).map(|p| ((p + 1) as f32).min(b) - (p as f32).max(a)).collect(); let s: f32 = w.iter().sum(); let mut v: Vec<u32> = w.iter().map(|x| (x / s * 256. + 0.5) as u32).collect();
        let t: u32 = v.iter().sum(); let m = v.len() / 2; v[m] = v[m] + 256 - t; (first, v)
    }).collect()
}
pub fn cover(i: &Img, w: usize, h: usize, top: f32) -> Img { // like CSS background-size: cover
    let s = (w as f32 / i.w as f32).max(h as f32 / i.h as f32); let (sw, sh) = (w as f32 / s, h as f32 / s);
    let (xs, ys) = (spans((i.w as f32 - sw) / 2., sw, w, i.w), spans((i.h as f32 - sh) * top, sh, h, i.h)); let y0 = ys[0].0; let y1 = ys[h - 1].0 + ys[h - 1].1.len();
    let mut mid = vec![0u16; w * (y1 - y0) * 3]; // first across, then down
    for y in y0..y1 { let row = &i.d[y * i.w * 3..(y + 1) * i.w * 3]; let out = &mut mid[(y - y0) * w * 3..(y - y0 + 1) * w * 3];
        for (o, (a, v)) in out.chunks_exact_mut(3).zip(&xs) { let mut c = [0u32; 3]; for (p, k) in row[a * 3..].chunks_exact(3).zip(v) { c[0] += p[0] as u32 * k; c[1] += p[1] as u32 * k; c[2] += p[2] as u32 * k } for j in 0..3 { o[j] = c[j] as u16 } } }
    let mut d = vec![0u8; w * h * 3];
    for (o, (a, v)) in d.chunks_exact_mut(w * 3).zip(&ys) { let mut acc = vec![0u32; w * 3]; for (n, k) in v.iter().enumerate() { let r = &mid[(a - y0 + n) * w * 3..]; for (s, p) in acc.iter_mut().zip(r) { *s += *p as u32 * k } } for (p, s) in o.iter_mut().zip(&acc) { *p = (*s >> 16).min(255) as u8 } }
    Img { w, h, d }
}
// How much of the art is left after the dark shading, along one side. All of K TV's shadings run straight across or straight down.
fn left(n: usize, scale: f32, g: &[&[(f32, f32)]]) -> Vec<f32> {
    (0..n).map(|i| g.iter().map(|s| { let t = (i as f32 + 0.5) / n as f32 * scale; let j = s.iter().position(|p| p.0 >= t).unwrap_or(s.len() - 1); if j == 0 || t >= s[j].0 { return 1. - s[j].1 } let (a, b) = (s[j - 1], s[j]); 1. - (a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0)) }).product()).collect()
}
fn make(key: &str) -> Option<Img> {
    let (kind, url) = (key.as_bytes()[0], &key[2..]);
    let d = if url.starts_with("http://") { get(&format!("http://127.0.0.1:8098/img?u={}", enc(url)), 2).or_else(|| get(url, 2)) } else { get(url, 0) }?; let i = jpeg(&d)?;
    if kind == b'p' { return Some(cover(&i, 228, 342, 0.5)) } if kind == b's' { return Some(if (i.w, i.h) == (1920, 1080) { i } else { cover(&i, 1920, 1080, 0.5) }) } // a poster; a photo of the screensaver
    let tiny = cover(&i, 64, 36, 0.22); let mean = tiny.d.chunks_exact(3).map(|p| p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11).sum::<f32>() / 2304.; let gain = (66. / mean.max(1.)).clamp(0.4, 2.6); // the colours of the art, evened out: a dark film still gives the glass something to bend, a bright one leaves white text readable
    let vivid = |mut t: Img| { for p in t.d.chunks_exact_mut(3) { let l = p[0] as f32 * 0.3 + p[1] as f32 * 0.59 + p[2] as f32 * 0.11; for c in p { let v = (l + (*c as f32 - l) * 1.4).max(0.) * gain; *c = (140. * (1. - (-v / 140.).exp())) as u8 } } t }; let wide = |t: &Img, w, h| cover(&cover(&cover(&cover(t, 192, 108, 0.5), 48, 27, 0.5), 160, 90, 0.5), w, h, 0.5); // there and back a few times: soft, without corners
    const X: &[(f32, f32)] = &[(0., 0.6), (0.36, 0.4), (0.7, 0.1), (1., 0.1)]; const Y: &[(f32, f32)] = &[(0., 0.5), (0.17, 0.), (0.55, 0.1), (1., 0.6)];
    const AX: &[(f32, f32)] = &[(0., 0.9), (0.32, 0.6), (0.62, 0.)]; const AY: &[(f32, f32)] = &[(0.55, 0.), (1., 1.)]; const AYB: &[(f32, f32)] = &[(0.4, 0.), (0.7, 1.)];
    if kind == b'd' { return Some(wide(&vivid(tiny), 640, 360)) } // only its colours: Live TV, Guide, Movies, Series, Search
    let (mut o, tx, ty) = (cover(&i, 1280, 720, 0.22), left(1280, 1., &[X, AX]), left(720, 1., if kind == b'b' { &[AYB] } else { &[Y, AY] })); let soft = wide(&vivid(cover(&tiny, 32, 18, 0.5)), 1280, 720); // b = Home, a = a film's page: where the art ends its colours go on
    let tx: Vec<u32> = tx.iter().map(|v| (v * 4096.) as u32).collect(); let ty: Vec<u32> = ty.iter().map(|v| (v * 4096.) as u32).collect();
    const B: [[u32; 8]; 8] = [[0, 32, 8, 40, 2, 34, 10, 42], [48, 16, 56, 24, 50, 18, 58, 26], [12, 44, 4, 36, 14, 46, 6, 38], [60, 28, 52, 20, 62, 30, 54, 22], [3, 35, 11, 43, 1, 33, 9, 41], [51, 19, 59, 27, 49, 17, 57, 25], [15, 47, 7, 39, 13, 45, 5, 37], [63, 31, 55, 23, 61, 29, 53, 21]];
    for (y, (row, soft)) in o.d.chunks_exact_mut(o.w * 3).zip(soft.d.chunks_exact(o.w * 3)).enumerate() { for (x, (p, s)) in row.chunks_exact_mut(3).zip(soft.chunks_exact(3)).enumerate() { // out = colour + (art - colour) x what is left, with a fine pattern that hides colour steps
        let m = tx[x] as u64 * ty[y] as u64 >> 12; let r = 4096 - m; for (c, s) in p.iter_mut().zip(s) { *c = ((*c as u64 * m + *s as u64 * r + B[y & 7][x & 7] as u64 * 64) >> 12).min(255) as u8 }
    } }
    Some(o)
}
pub fn worker(done: impl Fn(String, Option<Img>)) {
    loop {
        let key = { let mut t = TODO.lock().unwrap(); loop { let Some(q) = t.as_mut() else { t = CV.wait(t).unwrap(); continue }; if let Some(k) = q.list.pop() { q.busy.insert(k.clone()); break k } t = CV.wait(t).unwrap() } };
        let i = std::panic::catch_unwind(|| make(&key)).ok().flatten(); if let Some(q) = TODO.lock().unwrap().as_mut() { q.busy.remove(&key); } done(key, i);
    }
}

struct Tex { id: u32, w: i32, h: i32, sent: i32, data: Vec<u8>, born: f64, used: u32, bad: Option<Instant> } // sent = rows already on the chip
pub struct Pics { t: HashMap<String, Tex>, want: Vec<String>, asked: Vec<String>, pub bytes: usize }
impl Pics {
    pub fn new() -> Pics { *TODO.lock().unwrap() = Some(Todo { list: vec![], busy: HashSet::new() }); Pics { t: HashMap::new(), want: vec![], asked: vec![], bytes: 0 } }
    // The picture if it is there (with when it came), else it is fetched. Call it for what is nearly on screen too.
    pub fn get(&mut self, key: &str, frame: u32) -> Option<(u32, f64)> {
        if key.len() < 3 { return None }
        match self.t.get_mut(key) {
            Some(t) if t.bad.map_or(true, |b| b.elapsed().as_secs() < 60) => { t.used = frame; if t.id != 0 && t.sent == t.h { Some((t.id, t.born)) } else { None } }
            _ => { if !self.want.iter().any(|k| k == key) { self.want.push(key.into()) } None }
        }
    }
    pub fn bad(&self, key: &str) -> bool { self.t.get(key).map_or(false, |t| t.bad.is_some()) }
    pub fn came(&mut self, key: String, i: Option<Img>, frame: u32) { self.asked.retain(|k| *k != key); self.t.retain(|_, t| t.bad.map_or(true, |b| b.elapsed().as_secs() < 60)); if self.t.get(&key).map_or(false, |t| t.bad.is_none()) { return } let t = match i { Some(i) => Tex { id: 0, w: i.w as i32, h: i.h as i32, sent: 0, data: i.d, born: 0., used: frame, bad: None }, None => Tex { id: 0, w: 0, h: 0, sent: 0, data: vec![], born: 0., used: frame, bad: Some(Instant::now()) } }; self.t.insert(key, t); }
    pub fn ask(&mut self) { // after each frame: what is still missing, first wanted first
        let mut l = std::mem::take(&mut self.want); l.reverse(); if l == self.asked { return } self.asked = l.clone();
        if let Some(q) = TODO.lock().unwrap().as_mut() { l.retain(|k| !q.busy.contains(k)); q.list = l } CV.notify_all();
    }
    pub fn upload(&mut self, g: &Gpu, now: f64, frame: u32) -> bool { // at most about 0.7 MB per frame; true = more to come
        let mut room = 700_000i32; let new: Vec<String> = self.t.iter().filter(|(_, t)| !t.data.is_empty()).map(|(k, _)| k.clone()).collect(); let mut more = false;
        for k in new {
            if room <= 0 { more = true; break } let (w, h, id) = { let t = &self.t[&k]; (t.w, t.h, t.id) }; let id = if id == 0 { self.place(g, w, h, frame) } else { id }; let t = self.t.get_mut(&k).unwrap(); t.id = id;
            let n = (room / (w * 3)).max(1).min(h - t.sent); let at = (t.sent * w * 3) as usize; g.upload(id, 0, t.sent, w, n, false, &t.data[at..]); t.sent += n; room -= n * w * 3;
            if t.sent == h { t.data = vec![]; t.born = now } else { more = true }
        }
        more
    }
    // Every size of picture has a fixed number of places; a new one takes the place of the one of its size not seen for longest.
    // Making and freeing them all day instead broke the driver's memory into pieces: 24 MB of pictures took up to 85.
    fn place(&mut self, g: &Gpu, w: i32, h: i32, frame: u32) -> u32 {
        let most = if w == 228 { 72 } else { 2 }; let same = || self.t.iter().filter(|(_, t)| t.id != 0 && (t.w, t.h) == (w, h));
        let old = if same().count() < most { None } else { same().filter(|(_, t)| frame.wrapping_sub(t.used) > 2).min_by_key(|(_, t)| t.used).map(|(k, _)| k.clone()) };
        if let Some(k) = old { return self.t.remove(&k).unwrap().id } self.bytes += (w * h * 3) as usize; g.texture(w, h, false)
    }
    pub fn drop_all(&mut self, g: &Gpu) { for (_, t) in self.t.drain() { if t.id != 0 { g.free(t.id) } } self.bytes = 0; self.asked.clear() } // a film plays: give the memory back
}
#[test]
fn pictures() {
    let i = Img { w: 4, h: 2, d: (0..24).map(|v| v * 10).collect() }; let same = cover(&i, 4, 2, 0.5); assert_eq!(same.d, i.d); // same size = untouched
    let flat = Img { w: 301, h: 447, d: vec![200; 301 * 447 * 3] }; for (w, h) in [(228, 342), (1280, 720), (32, 18), (7, 900)] { let c = cover(&flat, w, h, 0.22); assert!(c.d.len() == w * h * 3 && c.d.iter().all(|v| *v >= 199), "{w}x{h}"); }
    let l = left(100, 1., &[&[(0., 0.5), (0.5, 0.), (1., 0.)]]); assert!((l[0] - 0.505).abs() < 0.01 && l[99] == 1.);
    assert!(jpeg(b"not a picture").is_none() && jpeg(&[0xff, 0xd8, 0xff]).is_none()); assert_eq!(enc("http://a/b c"), "http%3A%2F%2Fa%2Fb%20c");
}
