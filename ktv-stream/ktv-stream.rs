// ktv-stream: runs on the box and feeds the player. The provider's film servers lose packets, so one connection is sometimes slower than the film.
// This fetches the file over 4 connections, keeps minutes of it in memory ahead of the player, and replaces a connection that stalls.
// Loopback only, plain http only, no dependencies.  GET /open?u=<link> -> {"id":n}, then play /n.mp4; /renew?u=<link>; /stat; /close/<n>
// It also keeps the posters: /img?u=<link>, and /want?u=<links, one per line> for the ones needed soon.
// "ktv-stream phone" is a second, separate run of it: the phone remote's web server on port 80 (see the end).
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

const CH: u64 = 256 << 10; // the file is handled in pieces of 256 kB
const MB: u64 = (1 << 20) / CH;
const BACK: u64 = 8 * MB; // pieces kept behind the player, for a quick jump back
const MAX: u64 = 96 * MB; // most pieces in memory
const RUN: u64 = 4; // pieces asked for in one go, once the next 2 MB are there or on their way
const WORKERS: usize = 6; // as many connections as a browser uses

struct Chunk { data: Vec<u8>, busy: u8, since: Instant } // busy = connections working on it
struct Sess {
    id: u64, url: String, gen: u64, size: u64, ctype: String, chunks: BTreeMap<u64, Chunk>,
    readers: BTreeMap<u64, (u64, Instant)>, // open player connections -> where they are, since when; the newest has the highest number
    first: Vec<(u64, u64)>, // pieces fetched before anyone plays: the start of the file and its index, so Play is quick
    pos: u64, budget: u64, dead: bool, limit: usize, seen: Instant, born: Instant, got: u64, retries: u32, wait: u64,
    asks: Vec<(u64, u64, u64)>, // the player's first requests: ms after opening, first byte, bytes sent; shows where a slow start comes from
}
static S: Mutex<Option<Sess>> = Mutex::new(None);
static CV: Condvar = Condvar::new();
static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

fn lock() -> MutexGuard<'static, Option<Sess>> { S.lock().unwrap_or_else(|e| e.into_inner()) }
fn next_id() -> u64 { NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }
fn nap(ms: u64) { thread::sleep(Duration::from_millis(ms)) }

impl Sess {
    fn len(&self, i: u64) -> u64 { if self.size == 0 { CH } else { CH.min(self.size.saturating_sub(i * CH)) } }
    fn done(&self, i: u64) -> bool { self.chunks.get(&i).map_or(false, |c| c.data.len() as u64 >= self.len(i)) }
    fn places(&self) -> Vec<u64> { self.readers.values().rev().map(|r| r.0 / CH).collect() } // newest reader first
    fn opening(&self, i: u64) -> bool { self.asks.len() < 3 && self.first.iter().any(|r| i >= r.0 && i < r.1) }
    fn wanted(&self, i: u64) -> bool { self.opening(i) || self.places().iter().any(|&p| i + BACK >= p && i < p + self.budget - BACK) }
    fn ahead(&self) -> u64 { // bytes ready without a gap from where the player is
        let (mut i, mut n) = (self.pos / CH, 0);
        while let Some(c) = self.chunks.get(&i) { n += c.data.len() as u64; if !self.done(i) { break } i += 1 }
        n.saturating_sub(self.pos % CH)
    }
    fn pick(&mut self) -> Option<(u64, u64)> { // the next pieces to fetch (first, how many); what a player needs right now comes first
        if self.dead || (self.size == 0 && self.chunks.values().any(|c| c.busy > 0)) { return None }
        let p = self.places();
        let free = |i: &u64| self.len(*i) > 0 && !self.done(*i) && self.chunks.get(i).map_or(true, |c| c.busy == 0);
        if p.is_empty() { return self.first.iter().flat_map(|r| r.0..r.1).find(free).and_then(|i| self.take(i, i)) }
        // A player that just jumped often jumps again at once: only what it needs now, until it has settled.
        let far = if self.readers.values().next_back().map_or(true, |r| r.1.elapsed() < Duration::from_millis(150)) { 2 } else { self.budget - BACK };
        // The piece the player is at, or gets to next, is still coming in after 0.7 s: race for the rest of it on a second connection.
        let late = |i: &u64| *i < p[0] + 4 && !self.done(*i) && self.chunks.get(i).map_or(false, |c| c.busy == 1 && c.since.elapsed() > Duration::from_millis(700));
        let i = (p[0]..p[0] + 4).find(late).or_else(|| (p[0]..p[0] + far.min(4 * MB)).chain(p[1..].iter().flat_map(|&p| p..p + 4)).chain(p[0]..p[0] + far).find(free))?;
        self.take(i, p[0])
    }
    fn take(&mut self, i: u64, at: u64) -> Option<(u64, u64)> { // marks pieces as being fetched, making room if needed
        let mut n = 0;
        while n < if i < at + 2 * MB { 1 } else { RUN } && self.len(i + n) > 0 && (n == 0 || (self.wanted(i + n) && !self.chunks.contains_key(&(i + n)))) {
            if self.chunks.len() as u64 >= self.budget && !self.chunks.contains_key(&(i + n)) {
                match self.chunks.iter().filter(|(k, c)| c.busy == 0 && !self.wanted(**k)).map(|(k, _)| *k).max_by_key(|k| k.abs_diff(at)) { Some(k) => { self.chunks.remove(&k); } None => break }
            }
            let c = self.chunks.entry(i + n).or_insert_with(|| Chunk { data: Vec::with_capacity(CH as usize), busy: 0, since: Instant::now() });
            c.busy += 1; c.since = Instant::now();
            n += 1;
        }
        if n > 0 { Some((i, n)) } else { None }
    }
}

// Where an MP4 keeps its index: usually behind the picture data, at the very end. The player reads all of it before it shows anything.
fn index(d: &[u8], size: u64) -> Option<(u64, u64)> {
    let mut at = 0u64;
    for _ in 0..8 {
        let b = match d.get(at as usize..at as usize + 16) { Some(b) => b, None => return Some((at, size)).filter(|r| at > 0 && r.0 < r.1) };
        let n = match u32::from_be_bytes(b[..4].try_into().ok()?) as u64 { 0 => return None, 1 => u64::from_be_bytes(b[8..].try_into().ok()?), n => n };
        if !b[4..8].iter().all(|c| c.is_ascii_alphanumeric()) || n < 8 { return None }
        if &b[4..8] == b"moov" { return Some((at, (at + n).min(size))) }
        at = at.checked_add(n)?;
    }
    None
}

// ---------- the provider's side ----------
struct Conn { s: TcpStream, host: String }
enum Bad { Net, Link, Busy, Gone }

fn split(url: &str) -> Option<(String, String)> {
    let r = url.strip_prefix("http://")?;
    let (h, p) = r.split_at(r.find('/').unwrap_or(r.len()));
    Some((h.to_string(), if p.is_empty() { "/".into() } else { p.into() }))
}
fn connect(host: &str) -> Option<TcpStream> {
    let full = if host.contains(':') { host.to_string() } else { format!("{}:80", host) };
    for a in full.to_socket_addrs().ok()? {
        if let Ok(s) = TcpStream::connect_timeout(&a, Duration::from_secs(4)) {
            s.set_read_timeout(Some(Duration::from_secs(4))).ok()?;
            s.set_write_timeout(Some(Duration::from_secs(4))).ok()?;
            s.set_nodelay(true).ok()?;
            return Some(s);
        }
    }
    None
}
fn head(s: &mut TcpStream) -> Option<(String, Vec<u8>)> { // headers, and the start of the body that came with them
    let (mut b, mut t) = (Vec::new(), [0u8; 4096]);
    loop {
        let n = s.read(&mut t).ok().filter(|n| *n > 0)?;
        b.extend_from_slice(&t[..n]);
        if let Some(e) = b.windows(4).position(|w| w == b"\r\n\r\n") {
            return Some((String::from_utf8_lossy(&b[..e]).into_owned(), b[e + 4..].to_vec()));
        }
        if b.len() > 32768 { return None }
    }
}
fn field<'a>(h: &'a str, name: &str) -> Option<&'a str> {
    h.lines().skip(1).filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim())
}
fn request(old: Option<Conn>, host: &str, req: &str) -> Option<(Conn, String, Vec<u8>)> {
    if let Some(mut c) = old.filter(|c| c.host == host) { // the server may have closed an idle connection
        if let Some((h, b)) = c.s.write_all(req.as_bytes()).ok().and_then(|_| head(&mut c.s)) { return Some((c, h, b)) }
    }
    let mut c = Conn { s: connect(host)?, host: host.to_string() };
    c.s.write_all(req.as_bytes()).ok()?;
    let (h, b) = head(&mut c.s)?;
    Some((c, h, b))
}
fn fetch(conn: &mut Option<Conn>, id: u64, i: u64, n: u64) -> Result<(), Bad> {
    let (mut url, from, to) = { let g = lock(); let s = g.as_ref().filter(|s| s.id == id).ok_or(Bad::Gone)?; (s.url.clone(), i * CH + s.chunks.get(&i).ok_or(Bad::Gone)?.data.len() as u64, (i + n - 1) * CH + s.len(i + n - 1)) };
    for _hop in 0..4 {
        let (host, path) = split(&url).ok_or(Bad::Link)?;
        let req = format!("GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: Lavf/58.29.100\r\nAccept: */*\r\nRange: bytes={}-{}\r\nConnection: keep-alive\r\n\r\n", path, host, from, to - 1);
        let (mut c, h, first) = request(conn.take(), &host, &req).ok_or(Bad::Net)?;
        let code = h.split(' ').nth(1).and_then(|x| x.parse().ok()).unwrap_or(0);
        match code {
            206 => {}
            301 | 302 | 303 | 307 | 308 => { url = field(&h, "location").ok_or(Bad::Link)?.to_string(); continue }
            429 | 500..=599 => return Err(Bad::Busy),
            _ => return Err(Bad::Link), // gone or expired; 200 = the server can't send parts
        }
        let total: u64 = field(&h, "content-range").and_then(|r| r.rsplit('/').next()).and_then(|x| x.parse().ok()).ok_or(Bad::Link)?;
        {
            let mut g = lock(); let s = g.as_mut().filter(|s| s.id == id).ok_or(Bad::Gone)?;
            if s.size == 0 { s.size = total; s.ctype = field(&h, "content-type").unwrap_or("application/octet-stream").to_string(); CV.notify_all() }
            if s.size != total { return Err(Bad::Link) } // another file: mixing them would break the picture
        }
        let mut left = to.min(total).saturating_sub(from);
        let (mut buf, mut have, mut pos) = (vec![0u8; 65536], first, from);
        let (mut t, mut n) = (Instant::now(), 0);
        loop {
            have.truncate(left as usize);
            if !have.is_empty() {
                let mut g = lock(); let s = g.as_mut().filter(|s| s.id == id && s.wanted(pos / CH)).ok_or(Bad::Gone)?;
                s.got += have.len() as u64;
                let mut h = &have[..];
                while !h.is_empty() { // put it in its pieces; where two connections race, the other one may have been here already
                    let (i, at) = (pos / CH, (pos % CH) as usize);
                    let (full, k) = (s.len(i) as usize, h.len().min(CH as usize - at));
                    let d = &mut s.chunks.get_mut(&i).ok_or(Bad::Gone)?.data;
                    if d.len() < at { return Err(Bad::Gone) }
                    if d.len() < at + k { let skip = d.len() - at; d.extend_from_slice(&h[skip..k]) } else if d.len() >= full && at + k < full { return Err(Bad::Gone) } // lost the race
                    pos += k as u64; h = &h[k..];
                }
                CV.notify_all();
                left -= have.len() as u64; n += have.len();
            }
            if left == 0 { *conn = Some(c); return Ok(()) }
            if t.elapsed() > Duration::from_secs(4) { if n < 200_000 { return Err(Bad::Net) } t = Instant::now(); n = 0 } // under 0.4 Mbps: a fresh connection does better
            let k = c.s.read(&mut buf).ok().filter(|k| *k > 0).ok_or(Bad::Net)?;
            have = buf[..k].to_vec();
        }
    }
    Err(Bad::Link)
}
fn worker(w: usize) {
    let (mut conn, mut bad) = (None, 0u64);
    loop {
        let (id, gen, i, n) = {
            let mut g = lock();
            loop {
                if let Some(s) = g.as_mut() { if w < s.limit { if let Some((i, n)) = s.pick() { break (s.id, s.gen, i, n) } } }
                let t = if g.is_some() { 100 } else { 2000 };
                g = CV.wait_timeout(g, Duration::from_millis(t)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };
        let r = fetch(&mut conn, id, i, n);
        let mut g = lock();
        if let Some(s) = g.as_mut().filter(|s| s.id == id) {
            for k in i..i + n { if let Some(c) = s.chunks.get_mut(&k) { c.busy = c.busy.saturating_sub(1) } }
            if i == 0 && s.first.len() == 1 { // an index over 24 MB is left to the player
                if let Some((a, b)) = s.chunks.get(&0).and_then(|c| index(&c.data, s.size)).filter(|r| r.1 - r.0 < 24 << 20) { s.first.push((a / CH, b.div_ceil(CH))) }
            }
            match r {
                Ok(()) => bad = 0,
                Err(Bad::Gone) => {}
                Err(e) => {
                    bad += 1; s.retries += 1;
                    if matches!(e, Bad::Link) && s.gen == gen { s.dead = true }
                    if matches!(e, Bad::Busy) && s.limit > 1 { s.limit -= 1 } // the server wants fewer connections
                }
            }
        }
        CV.notify_all(); drop(g);
        if bad > 0 { nap((200 * bad).min(2000)) }
    }
}

// ---------- pictures ----------
// Posters and backgrounds stay on the box: the provider's server is far away and needs about 370 ms for one, this needs 1 or 2.
// A file is named <hash of its address>.<length>, so one cut short by a power cut is noticed at the next start and dropped.
const PIC_OLD: u64 = 30 * 86400; // fetched again after 30 days, in case the provider changed it
struct Pics { dir: String, max: u64, have: HashMap<u64, (u64, u64)>, sum: u64, busy: HashSet<u64>, queue: VecDeque<String>, idle: Vec<Conn> } // have: length, when
static P: Mutex<Option<Pics>> = Mutex::new(None);
static PCV: Condvar = Condvar::new();

fn with<T>(f: impl FnOnce(&mut Pics) -> T) -> Option<T> { P.lock().unwrap_or_else(|e| e.into_inner()).as_mut().map(f) }
fn clock() -> u64 { SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
fn hash(u: &str) -> u64 { u.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) } // FNV-1a: the same in every build
fn load_pics(dir: String, max: u64) {
    let _ = std::fs::create_dir_all(&dir);
    let mut p = Pics { dir, max, have: HashMap::new(), sum: 0, busy: HashSet::new(), queue: VecDeque::new(), idle: Vec::new() };
    for f in std::fs::read_dir(&p.dir).into_iter().flatten().flatten() {
        let (name, m) = (f.file_name().to_string_lossy().into_owned(), f.metadata().ok());
        let at = m.as_ref().and_then(|m| m.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        match name.split_once('.').and_then(|(k, n)| Some((u64::from_str_radix(k, 16).ok()?, n.parse().ok()?))) {
            Some((k, n)) if m.map_or(false, |m| m.len() == n) && !p.have.contains_key(&k) => { p.have.insert(k, (n, at)); p.sum += n }
            _ => { let _ = std::fs::remove_file(f.path()); }
        }
    }
    *P.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
}
fn download(url: &str) -> Option<Vec<u8>> {
    let mut url = url.to_string();
    for _hop in 0..3 {
        let (host, path) = split(&url)?;
        let idle = with(|p| p.idle.iter().position(|c| c.host == host).map(|i| p.idle.swap_remove(i))).flatten();
        let (mut c, h, mut d) = request(idle, &host, &format!("GET {} HTTP/1.1\r\nHost: {}\r\nAccept: image/*\r\nConnection: keep-alive\r\n\r\n", path, host))?;
        let code = h.split(' ').nth(1)?;
        if code.starts_with('3') { url = field(&h, "location")?.to_string(); continue }
        let n = field(&h, "content-length")?.parse::<usize>().ok().filter(|n| code == "200" && *n >= d.len() && *n < 4 << 20)?;
        let at = d.len(); d.resize(n, 0); c.s.read_exact(&mut d[at..]).ok()?;
        with(|p| if p.idle.len() < 8 { p.idle.push(c) }); // the next picture saves the 110 ms of connecting
        return Some(d).filter(|d| [&b"\xff\xd8"[..], b"\x89PNG", b"GIF8", b"RIFF"].iter().any(|m| d.starts_with(m))); // not an error page
    }
    None
}
fn picture(url: &str, read: bool) -> Option<Vec<u8>> { // from the box, else from the server; read = false: only make sure it is here
    let k = hash(url);
    let (file, old) = loop {
        let mut g = P.lock().unwrap_or_else(|e| e.into_inner());
        let p = g.as_mut()?;
        if p.busy.contains(&k) { let _ = PCV.wait_timeout(g, Duration::from_secs(1)); continue } // on its way for somebody else
        let old = p.have.get(&k).copied();
        let file = move |dir: &str, n: u64| format!("{}/{:016x}.{}", dir, k, n);
        let path = old.map(|o| file(&p.dir, o.0));
        if old.map_or(false, |o| clock().saturating_sub(o.1) < PIC_OLD) {
            if !read { return Some(Vec::new()) }
            drop(g);
            if let Some(d) = path.and_then(|f| std::fs::read(f).ok()).filter(|d| Some(d.len() as u64) == old.map(|o| o.0)) { return Some(d) }
            with(|p| if let Some(o) = p.have.remove(&k) { p.sum -= o.0 }); // lost or damaged: fetch it again
            continue;
        }
        p.busy.insert(k);
        break (file, old);
    };
    let new = download(url);
    let dir = with(|p| p.dir.clone())?;
    let saved = new.as_ref().map_or(false, |d| { let t = format!("{}/new-{:x}", dir, k); std::fs::write(&t, d).and_then(|_| std::fs::rename(&t, file(&dir, d.len() as u64))).is_ok() });
    with(|p| {
        p.busy.remove(&k);
        if let (true, Some(d)) = (saved, &new) {
            let n = d.len() as u64;
            if let Some(o) = p.have.insert(k, (n, clock())) { p.sum -= o.0; if o.0 != n { let _ = std::fs::remove_file(file(&dir, o.0)); } }
            p.sum += n;
            if p.sum > p.max { // full: the oldest go
                let mut l: Vec<_> = p.have.iter().map(|(k, v)| (v.1, *k, v.0)).collect();
                l.sort_unstable();
                for (_, k, n) in l { if p.sum <= p.max / 10 * 9 { break } let _ = std::fs::remove_file(format!("{}/{:016x}.{}", dir, k, n)); p.have.remove(&k); p.sum -= n }
            }
        }
    });
    PCV.notify_all();
    new.or_else(|| std::fs::read(file(&dir, old?.0)).ok()) // the server doesn't answer: the old one is better than none
}
fn fetcher() { // gets the pictures of the next rows, so they are here before you scroll to them
    loop {
        let u = {
            let mut g = P.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(u) = g.as_mut().and_then(|p| p.queue.pop_front()) { break u }
                g = PCV.wait_timeout(g, Duration::from_secs(5)).unwrap_or_else(|e| e.into_inner()).0;
            }
        };
        picture(&u, false);
    }
}

// ---------- the player's side ----------
fn send(c: &mut TcpStream, code: &str, ctype: &str, more: &str, body: &[u8]) {
    let top = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\n{}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", code, ctype, more, body.len());
    let _ = c.write_all(&[top.as_bytes(), body].concat());
}
fn reply(c: &mut TcpStream, code: &str, body: &str) { send(c, code, "application/json", "Access-Control-Allow-Origin: *\r\nCache-Control: no-store", body.as_bytes()) }
fn unescape(s: &str) -> String {
    let (b, mut o, mut i) = (s.as_bytes(), Vec::new(), 0);
    while i < b.len() {
        let hex = if b[i] == b'%' { s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()) } else { None };
        if let Some(x) = hex { o.push(x); i += 3 } else { o.push(b[i]); i += 1 }
    }
    String::from_utf8_lossy(&o).into_owned()
}
fn range(h: &str, size: u64) -> Option<(u64, u64)> { // first byte, one past the last
    let r = match field(h, "range").and_then(|r| r.strip_prefix("bytes=")) { Some(r) => r, None => return Some((0, size)) };
    let (a, b) = r.split_once('-')?;
    let (a, b) = if a.is_empty() { (size.saturating_sub(b.trim().parse().ok()?), size) } else { (a.trim().parse().ok()?, b.trim().parse::<u64>().map_or(size, |b| (b + 1).min(size))) };
    if a < b { Some((a, b)) } else { None }
}
fn film(c: &mut TcpStream, h: &str, id: u64) {
    let rid = next_id();
    let t = Instant::now();
    let (size, ctype) = {
        let mut g = lock();
        loop {
            match g.as_mut().filter(|s| s.id == id) {
                None => { drop(g); return reply(c, "404 Not Found", "{}") }
                Some(s) if s.size > 0 => break (s.size, s.ctype.clone()),
                Some(s) if s.dead || t.elapsed() > Duration::from_secs(15) => { drop(g); return reply(c, "502 Bad Gateway", "{}") }
                _ => {}
            }
            g = CV.wait_timeout(g, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
        }
    };
    let (mut pos, end) = match range(h, size) { Some(r) => r, None => return reply(c, "416 Range Not Satisfiable", "{}") };
    let part = field(h, "range").is_some();
    let (first, mut ask) = (pos, usize::MAX);
    if let Some(s) = lock().as_mut().filter(|s| s.id == id && s.asks.len() < 12) { ask = s.asks.len(); s.asks.push((s.born.elapsed().as_millis() as u64, pos, 0)) }
    let mut top = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\nAccept-Ranges: bytes\r\nContent-Length: {}\r\nConnection: close\r\n", if part { "206 Partial Content" } else { "200 OK" }, ctype, end - pos);
    if part { top += &format!("Content-Range: bytes {}-{}/{}\r\n", pos, end - 1, size) }
    if c.write_all((top + "\r\n").as_bytes()).is_err() || h.starts_with("HEAD") { return }
    let mut wait = Instant::now();
    while pos < end {
        let out = {
            let mut g = lock();
            let s = match g.as_mut().filter(|s| s.id == id) { Some(s) => s, None => return };
            let r = s.readers.entry(rid).or_insert((u64::MAX, Instant::now()));
            let moved = r.0 / CH != pos / CH; r.0 = pos;
            if s.readers.keys().next_back() == Some(&rid) { s.pos = pos }
            s.seen = Instant::now();
            if let Some(a) = s.asks.get_mut(ask) { a.2 = pos - first }
            if moved { CV.notify_all() }
            let off = (pos % CH) as usize;
            match s.chunks.get(&(pos / CH)).filter(|k| k.data.len() > off) {
                Some(k) => k.data[off..k.data.len().min(off + 131072).min(off + (end - pos) as usize)].to_vec(),
                None => {
                    let t = Instant::now(); g = CV.wait_timeout(g, Duration::from_millis(500)).unwrap_or_else(|e| e.into_inner()).0;
                    if let Some(s) = g.as_mut().filter(|s| s.id == id && Some(&rid) == s.readers.keys().next_back()) { s.wait += t.elapsed().as_millis() as u64 }
                    Vec::new()
                }
            }
        };
        if out.is_empty() { if wait.elapsed() > Duration::from_secs(90) { break } continue }
        if c.write_all(&out).is_err() { break }
        pos += out.len() as u64; wait = Instant::now();
    }
    if let Some(s) = lock().as_mut().filter(|s| s.id == id) { s.readers.remove(&rid); s.seen = Instant::now() }
}
fn budget(used: u64) -> u64 { // a third of the memory that is free (or already ours), 16 to 96 MB
    let kb: u64 = std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| m.lines().find(|l| l.starts_with("MemAvailable"))?.split_whitespace().nth(1)?.parse().ok()).unwrap_or(1 << 20);
    ((kb / 1024 * MB + used) / 3).clamp(BACK * 2, MAX)
}
fn serve(mut c: TcpStream) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
    let h = match head(&mut c) { Some((h, _)) => h, None => return };
    let path = h.split(' ').nth(1).unwrap_or("").to_string();
    let link = |u: &String| u.starts_with("http://") && !u.contains(|c: char| c.is_control() || c == ' ');
    let u = path.split_once("?u=").map(|(_, u)| unescape(u));
    if path.starts_with("/want?") {
        let l: Vec<String> = u.unwrap_or_default().lines().map(String::from).filter(link).collect();
        with(|p| { for u in l.into_iter().rev() { p.queue.push_front(u) } p.queue.truncate(400) }); // what you look at now comes before older wishes
        PCV.notify_all();
        return reply(&mut c, "200 OK", "{}");
    }
    let u = u.filter(link);
    if path.starts_with("/img?") {
        let u = match u { Some(u) => u, None => return reply(&mut c, "400 Bad Request", "{}") };
        return match picture(&u, true) {
            Some(d) => send(&mut c, "200 OK", "image/jpeg", "Cache-Control: max-age=86400", &d), // the browser looks at the content, not at this type
            None => send(&mut c, "302 Found", "text/plain", &format!("Cache-Control: no-store\r\nLocation: {}", u), b""), // the browser tries it itself
        };
    }
    if let Some(id) = path.trim_start_matches('/').split('.').next().and_then(|x| x.parse().ok()) { return film(&mut c, &h, id) }
    let body = if path.starts_with("/open?") {
        let u = match u { Some(u) => u, None => return reply(&mut c, "400 Bad Request", "{}") };
        let (id, now) = (next_id(), Instant::now());
        *lock() = Some(Sess { id, url: u, gen: 0, size: 0, ctype: String::new(), chunks: BTreeMap::new(), readers: BTreeMap::new(), pos: 0, budget: budget(0), dead: false, limit: WORKERS, seen: now, born: now, got: 0, retries: 0, wait: 0, asks: Vec::new(), first: vec![(0, 2)] });
        CV.notify_all();
        format!("{{\"id\":{}}}", id)
    } else if path.starts_with("/renew?") {
        if let (Some(s), Some(u)) = (lock().as_mut(), u) { s.url = u; s.gen += 1; s.dead = false }
        CV.notify_all();
        "{}".into()
    } else if let Some(id) = path.strip_prefix("/close/") {
        let mut g = lock();
        if g.as_ref().map_or(false, |s| s.id.to_string() == id) { *g = None } // not a film opened since
        "{}".into()
    } else if path == "/stat" {
        match lock().as_ref() {
            Some(s) => format!("{{\"id\":{},\"size\":{},\"ahead\":{},\"got\":{},\"secs\":{},\"retries\":{},\"dead\":{},\"conns\":{},\"mb\":{},\"wait\":{},\"asks\":{:?}}}", s.id, s.size, s.ahead(), s.got, s.born.elapsed().as_secs(), s.retries, s.dead, s.limit, s.chunks.len() as u64 / MB, s.wait, s.asks.iter().map(|a| [a.0, a.1, a.2]).collect::<Vec<_>>()),
            None => "{\"id\":0}".into(),
        }
    } else { return reply(&mut c, "404 Not Found", "{}") };
    reply(&mut c, "200 OK", &body)
}

// ---------- the phone remote: ktv-stream phone [address:port] [page folder] [memory folder] ----------
// Runs on its own as uid 65534 (ktv-phone.service): it is the only part the home network can reach.
//   /  the page (phone.html)     /c?<command>  one command for K TV (app.js phoneCmd)     /wait?<last id>  K TV gets the commands here, at once
//   /s what K TV is showing      /ch  channel list     /trailer  for K TV on the Samsung
static KEYS: Mutex<VecDeque<(String, String)>> = Mutex::new(VecDeque::new()); // id, command; the last 30
static KCV: Condvar = Condvar::new();
static OPEN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn phone(c: &mut TcpStream, home: &str, ram: &str) {
    let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = c.set_write_timeout(Some(Duration::from_secs(5)));
    let h = match head(c) { Some((h, _)) => h, None => return };
    let path = h.split(' ').nth(1).unwrap_or("");
    let no = "Cache-Control: no-store\r\nX-Frame-Options: DENY";
    let mut file = |f: String, ctype: &str, more: &str, none: &[u8]| send(c, "200 OK", ctype, more, &std::fs::read(f).unwrap_or(none.to_vec()));
    if field(&h, "host").map_or(false, |v| v.contains(|c: char| c.is_ascii_alphabetic())) { return send(c, "403 Forbidden", "text/plain", no, b"") } // opened by a name, not by the box's address: not our page
    match path {
        "/" => file(format!("{}/phone.html", home), "text/html; charset=utf-8", no, b""),
        "/icon.png" => file(format!("{}/phone-icon.png", home), "image/png", "Cache-Control: max-age=86400", b""),
        "/s" => file(format!("{}/state.json", ram), "application/json", no, b"{}"),
        "/ch" => file(format!("{}/ch.json", ram), "application/json", no, b"[]"),
        "/trailer" => {
            let f = "/mnt/Userfs/data/glasshome-trailer";
            let new = std::fs::metadata(f).ok().and_then(|m| m.modified().ok()?.elapsed().ok()).map_or(false, |t| t.as_secs() < 60);
            file(if new { f.into() } else { String::new() }, "text/plain", no, b"")
        }
        _ if path.starts_with("/c?") => {
            if field(&h, "x-ktv").is_none() { return send(c, "403 Forbidden", "text/plain", no, b"") } // only our own page can send this: other websites can't press buttons
            let k: String = path[3..].chars().filter(|c| c.is_ascii_alphanumeric() || "%._~*-".contains(*c)).take(400).collect(); // stays url-encoded; a Telugu or Hindi letter takes 9
            if !k.is_empty() {
                let mut q = KEYS.lock().unwrap_or_else(|e| e.into_inner());
                q.push_back((format!("{}-{}", clock(), next_id()), k));
                while q.len() > 30 { q.pop_front(); }
                KCV.notify_all();
            }
            send(c, "204 No Content", "text/plain", no, b"")
        }
        _ if path.starts_with("/wait") && c.peer_addr().map_or(false, |a| a.ip().is_loopback()) => {
            let last = path.strip_prefix("/wait?"); // without an id: what is there now, without waiting
            let mut q = KEYS.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(last) = last { q = KCV.wait_timeout_while(q, Duration::from_secs(6), |q| q.back().map_or(true, |k| k.0 == last)).unwrap_or_else(|e| e.into_inner()).0 }
            let l: String = q.iter().map(|k| format!("{} {}\n", k.0, k.1)).collect();
            drop(q);
            send(c, "200 OK", "text/plain", "Access-Control-Allow-Origin: *\r\nCache-Control: no-store", l.as_bytes())
        }
        _ => send(c, "404 Not Found", "text/plain", no, b"Not found\n"),
    }
}
fn main() {
    let arg = |n: usize, or: &str| std::env::args().nth(n).unwrap_or(or.into());
    if arg(1, "") == "phone" {
        let l = TcpListener::bind(arg(2, "0.0.0.0:80")).expect("port in use");
        let (home, ram): (&'static str, &'static str) = (arg(3, "/mnt/Userfs/home").leak(), arg(4, "/ram/ktv").leak());
        for mut c in l.incoming().flatten() {
            if OPEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) < 32 { thread::spawn(move || { let _ = c.set_nodelay(true); phone(&mut c, home, ram); OPEN.fetch_sub(1, std::sync::atomic::Ordering::SeqCst) }); }
            else { OPEN.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); } // too many at once: closed unanswered
        }
        return;
    }
    let l = TcpListener::bind(format!("127.0.0.1:{}", arg(1, "8098"))).expect("port in use");
    load_pics(arg(2, "/mnt/Userfs/pictures"), arg(3, "").parse().unwrap_or(200 << 20)); // 200 MB: about 8,000 posters
    for _ in 0..4 { thread::spawn(fetcher); }
    for w in 0..WORKERS { thread::spawn(move || worker(w)); }
    thread::spawn(|| loop { // give memory back when the box needs it, or when nobody has been watching for 10 minutes
        nap(5000);
        let mut g = lock();
        if g.as_ref().map_or(false, |s| s.readers.is_empty() && s.seen.elapsed() > Duration::from_secs(600)) { *g = None }
        if let Some(s) = g.as_mut() {
            s.budget = budget(s.chunks.len() as u64);
            let far: Vec<u64> = s.chunks.iter().filter(|(k, c)| c.busy == 0 && !s.wanted(**k)).map(|(k, _)| *k).collect();
            for k in far { if s.chunks.len() as u64 > s.budget { s.chunks.remove(&k); } }
        }
    });
    for c in l.incoming().flatten() { let _ = c.set_nodelay(true); thread::spawn(move || serve(c)); }
}
