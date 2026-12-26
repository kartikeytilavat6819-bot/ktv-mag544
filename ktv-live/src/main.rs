// ktv-live: opens TV channels faster. A channel is a list of 6-second pieces of video. The player fetches list, second list and piece over a new
// connection each. This does it over one that stays open, opens it already when the key is pressed, and gives the player the same list from this
// box's memory, with the pieces already coming in, each over up to three connections: the provider's are often slow or stand still, but not all at once. (One endless stream instead of a list was tried: the player stutters or shows nothing.)
// Some films come as such a list too. Those are kept minutes ahead in memory, over more connections, and get a new link when the old one runs out.
// Loopback only.  GET /open?u=<link> -> {"id":n}, then play /n.m3u8 (a film: /open/<second to start at>?u=, /renew?u=<new link>)     GET /warm?u=<server> = connect ahead     GET /close     GET /stat
// Anything it doesn't understand (encrypted or other formats) is answered with an error, and the page gives the player the link itself.
use std::{collections::VecDeque, io::{self, Read, Write}, net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs}, sync::{atomic::{AtomicU64, Ordering::SeqCst}, Condvar, Mutex, MutexGuard}, thread, time::{Duration, Instant}};

const HANDS: usize = 6; // connections for the pieces of a film; a channel gets half of them

// ---------- connections ----------
#[cfg(unix)] fn secure(name: &str, s: TcpStream) -> io::Result<Conn> {
    static CFG: std::sync::OnceLock<std::sync::Arc<rustls::ClientConfig>> = std::sync::OnceLock::new(); // one for all: it also remembers servers, which shortens the next greeting
    let cfg = CFG.get_or_init(|| rustls::ClientConfig::builder().with_root_certificates(rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned())).with_no_client_auth().into());
    let c = rustls::ClientConnection::new(cfg.clone(), name.to_string().try_into().map_err(|_| bad("name"))?).map_err(|e| bad(&e.to_string()))?; let mut t = rustls::StreamOwned::new(c, s);
    while t.conn.is_handshaking() { t.conn.complete_io(&mut t.sock)?; } Ok(Conn { w: Wire::Tls(Box::new(t)), buf: vec![] })
}
#[cfg(windows)] fn secure(_: &str, _: TcpStream) -> io::Result<Conn> { Err(bad("no https on the PC")) }
enum Wire { Plain(TcpStream), #[cfg(unix)] Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>) }
struct Conn { w: Wire, buf: Vec<u8> }
struct Head { code: u32, to: String, size: usize } // to = where it moved to, size = of the whole file when only a part was asked for
enum Left { Bytes(u64), Chunk(u64), Close, End } // what is still to come of an answer
static IDLE: Mutex<Vec<(String, Conn, Instant)>> = Mutex::new(vec![]); static WARMING: Mutex<Vec<String>> = Mutex::new(vec![]); // open and waiting, and being opened
fn bad(s: &str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, s.to_string()) }
fn split(u: &str) -> Option<(&str, &str)> { let a = u.find("://")? + 3; let b = u[a..].find('/').map_or(u.len(), |i| a + i); Some((&u[..b], if b == u.len() { "/" } else { &u[b..] })) } // server, path
fn join(base: &str, u: &str) -> String { if u.contains("://") { return u.into() } let (o, p) = split(base).unwrap_or((base, "/")); if u.starts_with('/') { return format!("{o}{u}") } let p = p.split('?').next().unwrap_or("/"); format!("{o}{}{u}", &p[..p.rfind('/').map_or(0, |i| i + 1)]) }

impl Conn {
    fn new(origin: &str) -> io::Result<Conn> {
        let tls = origin.starts_with("https://"); let host = &origin[origin.find("://").ok_or_else(|| bad("link"))? + 3..]; let name = host.rsplit_once(':').map_or(host, |h| h.0);
        let mut err = bad("no address"); static NAMES: Mutex<Vec<(String, SocketAddr, Instant)>> = Mutex::new(vec![]); // asking the router for the address takes as long as the rest
        let known: Vec<SocketAddr> = NAMES.lock().unwrap().iter().filter(|n| n.0 == host && n.2.elapsed() < Duration::from_secs(600)).map(|n| n.1).collect();
        let all = if !known.is_empty() { known } else { let a: Vec<SocketAddr> = if host.contains(':') { host.to_socket_addrs()?.collect() } else { (host, if tls { 443 } else { 80 }).to_socket_addrs()?.collect() }; let mut n = NAMES.lock().unwrap(); n.retain(|n| n.0 != host); n.extend(a.iter().map(|a| (host.to_string(), *a, Instant::now()))); a };
        for a in all { match TcpStream::connect_timeout(&a, Duration::from_secs(3)) {
            Ok(s) => { s.set_nodelay(true)?; s.set_read_timeout(Some(Duration::from_secs(5)))?; s.set_write_timeout(Some(Duration::from_secs(5)))?;
                if !tls { return Ok(Conn { w: Wire::Plain(s), buf: vec![] }) }
                return secure(name, s) }
            Err(e) => { NAMES.lock().unwrap().retain(|n| n.0 != host); err = e } } }
        Err(err)
    }
    fn alive(&mut self) -> bool { // servers close a waiting connection after some seconds
        let s = match &self.w { Wire::Plain(s) => s, #[cfg(unix)] Wire::Tls(t) => &t.sock }; if s.set_nonblocking(true).is_err() { return false }
        let ok = match &mut self.w { Wire::Plain(s) => matches!(s.peek(&mut [0]), Err(e) if e.kind() == io::ErrorKind::WouldBlock),
            #[cfg(unix)] Wire::Tls(t) => loop { match t.conn.read_tls(&mut t.sock) { Ok(0) => break false, Ok(_) => if !t.conn.process_new_packets().is_ok_and(|s| !s.peer_has_closed()) { break false }, Err(e) => break e.kind() == io::ErrorKind::WouldBlock } } };
        let s = match &self.w { Wire::Plain(s) => s, #[cfg(unix)] Wire::Tls(t) => &t.sock }; s.set_nonblocking(false).is_ok() && ok
    }
    fn warm(o: &str, n: usize) { // one more, unless n are there or on their way
        { let mut w = WARMING.lock().unwrap(); let mut l = IDLE.lock().unwrap(); l.retain_mut(|c| c.0 != o || c.1.alive()); if w.iter().filter(|x| *x == o).count() + l.iter().filter(|c| c.0 == o).count() >= n { return } w.push(o.into()) } if let Ok(c) = Conn::new(o) { c.park(o) } let mut w = WARMING.lock().unwrap(); if let Some(i) = w.iter().position(|x| x == o) { w.swap_remove(i); } }
    fn take(origin: &str) -> io::Result<(Conn, bool)> { // true = it has waited, the server may have closed it
        loop {
            { let mut l = IDLE.lock().unwrap(); l.retain_mut(|c| c.2.elapsed() < Duration::from_secs(50) && (c.0 != origin || c.1.alive())); if let Some(i) = l.iter().rposition(|c| c.0 == origin) { return Ok((l.remove(i).1, true)) } }
            if !WARMING.lock().unwrap().iter().any(|x| x == origin) { return Ok((Conn::new(origin)?, false)) } thread::sleep(Duration::from_millis(3));
        }
    }
    fn patience(&self, ms: u64) { let s = match &self.w { Wire::Plain(s) => s, #[cfg(unix)] Wire::Tls(t) => &t.sock }; s.set_read_timeout(Some(Duration::from_millis(ms))).ok(); }
    fn park(self, origin: &str) { let mut l = IDLE.lock().unwrap(); l.push((origin.into(), self, Instant::now())); if l.len() > 6 { l.remove(0); } }
    fn more(&mut self) -> io::Result<usize> { let mut b = [0u8; 16384]; let n = match &mut self.w { Wire::Plain(s) => s.read(&mut b)?, #[cfg(unix)] Wire::Tls(s) => s.read(&mut b)? }; self.buf.extend(&b[..n]); Ok(n) }
    fn line(&mut self) -> io::Result<String> { loop { if let Some(i) = self.buf.iter().position(|c| *c == b'\n') { let l: Vec<u8> = self.buf.drain(..=i).collect(); return Ok(String::from_utf8_lossy(&l).trim_end().into()) } if self.buf.len() > 65536 || self.more()? == 0 { return Err(bad("cut off")) } } }
    fn send(&mut self, origin: &str, path: &str, part: &str) -> io::Result<()> { // part = "" or a Range line
        let host = &origin[origin.find("://").unwrap_or(0) + 3..]; let q = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Lavf/58.29.100\r\nAccept: */*\r\nConnection: keep-alive\r\n{part}\r\n");
        match &mut self.w { Wire::Plain(s) => s.write_all(q.as_bytes()), #[cfg(unix)] Wire::Tls(s) => { s.write_all(q.as_bytes())?; s.flush() } }
    }
    fn ask(&mut self, origin: &str, path: &str, part: &str) -> io::Result<(Head, Left)> { self.send(origin, path, part)?; self.answer() }
    fn answer(&mut self) -> io::Result<(Head, Left)> {
        let code = self.line()?.split(' ').nth(1).and_then(|c| c.parse().ok()).ok_or_else(|| bad("answer"))?; let (mut h, mut left) = (Head { code, to: String::new(), size: 0 }, Left::Close);
        loop { let l = self.line()?; if l.is_empty() { break } let Some((k, v)) = l.split_once(':') else { continue }; let v = v.trim();
            match k.to_ascii_lowercase().as_str() { "location" => h.to = v.into(), "content-range" => h.size = v.rsplit('/').next().and_then(|n| n.parse().ok()).unwrap_or(0), "content-length" => left = v.parse().map_or(Left::Close, Left::Bytes), "transfer-encoding" if v.eq_ignore_ascii_case("chunked") => left = Left::Chunk(0), _ => {} } }
        Ok((h, if let Left::Bytes(0) = left { Left::End } else { left }))
    }
    fn body(&mut self, left: &mut Left) -> io::Result<Option<Vec<u8>>> { // the next part of the answer; None = that was all
        let n = match left { Left::End => return Ok(None), Left::Bytes(n) => *n, Left::Close => u64::MAX,
            Left::Chunk(n) => { if *n == 0 { let mut l = self.line()?; if l.is_empty() { l = self.line()? } *n = u64::from_str_radix(l.split(';').next().unwrap_or("").trim(), 16).map_err(|_| bad("chunk"))?; if *n == 0 { while !self.line()?.is_empty() {} *left = Left::End; return Ok(None) } } *n } };
        if self.buf.is_empty() && self.more()? == 0 { return if let Left::Close = left { *left = Left::End; Ok(None) } else { Err(bad("cut off")) } }
        let k = (self.buf.len() as u64).min(n) as usize; let d: Vec<u8> = self.buf.drain(..k).collect();
        match left { Left::Bytes(n) => { *n -= k as u64; if *n == 0 { *left = Left::End } } Left::Chunk(n) => *n -= k as u64, _ => {} } Ok(Some(d))
    }
}
// Gets a link; every part of the answer goes to f, which can say stop. A connection the server had closed meanwhile is replaced once.
fn get(url: &str, part: &str, f: &mut dyn FnMut(&Head, Vec<u8>) -> bool) -> io::Result<(u32, String)> {
    let mut url = url.to_string();
    for _ in 0..4 {
        let (o, p) = split(&url).ok_or_else(|| bad("link"))?; let (o, p) = (o.to_string(), p.to_string()); let (mut c, waited) = Conn::take(&o)?;
        let r = match c.ask(&o, &p, part) { Err(_) if waited => { c = Conn::new(&o)?; c.ask(&o, &p, part)? } r => r? };
        let (h, mut left) = r; let code = h.code; let ok = code == 200 || code == 206; let whole = !matches!(left, Left::Close);
        while let Some(d) = c.body(&mut left)? { if ok && !f(&h, d) { return Ok((code, url)) } } if whole { c.park(&o) }
        if (300..400).contains(&code) && !h.to.is_empty() { url = join(&url, &h.to); continue } return Ok((code, url))
    } Err(bad("moved too often"))
}
fn text(url: &str) -> io::Result<(String, String)> { let mut d = vec![]; let (code, at) = get(url, "", &mut |_, b| { d.extend(b); d.len() < 1 << 20 })?; if code != 200 { return Err(bad(&format!("code {code}"))) } Ok((String::from_utf8_lossy(&d).into(), at)) }

// The first list only names the second one, and that name is the same for nearly every channel. So both are asked for at once, which saves a round trip.
static SECOND: Mutex<String> = Mutex::new(String::new()); // that name; empty = not known yet, "-" = this server can't do it
fn both(u: &str) -> Option<(String, String, String)> { // first list, link of the second, second list. None = ask one after the other
    let name = SECOND.lock().unwrap().clone(); if name.is_empty() || name == "-" { return None } let next = format!("{}?{}", join(u, &name), u.split_once('?')?.1);
    let (o, p) = split(u)?; let (mut c, _) = Conn::take(o).ok()?; c.send(o, p, "").ok()?; c.send(o, split(&next)?.1, "").ok()?;
    let whole = |c: &mut Conn| { let (h, mut left) = c.answer().ok()?; if matches!(left, Left::Close) { return None } let mut d = vec![]; while let Some(b) = c.body(&mut left).ok()? { d.extend(b); if d.len() > 1 << 20 { return None } } Some((h.code, String::from_utf8_lossy(&d).into_owned())) };
    let a = whole(&mut c)?; c.patience(1000); let Some(b) = whole(&mut c) else { *SECOND.lock().unwrap() = "-".into(); return None }; c.patience(5000); c.park(o); if a.0 != 200 || b.0 != 200 { return None } Some((a.1, next, b.1))
}

// ---------- lists ----------
#[derive(Default)] struct List { first: u64, long: u64, parts: Vec<(String, String)>, over: bool } // parts = what the list says about a piece, and its link
fn list(t: &str, at: &str) -> Result<List, String> { // Err = a list of lists: the link to the best one, or "" for something we can't play
    if !t.starts_with("#EXTM3U") { return Err(String::new()) } let mut l = List { long: 6, ..Default::default() }; let (mut best, mut rate, mut of_lists, mut about) = ((0, String::new()), 0u64, false, String::new());
    for s in t.lines().map(str::trim) {
        let v = |k: &str| s.strip_prefix(k);
        if let Some(a) = v("#EXT-X-STREAM-INF:") { of_lists = true; rate = a.split(',').find_map(|p| p.strip_prefix("BANDWIDTH=")).and_then(|n| n.parse().ok()).unwrap_or(0) }
        else if let Some(n) = v("#EXT-X-MEDIA-SEQUENCE:") { l.first = n.parse().unwrap_or(0) } else if let Some(n) = v("#EXT-X-TARGETDURATION:") { l.long = n.parse().unwrap_or(6) }
        else if v("#EXT-X-MEDIA:").is_some_and(|m| m.contains("URI=")) || v("#EXT-X-MAP").is_some() || v("#EXT-X-BYTERANGE").is_some() || v("#EXT-X-KEY:").is_some_and(|k| !k.contains("METHOD=NONE")) { return Err(String::new()) }
        else if s == "#EXT-X-ENDLIST" { l.over = true } else if v("#EXTINF").is_some() || s == "#EXT-X-DISCONTINUITY" { about += s; about.push('\n') }
        else if !s.is_empty() && !s.starts_with('#') { if of_lists { if best.1.is_empty() || rate > best.0 { best = (rate, join(at, s)) } } else { l.parts.push((std::mem::take(&mut about), join(at, s))) } }
    } if of_lists { Err(best.1) } else { Ok(l) }
}

// ---------- the channel that is on ----------
#[derive(Default)] struct Part { n: u64, about: String, link: String, data: Vec<u8>, later: Vec<(usize, Vec<u8>)>, size: usize, given: usize, back: Vec<(usize, usize)>, bad: Option<Instant>, gone: u8, done: bool } // data = without gaps from the start, later = what came in behind a gap, given = handed out up to here, back = handed back, bad = fails since, gone = times the server said it has no such piece
#[derive(Clone, Copy)] struct Job { n: u64, at: usize, end: usize, t: Instant, from: usize, since: Instant } // bytes at..end of piece n, t = when something came last, from and since = where and when it began
impl Part {
    fn put(&mut self, at: usize, d: &[u8]) { // two hands may bring the same bytes
        if at > self.data.len() { return match self.later.iter_mut().find(|l| l.0 + l.1.len() == at) { Some(l) => l.1.extend(d), None => self.later.push((at, d.into())) } }
        self.data.extend(d.get(self.data.len() - at..).unwrap_or(&[])); while let Some(i) = self.later.iter().position(|l| l.0 <= self.data.len()) { let l = self.later.swap_remove(i); self.data.extend(l.1.get(self.data.len() - l.0..).unwrap_or(&[])) }
        if self.size > 0 && self.data.len() >= self.size { self.done = true }
    }
    fn len(&self) -> usize { self.data.len() + self.later.iter().map(|l| l.1.len()).sum::<usize>() }
    fn drop(&mut self) -> usize { let n = self.len(); *self = Part { n: self.n, about: std::mem::take(&mut self.about), link: std::mem::take(&mut self.link), ..Default::default() }; n } // empty again, how much that was
    fn has(&self, j: &Job) -> bool { self.done || self.data.len() >= j.end || self.later.iter().any(|l| l.0 <= j.at && l.0 + l.1.len() >= j.end) }
}
struct Live { id: u64, link: String, long: u64, parts: VecDeque<Part>, want: u64, asked: Instant, busy: u32, over: bool, open: u64, got: u64, repairs: u32, jobs: [Option<Job>; HANDS], speed: f32, first: u64, film: bool, room: usize, held: usize, dead: bool, born: Instant } // first = piece to start with until the player has asked, room = most bytes in memory, held = bytes there now, dead = a film's link ran out; want = the piece the player asked for (of a channel the newest), busy = its open connections, speed = usual bytes per ms of one hand
static NOW: Mutex<Vec<Live>> = Mutex::new(vec![]); static CV: Condvar = Condvar::new(); static LAST: AtomicU64 = AtomicU64::new(0); static FAILED: AtomicU64 = AtomicU64::new(0); static NOT: Mutex<Vec<String>> = Mutex::new(vec![]); // newest one asked for, newest one that didn't open, channels in a format that is left to the player. // the old channel stays until the player has asked for the new one: cut off earlier, the player reports a broken stream
fn now() -> MutexGuard<'static, Vec<Live>> { NOW.lock().unwrap_or_else(|e| e.into_inner()) }
fn on<T>(id: u64, f: impl FnOnce(&mut Live) -> T) -> Option<T> { let mut g = now(); g.retain(|l| l.busy > 0 || l.asked.elapsed() < Duration::from_secs(if l.film { 4 * 3600 } else { 25 })); let r = f(g.iter_mut().find(|l| l.id == id)?); CV.notify_all(); Some(r) } // None = the player went away
fn mine<T>(id: u64, f: impl FnOnce(&mut Live) -> T) -> Option<T> { if LAST.load(SeqCst) == id { on(id, f) } else { None } } // None also when another channel was asked for: fetch no more

fn open(u: &str, sec: f32) -> u64 { // answers at once: the player needs a moment to stop the old channel, and by then the list is here
    let what = u.split('?').next().unwrap_or("").to_string(); if NOT.lock().unwrap().contains(&what) { return 0 } let id = LAST.fetch_add(1, SeqCst) + 1; let u = u.to_string();
    if let Some((o, _)) = split(&u) { for _ in 1..3 { let o = o.to_string(); thread::spawn(move || Conn::warm(&o, 3)); } }
    thread::spawn(move || if let Err(e) = begin(id, &u, sec) { eprintln!("ktv-live: {}: {e}", split(&u).map_or("", |s| s.0)); if e == "format" { NOT.lock().unwrap().push(what) } FAILED.fetch_max(id, SeqCst); CV.notify_all(); }); id
}
fn find(u: &str) -> Result<(List, String), String> { // the list of pieces behind a link, and where it is
    let mut u = u.to_string(); let mut ready = None;
    if let Some((a, next, b)) = both(&u) { if matches!(list(&a, &u), Err(n) if n == next) { u = next.clone(); ready = Some((b, next)) } }
    for _ in 0..3 { let (t2, at) = match ready.take() { Some(r) => r, None => text(&u).map_err(|e| e.to_string())? }; match list(&t2, &at) {
        Ok(l) if l.parts.is_empty() => return Err("empty list".into()), Ok(mut l) => { if l.over { l.first = l.first.max(1) } return Ok((l, at)) }
        Err(next) if next.is_empty() => return Err("format".into()), Err(next) => { if let Some((n, _)) = next.split_once('?').filter(|n| u.split_once('?').is_some_and(|u| u.1 == n.1)) { let dir = join(&u, ""); let mut s = SECOND.lock().unwrap(); if *s != "-" { *s = n.strip_prefix(&dir).unwrap_or("").into() } } u = next } } }
    Err("lists".into())
}
fn begin(id: u64, u: &str, sec: f32) -> Result<(), String> {
    let t = Instant::now(); let (l, at) = find(u)?; let film = l.over; let count = l.parts.len() as u64;
    let next = if film { l.first } else { l.first + count.saturating_sub(3) }; let mut first = if l.first + count > next + 1 { next + 1 } else { next }; // a player starts a channel with the second of the list
    if film { let mut s = 0.0; first = l.first; for (about, _) in &l.parts { s += about.split_once("#EXTINF:").and_then(|a| a.1.split(',').next()?.trim().parse::<f32>().ok()).unwrap_or(l.long as f32); if s > sec { break } first += 1 } first = first.min(l.first + count - 1) }
    let room = if film { memory() } else { 48 << 20 };
    { let mut g = now(); if LAST.load(SeqCst) != id { return Err("overtaken".into()) } // a later request wins, whichever is ready first
      let n = g.len().saturating_sub(1); g.drain(..n); CV.notify_all(); g.push(Live { id, link: at, long: l.long, parts: VecDeque::new(), want: 0, asked: Instant::now(), busy: 0, over: false, open: t.elapsed().as_millis() as u64, got: 0, repairs: 0, jobs: [None; HANDS], speed: 0.0, first, film, room, held: 0, dead: false, born: Instant::now() }); }
    show(id, l, next); for h in 0..if film { HANDS } else { HANDS / 2 } { thread::spawn(move || hand(id, h)); }
    if !film { thread::spawn(move || { look(id); on(id, |l| { l.over = true; l.parts.retain(|p| !p.link.is_empty()) }); }); } Ok(())
}
fn renew(u: &str) { // the film goes on with a new link
    let id = LAST.load(SeqCst); if let Ok((l, _)) = find(u) { mine(id, |x| if x.film { for (i, (_, link)) in l.parts.into_iter().enumerate() { let n = l.first + i as u64; let k = x.parts.partition_point(|p| p.n < n); if let Some(p) = x.parts.get_mut(k).filter(|p| p.n == n) { p.link = link } } x.dead = false }); }
}
fn memory() -> usize { // a third of what is free, 16 to 96 MB: some minutes of film (the test gives a number of its own)
    if let Some(mb) = std::env::args().nth(2).and_then(|a| a.parse::<usize>().ok()) { return mb << 20 }
    let kb: usize = std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| m.lines().find(|l| l.starts_with("MemAvailable"))?.split_whitespace().nth(1)?.parse().ok()).unwrap_or(300 << 10); (kb * 1024 / 3).clamp(16 << 20, 96 << 20)
}
fn show(id: u64, l: List, from: u64) { // new pieces go into the player's list, and one more that isn't there yet: the player looks at the list only every few seconds, but this way it already waits for the piece when it comes
    on(id, |x| { x.long = l.long; x.over = l.over; for (i, (about, link)) in l.parts.into_iter().enumerate() { let n = l.first + i as u64;
            let k = x.parts.partition_point(|p| p.n < n); match x.parts.get_mut(k).filter(|p| p.n == n) { Some(p) => if p.link.is_empty() { p.link = link; p.about = about }, None => if n >= from && k == x.parts.len() { x.parts.push_back(Part { n, about, link, ..Default::default() }) } } }
        if l.over { x.parts.retain(|p| !p.link.is_empty()) } else if let Some(p) = x.parts.back().filter(|p| !p.link.is_empty()) { let p = Part { n: p.n + 1, about: p.about.replace("#EXT-X-DISCONTINUITY\n", ""), ..Default::default() }; x.parts.push_back(p) }
        while x.parts.len() > 5 && x.parts[0].n < l.first && x.parts[0].n + 1 < x.want { x.parts.pop_front(); } });
}
fn pick(l: &mut Live, h: usize) -> Option<Job> { // the next part to fetch
    if l.dead { return None } let from = if l.want > 0 { l.want } else { l.first }; let k = l.parts.partition_point(|p| p.n < from); let t = Instant::now();
    if let Some(p) = l.parts.range(k..).find(|p| !p.done && !p.link.is_empty()) { // what the player needs next goes first: when that trickles in, the same again over this connection
        if let Some(j) = l.jobs.iter().flatten().find(|j| j.n == p.n && j.at < j.end && j.end < usize::MAX && j.from <= p.data.len() && !p.has(j) && j.lame(l.speed)) { if !l.jobs.iter().flatten().any(|o| o.n == j.n && o.end == j.end && o.since > j.since) { return Some(Job { t, from: j.at, since: t, ..*j }) } }
    }
    for i in k..l.parts.len() {
        let p = &l.parts[i]; if p.done || p.link.is_empty() || p.back.is_empty() && p.size > 0 && p.given >= p.size { continue } if p.back.is_empty() && p.given >= 150_000 && p.size == 0 { break } // its size comes with the first part
        if l.film && l.want == 0 && p.n > l.first + 1 { break } // only looked at so far
        if l.held >= l.room && p.n > from { // full: what lies farthest ahead makes room, after a jump back
            let n = p.n; let Some(q) = l.parts.iter_mut().rev().take_while(|q| q.n > n).find(|q| q.given > 0 && !l.jobs.iter().flatten().any(|j| j.n == q.n)) else { break }; l.held -= q.drop();
        }
        let p = &mut l.parts[i]; if let Some((at, end)) = p.back.pop() { return Some(Job { n: p.n, at, end, t, from: at, since: t }) }
        let at = p.given; p.given += if at < 150_000 { 50_000 } else if at < 450_000 { 100_000 } else { 300_000 }; if p.size > 0 { p.given = p.given.min(p.size) } return Some(Job { n: p.n, at, end: p.given, t, from: at, since: t });
    }
    let parts = &l.parts; let j = l.jobs.iter_mut().enumerate().filter(|(i, _)| *i != h).filter_map(|(_, j)| j.as_mut()).filter(|j| j.end < usize::MAX && j.at < j.end && parts.iter().any(|p| p.n == j.n && !p.has(j))).max_by_key(|j| (j.stands(), j.end - j.at))?; // nothing left: help another hand
    if j.stands() { return Some(Job { t, from: j.at, since: t, ..*j }) } if j.at == j.from || j.end - j.at < 50_000 || (j.end - j.at) as u128 * j.since.elapsed().as_millis() < 500 * (j.at - j.from) as u128 { return None } let mid = j.at + (j.end - j.at) / 2; let n = Job { n: j.n, at: mid, end: j.end, t, from: mid, since: t }; j.end = mid; Some(n) // one that stands still: the same again, whoever is first. One that needs more than half a second: half of it
}
impl Job {
    fn stands(&self) -> bool { self.t.elapsed().as_millis() > 600 }
    fn rate(&self) -> f32 { (self.at - self.from) as f32 / self.since.elapsed().as_millis().max(1) as f32 }
    fn lame(&self, speed: f32) -> bool { self.stands() || self.since.elapsed().as_millis() > 400 && self.rate() * 3.0 < speed }
}
const KEEP: u64 = 3; // pieces of a film kept behind the player, for a small jump back
impl Live { fn ahead(&self) -> usize { let (mut n, k) = (0, self.parts.partition_point(|p| p.n < self.want)); for p in self.parts.range(k..) { n += p.data.len(); if !p.done { break } } n } // without a gap from the piece the player is at
    fn piece(&mut self, n: u64) -> Option<&mut Part> { let k = self.parts.partition_point(|p| p.n < n); self.parts.get_mut(k).filter(|p| p.n == n) } }
fn hand(id: u64, h: usize) { // one of the connections that fetch
    let mut fails = 0;
    loop {
        let Some(job) = mine(id, |l| { l.jobs[h] = None; let j = pick(l, h); l.jobs[h] = j; j.and_then(|j| Some((j, l.piece(j.n)?.link.clone()))) }) else { return };
        let Some((Job { at, end, .. }, link)) = job else { thread::sleep(Duration::from_millis(15)); continue };
        let r = get(&link, &format!("Range: bytes={at}-{}\r\n", end - 1), &mut |head, d| mine(id, |l| {
            let Some(mut j) = l.jobs[h] else { return false }; let (film, want) = (l.film, l.want); let Some(p) = l.piece(j.n) else { return false }; if film && p.n + KEEP < want { return false } // jumped on
            if head.code == 200 { if at > 0 { return false } j.end = usize::MAX; p.given = usize::MAX; p.back.clear() } else if p.size == 0 { if head.size == 0 { return false } p.size = head.size; p.given = p.given.min(p.size); p.data.reserve_exact(p.size) } // 200 = this server only gives whole pieces
            if p.size > 0 { j.end = j.end.min(p.size) } let k = d.len().min(j.end.saturating_sub(j.at)); let had = p.len(); p.put(j.at, &d[..k]); p.bad = None; j.at += k; j.t = Instant::now();
            let (more, now_) = (j.at == end.min(p.size) || (j.at < j.end && !p.has(&j)), p.len()); l.held += now_ - had; l.got += k as u64; l.jobs[h] = Some(j); more }).unwrap_or(false)); // false = another hand has the rest
        let wait = mine(id, |l| { let Some(j) = l.jobs[h].take() else { return false }; let film = l.film; let Some(p) = l.piece(j.n) else { return false }; let mut dead = false;
            match r { Ok((200, _)) if j.end == usize::MAX => { p.done = true; return false } Ok((206, _)) if j.at >= j.end || p.has(&j) => { if j.at >= j.end { l.speed = if l.speed > 0.0 { l.speed * 0.7 + j.rate() * 0.3 } else { j.rate() } } return false } Ok((206, _)) if p.given == 0 => return false, Ok((416, _)) => return false, Ok((400..=499, _)) if film && p.gone < 3 => { p.gone += 1; p.back.push((j.at, j.end)); dead = true } Ok((400..=499, _)) => p.done = true, // it is shorter than that; the link ran out; gone
                _ => { if j.end == usize::MAX { p.given = 0 } else if j.at < j.end && !p.has(&j) && p.given < usize::MAX && p.given > 0 { p.back.push((j.at, j.end)) } if p.bad.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(20) && !film { p.done = true } } } l.dead |= dead; l.repairs += 1; true });
        match wait { None => return, Some(true) => { fails += 1; thread::sleep(Duration::from_millis((200 * fails).min(2000))) } _ => fails = 0 }
    }
}
fn look(id: u64) { // looks for new pieces: they come every l.long seconds, so mostly when the next one is due
    let mut last = Instant::now(); let mut newest = 0; let mut due = Duration::ZERO;
    loop {
        let Some((long, over, link, n)) = mine(id, |l| (l.long, l.over, l.link.clone(), l.parts.iter().rev().find(|p| !p.link.is_empty()).map_or(0, |p| p.n))) else { return };
        if n > newest { due = if newest > 0 { Duration::from_millis(long * 900) } else { Duration::ZERO }; newest = n; last = Instant::now() }
        if over || last.elapsed() > Duration::from_secs(long * 3 + 12) { return } // nothing new for long: the list ends, and the page asks for a new link
        let nap = Instant::now() + due.saturating_sub(last.elapsed()).max(Duration::from_millis((long * 120).clamp(200, 800))); while Instant::now() < nap { if mine(id, |_| ()).is_none() { return } thread::sleep(Duration::from_millis(50)) }
        match text(&link) { Ok((t, at)) => if let Ok(n) = list(&t, &at) { if n.first + (n.parts.len() as u64) < newest { return } show(id, n, 0) } // the server counts afresh: start over with a new link
            Err(e) if e.to_string().starts_with("code 4") => return, Err(_) => { mine(id, |l| l.repairs += 1); } }
    }
}
fn say(id: u64) -> Option<String> {
    { let (mut g, t) = (now(), Instant::now()); g.retain(|l| l.id >= id); CV.notify_all(); while !g.iter().any(|l| l.id == id && !l.parts.is_empty()) && LAST.load(SeqCst) == id && FAILED.load(SeqCst) < id && t.elapsed() < Duration::from_secs(8) { g = CV.wait_timeout(g, Duration::from_millis(100)).unwrap().0 } }
    on(id, |l| { l.asked = Instant::now(); let first = l.parts.front().map_or(0, |p| p.n); let mut o = format!("#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:{first}\n{}", l.long, if l.film { "#EXT-X-PLAYLIST-TYPE:VOD\n" } else { "" }); for p in &l.parts { o += &format!("{}{id}/{}.ts\n", p.about, p.n) } if l.over { o += "#EXT-X-ENDLIST\n" } o }) }
fn piece(c: &mut TcpStream, id: u64, n: u64) -> io::Result<()> { // a piece, as far as it is there; the rest follows as it comes in
    if on(id, |l| { l.asked = Instant::now(); let there = l.piece(n).is_some(); if there { l.want = if l.film { n } else { l.want.max(n) }; l.busy += 1; let old = l.want.saturating_sub(if l.film { KEEP } else { 2 }); let film = l.film; let mut free = 0; for p in l.parts.iter_mut().take_while(|p| p.n < old).filter(|p| p.given > 0) { free += p.drop(); p.done = !film } l.held -= free } there }) != Some(true) { return c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n") }
    let r = (|| { c.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: video/mp2t\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n")?; let mut at = 0;
        loop { let d = { let (mut g, t) = (now(), Instant::now()); loop { if LAST.load(SeqCst) != id && t.elapsed() > Duration::from_secs(3) { return Ok(()) } let Some(p) = g.iter().find(|l| l.id == id).and_then(|l| l.parts.get(l.parts.partition_point(|p| p.n < n)).filter(|p| p.n == n)) else { return Ok(()) }; if at < p.data.len() { break p.data[at..p.data.len().min(at + (256 << 10))].to_vec() } if p.done { return Ok(()) } g = CV.wait_timeout(g, Duration::from_secs(1)).unwrap().0 } }; c.write_all(&d)?; at += d.len() } })();
    let mut g = now(); if let Some(l) = g.iter_mut().find(|l| l.id == id) { l.busy -= 1; l.asked = Instant::now() } r
}

fn plain(s: &str) -> String { let b = s.as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { match (b[i], b.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(v)) => { o.push(v); i += 3 } (v, _) => { o.push(v); i += 1 } } } String::from_utf8_lossy(&o).into() }
fn serve(mut c: TcpStream) {
    c.set_read_timeout(Some(Duration::from_secs(5))).ok(); c.set_write_timeout(Some(Duration::from_secs(60))).ok(); c.set_nodelay(true).ok(); let (mut d, mut b) = (vec![], [0u8; 4096]);
    while !d.windows(4).any(|w| w == b"\r\n\r\n") { match c.read(&mut b) { Ok(n) if n > 0 && d.len() < 16384 => d.extend(&b[..n]), _ => return } }
    let q = String::from_utf8_lossy(&d); let path = q.split(' ').nth(1).unwrap_or("").to_string(); let u = path.split_once("?u=").map(|p| plain(p.1)).filter(|u| u.starts_with("http://") || u.starts_with("https://"));
    let mut kind = "application/json"; let (code, out) = match (path.split('?').next().unwrap_or(""), u) {
        (p, Some(u)) if p.starts_with("/open") => ("200 OK", format!("{{\"id\":{}}}", open(&u, p[5..].trim_start_matches('/').parse().unwrap_or(0.0)))),
        ("/renew", Some(u)) => { thread::spawn(move || renew(&u)); ("200 OK", "{}".into()) }
        ("/warm", Some(u)) => { if let Some((o, _)) = split(&u) { let o = o.to_string(); thread::spawn(move || Conn::warm(&o, 1)); } ("200 OK", "{}".into()) }
        (p, _) if p.starts_with("/close/") && p[7..] != LAST.load(SeqCst).to_string() => ("200 OK", "{}".into()), // not one opened since
        (p, _) if p.starts_with("/close") => { LAST.fetch_add(1, SeqCst); now().clear(); CV.notify_all(); ("200 OK", "{}".into()) }
        ("/stat", _) => { let g = now(); ("200 OK", g.last().map_or("{\"id\":0}".into(), |l| format!("{{\"id\":{},\"server\":\"{}\",\"open\":{},\"got\":{},\"ahead\":{},\"pieces\":{},\"retries\":{},\"over\":{},\"secs\":{},\"dead\":{},\"mb\":{},\"want\":{}}}", l.id, split(&l.link).map_or("", |s| s.0), l.open, l.got, l.ahead(), l.parts.len(), l.repairs, l.over, l.born.elapsed().as_secs(), l.dead, l.held >> 20, l.want))) }
        (p, _) => { let p = p.trim_start_matches('/'); // <channel>.m3u8 or <channel>/<piece>.ts
            if let Some((id, n)) = p.strip_suffix(".ts").and_then(|p| p.split_once('/')).and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))) { piece(&mut c, id, n).ok(); return }
            match p.strip_suffix(".m3u8").and_then(|i| i.parse().ok()).and_then(say) { Some(l) => { kind = "application/vnd.apple.mpegurl"; ("200 OK", l) } None => ("404 Not Found", String::new()) } } };
    write!(c, "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{out}", out.len()).ok();
}
fn main() {
    let port = std::env::args().nth(1).unwrap_or("8099".into()); let l = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap_or_else(|e| { eprintln!("ktv-live: port {port}: {e}"); std::process::exit(1) });
    for c in l.incoming().flatten() { thread::spawn(move || serve(c)); }
}

#[test] fn puts_parts_together() {
    let all: Vec<u8> = (0..1000u32).map(|i| (i % 251) as u8).collect(); let mut p = Part { size: 1000, ..Default::default() };
    for (a, b) in [(300, 400), (600, 800), (0, 100), (50, 320), (400, 500), (650, 700), (500, 610), (790, 1000)] { assert!(!p.done); p.put(a, &all[a..b]) } assert!(p.done && p.data == all && p.later.is_empty());
}
#[test] fn reads_lists() {
    let m = "#EXTM3U\n#EXT-X-STREAM-INF:AVERAGE-BANDWIDTH=9,BANDWIDTH=100\na/low.m3u8?t=1\n#EXT-X-STREAM-INF:BANDWIDTH=900\n/top.m3u8\n"; assert!(matches!(list(m, "http://h:1/x/index.m3u8?t=2"), Err(u) if u == "http://h:1/top.m3u8"));
    let l = list("#EXTM3U\r\n#EXT-X-TARGETDURATION:6\r\n#EXT-X-MEDIA-SEQUENCE:41\r\n#EXTINF:6.0,\r\n1/2.ts?t=3\r\n#EXTINF:6.0,\r\nhttps://o/3.ts\r\n", "https://h/x/y/mono.m3u8?t=2").ok().unwrap(); assert_eq!((l.first, l.long, l.over), (41, 6, false)); assert_eq!(l.parts, [("#EXTINF:6.0,\n".to_string(), "https://h/x/y/1/2.ts?t=3".to_string()), ("#EXTINF:6.0,\n".to_string(), "https://o/3.ts".to_string())]);
    for x in ["#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"k\"\na.ts\n", "#EXTM3U\n#EXT-X-MAP:URI=\"i.mp4\"\na.m4s\n", "<html>"] { assert!(matches!(list(x, "http://h/"), Err(u) if u.is_empty())) }
    assert_eq!(split("https://h:9"), Some(("https://h:9", "/"))); assert_eq!(plain("a%3A%2fb%"), "a:/b%");
}
