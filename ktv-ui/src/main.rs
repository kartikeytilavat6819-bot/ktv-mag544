// ktv-ui: draws K TV's screens on the box's graphics chip, because the box's browser paints with the processor and can't animate.
// The page (app.js) stays in charge: it POSTs what to show to 127.0.0.1:8097 as JSON. No answer = the page draws itself, as before.
//   POST /  -> what changed; answers {"boot": which run of this program, "shown": the window is on screen}
//   GET /stat -> how evenly the frames come and what they cost      GET /shot -> the screen as a PPM picture (for tests)
// Remote keys never come here: the browser reads them.
mod gpu; mod json; mod pics; mod scene; mod text;
use std::{io::{Read, Write}, net::{TcpListener, TcpStream}, sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, mpsc::{channel, Sender}, Condvar, Mutex}, time::{Duration, Instant, SystemTime}};
pub fn die(why: &str) -> ! { eprintln!("ktv-ui: {why}"); std::process::exit(1) }
struct Inbox { msgs: Vec<json::J>, pics: Vec<(String, Option<pics::Img>)>, shots: Vec<Sender<Vec<u8>>>, stat: Stat }
#[derive(Clone, Copy, Default)] struct Stat { frames: u32, late: u32, worst: f32, cpu: f32, cpu_max: f32, calls: usize, bytes: usize }
static IN: Mutex<Inbox> = Mutex::new(Inbox { msgs: vec![], pics: vec![], shots: vec![], stat: Stat { frames: 0, late: 0, worst: 0., cpu: 0., cpu_max: 0., calls: 0, bytes: 0 } }); static CV: Condvar = Condvar::new(); static SHOWN: AtomicBool = AtomicBool::new(false); static ALIVE: AtomicU32 = AtomicU32::new(0);
#[cfg(unix)] fn uptime() -> f64 { extern "C" { fn clock_gettime(c: i32, t: *mut [std::ffi::c_long; 2]) -> i32; } let mut t = [0; 2]; unsafe { clock_gettime(1, &mut t) }; t[0] as f64 * 1000. + t[1] as f64 / 1e6 }
#[cfg(windows)] fn uptime() -> f64 { 0. }
fn clock(fast: bool) { std::fs::write("/sys/class/mpgpu/min_freq", if fast { "4" } else { "0" }).ok(); } // left alone, the chip speeds up only after the first pictures of a movement are late
fn tell(f: impl FnOnce(&mut Inbox)) { f(&mut IN.lock().unwrap()); CV.notify_one() }

// The browser sends a message in two parts and waits with the second until Linux has confirmed the first, which it likes to do 40 ms late.
#[cfg(unix)] fn quick(c: &TcpStream) { use std::os::linux::net::TcpStreamExt; c.set_quickack(true).ok(); }
#[cfg(windows)] fn quick(_: &TcpStream) {}
fn serve(mut c: TcpStream, boot: u64) {
    c.set_nodelay(true).ok(); c.set_read_timeout(Some(Duration::from_secs(120))).ok(); let (mut d, mut b) = (vec![], [0u8; 16384]);
    loop {
        let e = loop { quick(&c); if let Some(e) = d.windows(4).position(|w| w == b"\r\n\r\n") { break e } if d.len() > 16384 { return } match c.read(&mut b) { Ok(n) if n > 0 => d.extend(&b[..n]), _ => return } };
        let h = String::from_utf8_lossy(&d[..e]).to_ascii_lowercase(); let n = h.lines().find_map(|l| l.strip_prefix("content-length:")).and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0); if n > 4 << 20 { return }
        while d.len() < e + 4 + n { quick(&c); match c.read(&mut b) { Ok(k) if k > 0 => d.extend(&b[..k]), _ => return } }
        let body: Vec<u8> = d.drain(..e + 4 + n).skip(e + 4).collect(); let mut ty = "application/json"; let mut code = "200 OK";
        let out = if h.starts_with("post / ") { match std::str::from_utf8(&body).ok().and_then(json::J::parse) { Some(j) => tell(|i| i.msgs.push(j)), None => code = "400 Bad Request" } format!("{{\"boot\":\"{boot}\",\"shown\":{}}}", SHOWN.load(Relaxed)).into_bytes() }
            else if h.starts_with("get /stat ") { let s = std::mem::take(&mut IN.lock().unwrap().stat); format!("{{\"boot\":\"{boot}\",\"shown\":{},\"frames\":{},\"late\":{},\"worst\":{:.1},\"cpu\":{:.2},\"cpu_max\":{:.1},\"calls\":{},\"pictures\":{}}}", SHOWN.load(Relaxed), s.frames, s.late, s.worst, s.cpu / s.frames.max(1) as f32, s.cpu_max, s.calls, s.bytes).into_bytes() }
            else if h.starts_with("get /shot") { let (t, r) = channel(); tell(|i| i.shots.push(t)); ty = "image/x-portable-pixmap"; let d = r.recv_timeout(Duration::from_secs(5)).unwrap_or_default(); let see = h.starts_with("get /shot?see "); // ?see: below it, how solid each dot is
                let mut o = format!("P6 1920 {} 255\n", if see { 2160 } else { 1080 }).into_bytes(); let rows = || d.chunks_exact(gpu::W as usize * 4).rev(); for p in rows().flat_map(|r| r.chunks_exact(4)) { o.extend(&p[..3]) } if see { for p in rows().flat_map(|r| r.chunks_exact(4)) { o.extend([p[3]; 3]) } } if d.is_empty() { d } else { o } }
            else { code = "404 Not Found"; vec![] };
        if write!(c, "HTTP/1.1 {code}\r\nContent-Type: {ty}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nContent-Length: {}\r\n\r\n", out.len()).and_then(|_| c.write_all(&out)).is_err() { return }
    }
}
fn main() {
    let port = std::env::args().nth(1).unwrap_or("8097".into()); let boot = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let l = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap_or_else(|e| die(&format!("port {port}: {e}"))); let mut g = gpu::Gpu::open(); let mut s = scene::Scene::new(&g);
    clock(false); std::thread::spawn(move || for c in l.incoming().flatten() { std::thread::spawn(move || serve(c, boot)); });
    for _ in 0..2 { std::thread::spawn(|| pics::worker(|k, i| tell(|n| n.pics.push((k, i))))); }
    std::thread::spawn(|| loop { let a = ALIVE.load(Relaxed); std::thread::sleep(Duration::from_secs(10)); if ALIVE.load(Relaxed) == a { eprintln!("ktv-ui: stuck"); std::process::abort() } }); // the loop below turns at least every 2 s; stuck in the graphics driver = systemd starts it afresh
    #[cfg(unix)] unsafe { extern "C" { fn setpriority(which: i32, who: u32, to: i32) -> i32; } setpriority(0, 0, -10); } // only this thread, the one that draws: the browser runs at -5 and held a picture up for 60 ms when it was busy
    let trace = std::env::var("KTV_TRACE").unwrap_or_default(); // 1 = one line per picture, to see where the time goes; 2 = also waits for the graphics chip, to see how long it needs
    let (mut last, mut idle, mut busy) = (Instant::now(), true, true);
    loop {
        ALIVE.fetch_add(1, Relaxed);
        let (msgs, pics, shots) = { let mut i = IN.lock().unwrap(); if !busy { let end = Instant::now() + Duration::from_millis(if g.visible { 250 } else { 2000 }); while i.msgs.is_empty() && i.pics.is_empty() && i.shots.is_empty() && Instant::now() < end { i = CV.wait_timeout(i, end.saturating_duration_since(Instant::now())).unwrap().0 } } (std::mem::take(&mut i.msgs), std::mem::take(&mut i.pics), std::mem::take(&mut i.shots)) };
        g.events(); let new = g.lost() || busy || msgs.iter().any(|m| !matches!(m, json::J::Obj(o) if o.is_empty())) || !pics.is_empty() || !shots.is_empty(); if !new { continue } // {} = the page only asks whether this program is there
        for m in msgs { s.apply(m) } for (k, i) in pics { let f = s.frame; s.pics.came(k, i, f) }
        if s.shown() { g.show(true) }
        if !g.visible { busy = false; for t in shots { t.send(vec![]).ok(); } continue }
        let beats = g.refresh(!idle); let beats = if idle { 1 } else { beats };
        if idle { clock(true); } g.begin(); let t0 = Instant::now(); let gap = t0.duration_since(last).as_secs_f32(); last = t0; let dt = beats.clamp(1, 4) as f32 / 60.; // whole screen refreshes, so the movement is even
        let more = s.pics.upload(&g, s.now, s.frame); s.draw(&mut g, dt); let built = t0.elapsed().as_secs_f32() * 1000.; let calls = g.draw(); let cpu = t0.elapsed().as_secs_f32() * 1000.;
        for t in shots { t.send(g.read()).ok(); }
        if trace == "2" { g.finish(); eprintln!("chip {:.1} {:.1}", uptime(), t0.elapsed().as_secs_f32() * 1000. - built) } g.swap(); if trace == "1" { eprintln!("{beats} {:.1} gap {:.1} build {:.1} draw {:.1} swap {:.1}", uptime() - t0.elapsed().as_secs_f64() * 1000., gap * 1000., built, cpu - built, t0.elapsed().as_secs_f32() * 1000. - cpu) } SHOWN.store(true, Relaxed); 
        busy = more || s.moving || g.stale; if !s.shown() { g.show(false); s.pics.drop_all(&g); SHOWN.store(false, Relaxed); busy = false } // faded out: window and pictures go
        { let mut i = IN.lock().unwrap(); let q = &mut i.stat; q.frames += 1; q.cpu += cpu; q.cpu_max = q.cpu_max.max(cpu); q.calls = calls; q.bytes = s.pics.bytes; if !idle { if beats > 1 { q.late += beats - 1 } q.worst = q.worst.max(gap * 1000.) } } idle = !busy; if idle { clock(false) }
    }
}
