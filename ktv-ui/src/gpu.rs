// The layer between K TV and the graphics chip: opens a window, sends pictures to the chip once, then every frame only a short list of
// rectangles (a few kB). Shapes, round corners, borders and shadows are worked out by the chip itself. OpenGL ES 2, loaded while running.
#[cfg(unix)] use std::ffi::c_int;
use std::ffi::{c_char, c_void, CString};
type P = *mut c_void;
pub const W: f32 = 1920.; pub const H: f32 = 1080.;

#[cfg(unix)] extern "C" { fn dlopen(n: *const c_char, f: c_int) -> P; fn dlsym(h: P, n: *const c_char) -> P; }
#[cfg(windows)] #[link(name = "kernel32")] extern "system" { fn LoadLibraryA(n: *const c_char) -> P; fn GetProcAddress(h: P, n: *const c_char) -> P; }
struct Lib(P);
impl Lib {
    fn open(n: &str) -> Lib { let c = CString::new(n).unwrap(); #[cfg(unix)] let h = unsafe { dlopen(c.as_ptr(), 2) }; #[cfg(windows)] let h = unsafe { LoadLibraryA(c.as_ptr()) }; if h.is_null() { crate::die(&format!("can't load {n}")) } Lib(h) }
    fn get(&self, n: &str) -> P { let c = CString::new(n).unwrap(); #[cfg(unix)] let f = unsafe { dlsym(self.0, c.as_ptr()) }; #[cfg(windows)] let f = unsafe { GetProcAddress(self.0, c.as_ptr()) }; if f.is_null() { crate::die(&format!("no {n}")) } f }
}
macro_rules! api { ($t:ident { $($f:ident($($a:ty),*) $(-> $r:ty)?;)* }) => {
    #[allow(non_snake_case)] struct $t { $($f: unsafe extern "C" fn($($a),*) $(-> $r)?),* }
    impl $t { fn load(l: &Lib) -> $t { $t { $($f: unsafe { std::mem::transmute::<P, unsafe extern "C" fn($($a),*) $(-> $r)?>(l.get(stringify!($f))) }),* } } }
} }
api!(Egl {
    eglGetDisplay(P) -> P; eglInitialize(P, *mut i32, *mut i32) -> u32; eglBindAPI(u32) -> u32; eglChooseConfig(P, *const i32, *mut P, i32, *mut i32) -> u32;
    eglCreateContext(P, P, P, *const i32) -> P; eglCreatePbufferSurface(P, P, *const i32) -> P; eglMakeCurrent(P, P, P, P) -> u32; eglGetError() -> i32;
    eglSwapBuffers(P, P) -> u32; eglDestroySurface(P, P) -> u32; eglSwapInterval(P, i32) -> u32; eglCreateWindowSurface(P, P, P, *const i32) -> P; eglGetProcAddress(*const c_char) -> P;
});
api!(Gl {
    glCreateShader(u32) -> u32; glShaderSource(u32, i32, *const *const c_char, *const i32); glCompileShader(u32); glGetShaderiv(u32, u32, *mut i32); glGetShaderInfoLog(u32, i32, *mut i32, *mut c_char);
    glCreateProgram() -> u32; glAttachShader(u32, u32); glBindAttribLocation(u32, u32, *const c_char); glLinkProgram(u32); glGetProgramiv(u32, u32, *mut i32); glUseProgram(u32); glGetProgramInfoLog(u32, i32, *mut i32, *mut c_char);
    glGenBuffers(i32, *mut u32); glBindBuffer(u32, u32); glBufferData(u32, isize, P, u32); glEnableVertexAttribArray(u32); glVertexAttribPointer(u32, i32, u32, u8, i32, P);
    glGenTextures(i32, *mut u32); glBindTexture(u32, u32); glTexParameteri(u32, u32, i32); glTexImage2D(u32, i32, i32, i32, i32, i32, u32, u32, P); glTexSubImage2D(u32, i32, i32, i32, i32, i32, u32, u32, P);
    glDeleteTextures(i32, *const u32); glPixelStorei(u32, i32); glDrawElements(u32, i32, u32, P); glEnable(u32); glDisable(u32); glBlendFunc(u32, u32); glClearColor(f32, f32, f32, f32); glClear(u32);
    glViewport(i32, i32, i32, i32); glReadPixels(i32, i32, i32, i32, u32, u32, P); glGetString(u32) -> *const c_char;
    glGenFramebuffers(i32, *mut u32); glBindFramebuffer(u32, u32); glFramebufferTexture2D(u32, u32, u32, u32, i32); glCheckFramebufferStatus(u32) -> u32; glGetUniformLocation(u32, *const c_char) -> i32;
    glUniform1fv(i32, i32, *const f32); glUniform4fv(i32, i32, *const f32); glScissor(i32, i32, i32, i32); glFinish();
});

// ---------- the window: a second one on the box's screen, above the browser's ----------
#[cfg(unix)]
mod win {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static COMPOSITOR: AtomicU32 = AtomicU32::new(0); static SHELL: AtomicU32 = AtomicU32::new(0);
    type Marshal = unsafe extern "C" fn(P, u32, ...); type Make = unsafe extern "C" fn(P, u32, P, ...) -> P; type MakeV = unsafe extern "C" fn(P, u32, P, u32, ...) -> P;
    api!(Wl { wl_display_connect(*const c_char) -> P; wl_display_roundtrip(P) -> i32; wl_display_dispatch(P) -> i32; wl_display_dispatch_pending(P) -> i32; wl_display_flush(P) -> i32; wl_display_get_fd(P) -> i32; wl_proxy_add_listener(P, P, P) -> i32; wl_proxy_destroy(P); });
    #[repr(C)] struct PollFd { fd: i32, ev: i16, re: i16 }
    extern "C" { fn poll(f: *mut PollFd, n: std::ffi::c_ulong, ms: i32) -> i32; }
    unsafe extern "C" fn global(_: P, _: P, name: u32, iface: *const c_char, _: u32) { match std::ffi::CStr::from_ptr(iface).to_bytes() { b"wl_compositor" => COMPOSITOR.store(name, Relaxed), b"wl_shell" => SHELL.store(name, Relaxed), _ => {} } }
    unsafe extern "C" fn gone(_: P, _: P, _: u32) {}
    unsafe extern "C" fn ping(pong: P, s: P, serial: u32) { let f: Marshal = std::mem::transmute(pong); f(s, 0, serial) }
    unsafe extern "C" fn configure(_: P, _: P, _: u32, _: i32, _: i32) {}
    unsafe extern "C" fn done(_: P, _: P) {}
    static REG: [unsafe extern "C" fn(); 2] = unsafe { [std::mem::transmute(global as unsafe extern "C" fn(P, P, u32, *const c_char, u32)), std::mem::transmute(gone as unsafe extern "C" fn(P, P, u32))] };
    static SURF: [unsafe extern "C" fn(); 3] = unsafe { [std::mem::transmute(ping as unsafe extern "C" fn(P, P, u32)), std::mem::transmute(configure as unsafe extern "C" fn(P, P, u32, i32, i32)), std::mem::transmute(done as unsafe extern "C" fn(P, P))] };
    pub struct Win { w: Wl, pub display: P, comp: P, shell: P, surf: P, shsurf: P, pub native: P, marshal: Marshal, make: Make, egl_make: unsafe extern "C" fn(P, i32, i32) -> P, egl_free: unsafe extern "C" fn(P) }
    impl Win {
        pub fn open(gl: &Lib) -> Win { unsafe {
            let l = Lib::open("libwayland-client.so.0"); let w = Wl::load(&l); let (marshal, make, makev): (Marshal, Make, MakeV) = (std::mem::transmute(l.get("wl_proxy_marshal")), std::mem::transmute(l.get("wl_proxy_marshal_constructor")), std::mem::transmute(l.get("wl_proxy_marshal_constructor_versioned")));
            let display = (w.wl_display_connect)(std::ptr::null()); if display.is_null() { crate::die("no window system") }
            let reg = make(display, 1, l.get("wl_registry_interface"), std::ptr::null::<c_void>()); (w.wl_proxy_add_listener)(reg, REG.as_ptr() as P, std::ptr::null_mut()); (w.wl_display_roundtrip)(display);
            let bind = |id: &AtomicU32, i: &str| { let f = l.get(i); let n = id.load(Relaxed); if n == 0 { crate::die(&format!("the window system has no {i}")) } makev(reg, 0, f, 1, n, *(f as *const *const c_char), 1u32, std::ptr::null::<c_void>()) };
            let (comp, shell) = (bind(&COMPOSITOR, "wl_compositor_interface"), bind(&SHELL, "wl_shell_interface")); IFACE = [l.get("wl_surface_interface"), l.get("wl_shell_surface_interface")];
            Win { w, display, comp, shell, surf: std::ptr::null_mut(), shsurf: std::ptr::null_mut(), native: std::ptr::null_mut(), marshal, make, egl_make: std::mem::transmute(gl.get("wl_egl_window_create")), egl_free: std::mem::transmute(gl.get("wl_egl_window_destroy")) }
        } }
        pub fn show(&mut self) { unsafe {
            self.surf = (self.make)(self.comp, 0, IFACE[0], std::ptr::null::<c_void>()); self.shsurf = (self.make)(self.shell, 0, IFACE[1], std::ptr::null::<c_void>(), self.surf);
            (self.w.wl_proxy_add_listener)(self.shsurf, SURF.as_ptr() as P, self.marshal as P); (self.marshal)(self.shsurf, 3); self.native = (self.egl_make)(self.surf, W as i32, H as i32);
        } }
        pub fn hide(&mut self) { unsafe { (self.egl_free)(self.native); (self.w.wl_proxy_destroy)(self.shsurf); (self.marshal)(self.surf, 0); (self.w.wl_proxy_destroy)(self.surf); (self.w.wl_display_flush)(self.display); self.native = std::ptr::null_mut() } }
        pub fn events(&self) { unsafe { // answers the window system's "are you there"
            (self.w.wl_display_dispatch_pending)(self.display); (self.w.wl_display_flush)(self.display); let mut f = PollFd { fd: (self.w.wl_display_get_fd)(self.display), ev: 1, re: 0 };
            if poll(&mut f, 1, 0) > 0 && (f.re & 0x18 != 0 || (self.w.wl_display_dispatch)(self.display) < 0) { crate::die("the window system went away") } // started again by systemd
        } }
    }
    static mut IFACE: [P; 2] = [std::ptr::null_mut(); 2];
}

// ---------- the short way to the screen: our own pictures on the display's second layer, sent out by ktv-lane inside the window system ----------
#[cfg(unix)]
mod lane {
    use super::*; use std::{os::fd::AsRawFd, sync::atomic::Ordering::*};
    #[path = "../../../../ktv-lane/src/shared.rs"] mod shared; use shared::{Prop, FILE, FUTEX, MAGIC, SIZE};
    extern "C" { fn ioctl(fd: i32, req: std::ffi::c_ulong, ...) -> i32; fn open(p: *const c_char, f: i32, ...) -> i32; fn mmap(a: P, n: usize, p: i32, f: i32, fd: i32, o: std::ffi::c_long) -> P; fn close(f: i32) -> i32; fn syscall(n: std::ffi::c_long, ...) -> std::ffi::c_long; }
    unsafe fn call<T>(f: &std::fs::File, n: u32, d: &mut T) -> bool { ioctl(f.as_raw_fd(), (0xC000_6400 | n | (std::mem::size_of::<T>() as u32) << 16) as std::ffi::c_ulong, d as *mut T) == 0 }
    #[repr(C)] #[derive(Default)] struct Planes { list: u64, n: u32 }
    #[repr(C)] #[derive(Default)] struct Plane { id: u32, crtc: u32, fb: u32, crtcs: u32, gamma: u32, n: u32, formats: u64 }
    #[repr(C)] #[derive(Default)] struct Of { ids: u64, vals: u64, n: u32, obj: u32, kind: u32 }
    #[repr(C)] #[derive(Default)] struct About { vals: u64, enums: u64, id: u32, flags: u32, name: [u8; 32], nv: u32, ne: u32 }
    #[repr(C)] #[derive(Default)] struct Dumb { h: u32, w: u32, bpp: u32, flags: u32, handle: u32, pitch: u32, size: u64 }
    #[repr(C)] #[derive(Default)] struct Share { handle: u32, flags: u32, fd: i32 }
    #[repr(C)] #[derive(Default)] struct Fb { id: u32, w: u32, h: u32, format: u32, flags: u32, handles: [u32; 4], pitches: [u32; 4], offsets: [u32; 4], mods: [u64; 4] }
    #[derive(Default)] pub struct Lane { m: Option<&'static shared::Lane>, card: Option<std::fs::File>, fbos: Vec<u32>, fbs: Vec<u32>, at: usize, seen: (u32, u32), no: bool }
    fn props(f: &std::fs::File, plane: u32) -> Vec<(String, u32, u64)> { unsafe {
        let (mut ids, mut vals) = ([0u32; 64], [0u64; 64]); let mut o = Of { ids: ids.as_mut_ptr() as usize as u64, vals: vals.as_mut_ptr() as usize as u64, n: 64, obj: plane, kind: 0xEEEE_EEEE }; if !call(f, 0xB9, &mut o) { return vec![] }
        (0..o.n.min(64) as usize).map(|i| { let mut a = About { id: ids[i], ..Default::default() }; call(f, 0xAA, &mut a); (String::from_utf8_lossy(&a.name).trim_end_matches('\0').into(), ids[i], vals[i]) }).collect()
    } }
    impl Lane {
        // Everything that can refuse is asked here; then the caller takes an ordinary window.
        pub unsafe fn open(&mut self, gl: &Gl, egl: &Egl, dpy: P) -> bool {
            if self.no { return false }
            if self.m.is_none() { let fd = open(FILE.as_ptr(), 0o2000002); if fd < 0 { return false } let m = mmap(std::ptr::null_mut(), SIZE, 3, 1, fd, 0); close(fd); if m as usize == usize::MAX { return false } self.m = Some(&*(m as *const shared::Lane)) }
            let m = self.m.unwrap(); let a = m.alive.load(Relaxed); std::thread::sleep(std::time::Duration::from_millis(if self.fbs.is_empty() { 60 } else { 20 })); if m.magic.load(Acquire) != MAGIC || m.alive.load(Relaxed) == a { eprintln!("ktv-ui: ktv-lane is not there"); return false } // a file left over, nobody there
            if self.fbs.is_empty() && !self.make(gl, egl, dpy) { eprintln!("ktv-ui: no pictures for the short way"); self.no = true; return false }
            self.plan()
        }
        unsafe fn make(&mut self, gl: &Gl, egl: &Egl, dpy: P) -> bool {
            let Ok(card) = std::fs::OpenOptions::new().read(true).write(true).open("/dev/dri/card0") else { return false }; ioctl(card.as_raw_fd(), 0x641F, 0);
            for what in [2u64, 3] { ioctl(card.as_raw_fd(), 0x4010_640D, [what, 1].as_mut_ptr()); } // show me every layer, and everything that can be set on it
            let f = |n: &str| { let c = CString::new(n).unwrap(); (egl.eglGetProcAddress)(c.as_ptr()) }; let (image, into) = (f("eglCreateImageKHR"), f("glEGLImageTargetTexture2DOES")); if image.is_null() || into.is_null() { return false }
            let image: unsafe extern "C" fn(P, P, u32, P, *const i32) -> P = std::mem::transmute(image); let into: unsafe extern "C" fn(u32, P) = std::mem::transmute(into);
            for _ in 0..3 {
                let mut d = Dumb { h: H as u32, w: W as u32, bpp: 32, ..Default::default() }; if !call(&card, 0xB2, &mut d) { return false } let mut s = Share { handle: d.handle, flags: 0o2000002, fd: 0 }; if !call(&card, 0x2D, &mut s) { return false }
                let mut b = Fb { w: d.w, h: d.h, format: 0x3432_5241, ..Default::default() }; b.handles[0] = d.handle; b.pitches[0] = d.pitch; if !call(&card, 0xB8, &mut b) { return false }
                let i = image(dpy, std::ptr::null_mut(), 0x3270, std::ptr::null_mut(), [0x3057, d.w as i32, 0x3056, d.h as i32, 0x3271, 0x3432_5241, 0x3272, s.fd, 0x3273, 0, 0x3274, d.pitch as i32, 0x3038].as_ptr()); close(s.fd); if i.is_null() { return false }
                let (mut t, mut o) = (0, 0); (gl.glGenTextures)(1, &mut t); (gl.glBindTexture)(0x0DE1, t); for (k, v) in [(0x2800, 0x2601), (0x2801, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] { (gl.glTexParameteri)(0x0DE1, k, v) } into(0x0DE1, i);
                (gl.glGenFramebuffers)(1, &mut o); (gl.glBindFramebuffer)(0x8D40, o); (gl.glFramebufferTexture2D)(0x8D40, 0x8CE0, 0x0DE1, t, 0); if (gl.glCheckFramebufferStatus)(0x8D40) != 0x8CD5 { return false } self.fbos.push(o); self.fbs.push(b.id);
            } self.card = Some(card); true
        }
        unsafe fn plan(&mut self) -> bool { // where our layer goes: the free one, exactly where the window system's own picture is, above it
            let (Some(card), Some(m)) = (&self.card, self.m) else { return false }; self.seen = (m.lost.load(Acquire), m.failed.load(Acquire));
            let mut l = [0u32; 32]; let mut r = Planes { list: l.as_mut_ptr() as usize as u64, n: 32 }; if !call(card, 0xB5, &mut r) { eprintln!("ktv-ui: no list of layers"); return false } let (mut own, mut free) = (None, None);
            for &id in &l[..r.n.min(32) as usize] {
                let mut fm = [0u32; 64]; let mut p = Plane { id, n: 64, formats: fm.as_mut_ptr() as usize as u64, ..Default::default() }; if !call(card, 0xB6, &mut p) || !fm.contains(&0x3432_5241) { continue }
                let ps = props(card, id); let get = |n: &str| ps.iter().find(|p| p.0 == n).map(|p| (p.1, p.2)); let first = get("type").is_some_and(|t| t.1 == 1);
                if first && p.fb != 0 { own = Some((p.crtc, ["CRTC_X", "CRTC_Y", "CRTC_W", "CRTC_H"].map(|n| get(n).map_or(0, |v| v.1)))) } else if !first && free.is_none() && (p.fb == 0 || self.fbs.contains(&p.fb)) { free = Some((id, ps.clone())) }
            }
            let (Some((crtc, to)), Some((id, ps))) = (own, free) else { eprintln!("ktv-ui: no free layer {own:?} {}", l[0]); return false }; if to[2] == 0 || to[3] == 0 { eprintln!("ktv-ui: no size {to:?}"); return false }
            let get = |n: &str| ps.iter().find(|p| p.0 == n).map_or(0, |p| p.1); let w = m as *const shared::Lane as *mut shared::Lane; // ktv-lane reads a list only after the wish that names it
            for n in 1..5 { let on = n < 4; let mut o = [Prop::default(); 16]; let mut k = 0; let mut put = |name: &str, val: u64| { let i = get(name); if i != 0 { o[k] = Prop { obj: id, id: i, val }; k += 1 } };
                put("FB_ID", if on { self.fbs[n - 1] as u64 } else { 0 }); put("CRTC_ID", if on { crtc as u64 } else { 0 });
                if on { put("IN_FENCE_FD", u64::MAX); for (n, v) in ["CRTC_X", "CRTC_Y", "CRTC_W", "CRTC_H"].iter().zip(to) { put(n, v) } for (n, v) in [("SRC_X", 0), ("SRC_Y", 0), ("SRC_W", (W as u64) << 16), ("SRC_H", (H as u64) << 16), ("zpos", 100)] { put(n, v) } }
                std::ptr::write_volatile(&mut (*w).lists[n], o) }
            true
        }
        fn tell(&self, list: u32) { let m = self.m.unwrap(); let w = (m.want.load(Relaxed) & !7).wrapping_add(8) | list; m.want.store(w, Release); m.drawing.store(0, Release); unsafe { syscall(FUTEX, &m.want as *const _, 1 as std::ffi::c_long, 1 as std::ffi::c_long, 0 as std::ffi::c_long, 0 as std::ffi::c_long, 0 as std::ffi::c_long); } }
        pub fn next(&self) -> u32 { self.fbos[self.at] }
        pub fn begin(&self, film: bool) { let m = self.m.unwrap(); m.wait.store(if film { 9_000 } else { 12_800 }, Relaxed); m.drawing.store(1, Release) } // the driver takes nothing in the last 3 of the 16.7 ms; the film's own pictures travel with ours and get more room
        pub fn send(&mut self) -> u32 { self.tell(self.at as u32 + 1); self.at = (self.at + 1) % 3; self.fbos[self.at] } // the picture is finished: out with it
        pub fn off(&self) { self.tell(4) }
        pub fn lost(&mut self) -> u32 { let m = self.m.unwrap(); let now = (m.lost.load(Acquire), m.failed.load(Acquire)); if now == self.seen { 0 } else if now.1 != self.seen.1 { self.no = true; 2 } else { if unsafe { self.plan() } { 1 } else { self.seen.0 = now.0.wrapping_sub(1); 0 } } } // no display yet: asks again
    }
}

#[derive(Clone, Copy, PartialEq)] pub struct C(pub f32, pub f32, pub f32, pub f32); // red, green, blue, how solid
pub const INK: C = C(11. / 255., 11. / 255., 13. / 255., 1.);
pub fn rgb(h: u32) -> C { C((h >> 16) as f32 / 255., (h >> 8 & 255) as f32 / 255., (h & 255) as f32 / 255., 1.) }
pub fn white(a: f32) -> C { C(1., 1., 1., a) }
impl C { pub fn a(self, a: f32) -> C { C(self.0, self.1, self.2, self.3 * a) } pub fn to(self, o: C, t: f32) -> C { C(self.0 + (o.0 - self.0) * t, self.1 + (o.1 - self.1) * t, self.2 + (o.2 - self.2) * t, self.3 + (o.3 - self.3) * t) } }

#[repr(C)] #[derive(Clone, Copy)] struct V { p: [f32; 2], t: [f32; 2], c: [u8; 4], r: [f32; 4], q: [f32; 2] }
#[derive(Clone, Copy, PartialEq)] pub enum K { Shape, Pic, Full, Glyph, Hole, Glass, Plate, Slab, Look, Clear } // Full = a whole-screen picture, no blending; Clear = a panel over a film; Hole = cuts a shape out, the video below shows; Plate = the corners and outermost dots of a small piece of glass; Slab = the rest of a piece of glass, everything worked out per corner of the quad; Look = the middle of the focus
struct Run { k: K, tex: u32, n: usize, layer: u8 } // layer: see Gpu; + 4 = over a film, so a page fading away below needs no new copies
// Liquid glass: a clear shape that bends what is behind it at its rim, splits the light a little there and catches a light. It appears by bending
// more and more, not by fading. Up to 8 shapes in one piece melt together when they come near. The optics are the usual ones (distance field, squircle rim,
// smooth minimum); compare github.com/lzq20121022-tech/the-best-liquid-glass and iyinchao/liquid-glass-studio, both MIT.
#[derive(Clone)] pub struct Glass { pub at: Vec<([f32; 4], f32)>, pub melt: f32, pub rim: f32, pub bend: f32, pub zoom: f32, pub tint: C, pub shine: f32, pub ring: f32, pub there: f32, pub light: f32, pub hollow: bool, pub drop: bool }
impl Glass {
    pub fn panel(there: f32) -> Glass { Glass { at: vec![], melt: 8., rim: 28., bend: 66., zoom: 1., tint: white(0.05), shine: 0.95, ring: 0.2, there, light: -0.55, hollow: false, drop: false } } // frosted: bars, buttons, panels
    pub fn drop(there: f32) -> Glass { Glass { at: vec![], melt: 1., rim: 22., bend: 37., zoom: 1., tint: white(0.), shine: 1., ring: 0.42, there, light: -0.55, hollow: false, drop: true } } // clear: the focus
    pub fn add(mut self, x: f32, y: f32, w: f32, h: f32, r: f32) -> Glass { self.at.push(([x, y, w, h], r)); self }
}
#[derive(Clone, Copy)] struct T { x: f32, y: f32, s: f32, a: f32 }
pub struct Gpu {
    gl: Gl, egl: Egl, dpy: P, cfg: P, ctx: P, idle: P, surf: P, #[cfg(unix)] win: win::Win, #[cfg(unix)] lane: lane::Lane, out: u32, flip: f32, flip_at: [i32; 14], #[cfg(unix)] beat: (Option<std::fs::File>, u32), pub visible: bool,
    prog: [u32; 14], fade_at: [i32; 14], cells: Option<[f32; 4]>, v: Vec<V>, runs: Vec<Run>, t: T, stack: Vec<T>, glass: Vec<Glass>, small: [(u32, u32); 3], at: [[i32; 7]; 8], old: (u64, [f32; 4]),
    pub film: bool, pub fade: f32, // film = what is drawn now lies over a film; fade = how solid a page is (0 = none, the film shows)
    pub stale: bool, // the blurred copy is one picture behind: draw once more
    pub layer: u8, // 0 = what lies behind the glass, 1 = panels and what is on them, 2 = the focus drop and what is on it
}
const VS: &str = "attribute vec2 p,t,q;attribute vec4 c,r;uniform float d,f;varying vec2 vt;varying vec4 vc;varying highp vec4 vr;varying highp vec2 vq;void main(){gl_Position=vec4(p.x/960.-1.,(1.-p.y/540.)*f,0.,1.);vt=t;vc=c*d;vr=r;vq=q;}";
const SDF: &str = "varying highp vec4 vr;varying highp vec2 vq;float sd(){highp vec2 h=abs(vr.xy)-vr.zw+vq.x;vec2 d=h;return min(max(d.x,d.y),0.)+length(max(d,0.))-vq.x;}";
const SMALL: [(i32, i32); 3] = [(960, 540), (480, 270), (240, 135)]; // copies of the picture for the glass: half size, then two smaller ones to blur it
const GLASS: &str = "uniform sampler2D u;uniform highp vec4 b[N];uniform highp float x[N];uniform highp vec4 o;uniform vec4 z,y,e;varying highp vec2 vq;
#if N>1
#define M highp
#else
#define M mediump
#endif
M vec3 sg(highp vec2 p,highp vec4 b,M float r){highp vec2 q=p-b.xy,j=abs(q)-b.zw+r;M vec2 s=vec2(q.x<0.?-1.:1.,q.y<0.?-1.:1.),d=j,m=max(d,0.);M float l=length(m);return l>0.?vec3(l-r,s*m/l):vec3(max(d.x,d.y)-r,d.x>d.y?vec2(s.x,0.):vec2(0.,s.y));}
vec4 at(highp vec2 p){return texture2D(u,vec2(p.x/1920.,1.-p.y/1080.));}
void main(){M vec3 f=sg(vq,b[0],x[0]);
#if N>1
for(int i=1;i<N;i++){if(x[i]>0.){highp vec3 g=sg(vq,b[i],x[i]);highp float h=clamp(.5+.5*(g.x-f.x)/o.x,0.,1.);f=mix(g,f,h)-vec3(o.x*h*(1.-h),0.,0.);}}
#endif
float a=clamp(.5-f.x,0.,1.);M float w=clamp(1.+f.x/o.y,0.,1.);M vec2 k=f.yz*(o.z*w*w*w);highp vec2 p=b[0].xy+(vq-k-b[0].xy)/o.w;

#ifdef DROP
vec4 m=at(p);vec3 c=w>0.?vec3(at(p+k*.14).r,m.g,at(p-k*.14).b):m.rgb;c=mix(c,y.rgb,y.a*(1.-.6*m.g));float b=mix(m.a,1.,y.a);
#else
vec3 c=at(p).rgb;float b=1.;c=mix(c,y.rgb,y.a);
#endif
float n=dot(f.yz,z.xy),s=max(n,0.),q=max(-n,0.);s=s*s+.55*q*q+z.w;float v=clamp(1.+f.x*.4,0.,1.);c+=z.z*s*(v+.32*float(w*w*w));
a*=e.x*mix(1.,clamp(float(w)*2.2,0.,1.),e.y);gl_FragColor=mix(vec4(min(c,1.)*a,b*a),vec4(a),e.w);}";
const LOOK: &str = "precision mediump float;uniform sampler2D u;uniform highp vec4 b[1],o;uniform vec4 y,e;varying highp vec2 vq;void main(){highp vec2 p=b[0].xy+(vq-b[0].xy)/o.w;vec4 m=texture2D(u,vec2(p.x/1920.,1.-p.y/1080.));float t=y.a*(1.-.6*m.g);gl_FragColor=vec4(mix(m.rgb,y.rgb,t),mix(m.a,1.,y.a))*e.x;}"; // the middle of the focus
const SLAB: &str = "precision mediump float;uniform sampler2D u;uniform highp float d;varying highp vec2 vt;varying vec4 vc;varying highp vec4 vr;void main(){gl_FragColor=vec4(texture2D(u,vt).rgb*vc.a+vc.rgb,vr.x*d);}";
const PLATE: &str = "uniform sampler2D u;uniform highp float d;void main(){highp vec2 p=vt;float s=0.,a=1.,o=vq.y*d;if(vq.x>0.){highp vec2 h=abs(vr.xy)-vr.zw+vq.x;vec2 e=h,i=vec2(vr.x<0.?-1.:1.,vr.y<0.?-1.:1.),m=max(e,0.);float r=vq.x,l=length(m),f=(l>0.?l:max(e.x,e.y))-r;vec2 g=l>0.?i*m/l:e.x>e.y?vec2(i.x,0.):vec2(0.,i.y);float w=clamp(1.+f*.05,0.,1.),n=dot(g,vec2(-.55,-.835)),q=max(-n,0.);p-=g*vec2(.0229,-.0407)*(w*w*w);s=max(n,0.);s=(s*s+.5*q*q+.16)*(clamp(1.+f*.5,0.,1.)*.6+.16*w*w*w);a=clamp(.5-f,0.,1.);}gl_FragColor=vec4(min(texture2D(u,p).rgb*(o-vc.a)+vc.rgb+s*o,o),o)*a;}"; // many small pieces of glass in one go: rows, cells, keys. vt = where on the screen, vq.y = how solid
const CLEAR: &str = "void main(){if(vq.x<0.){gl_FragColor=vc;return;}highp vec2 s=vec2(vr.x<0.?-1.:1.,vr.y<0.?-1.:1.),d=abs(vr.xy)-vr.zw+vq.x,m=max(d,0.);highp float l=length(m),f=(l>0.?l:max(d.x,d.y))-vq.x;highp vec2 g=l>0.?s*m/l:d.x>d.y?vec2(s.x,0.):vec2(0.,s.y);float n=dot(vec2(g),vec2(-.55,-.835)),k=max(n,0.),q=max(-n,0.),w=clamp(1.+f/30.,0.,1.);k=k*k+.55*q*q+.16;gl_FragColor=(vc+vec4(vec3(vq.y*k*(clamp(1.+f*.5,0.,1.)+.2*w*w*w)),0.))*clamp(.5-f,0.,1.);}"; // the same light on the rim as other glass, without looking at what lies below
const FS: [&str; 4] = [
    "void main(){if(vq.x<0.){gl_FragColor=vc;return;}float k=sd();float a=vq.y<0.?clamp(1.+k/vq.y,0.,1.):clamp(.5-k,0.,1.);if(vq.y<0.)a*=a;if(vq.y>0.)a*=clamp(.5+k+vq.y,0.,1.);gl_FragColor=vc*a;}",
    "uniform sampler2D u;void main(){gl_FragColor=vec4(texture2D(u,vt).rgb,1.)*(vc.a*clamp(.5-sd(),0.,1.));}",
    "uniform sampler2D u;void main(){gl_FragColor=vec4(texture2D(u,vt).rgb,1.)*vc.a;}",
    "uniform sampler2D u;void main(){gl_FragColor=vc*texture2D(u,vt).a;}"];
const DOWN: &str = "precision mediump float;uniform sampler2D u;uniform highp vec4 o;varying highp vec2 vq;void main(){gl_FragColor=texture2D(u,vq)*.5+(texture2D(u,vq-o.xy)+texture2D(u,vq+o.xy)+texture2D(u,vq+o.xw)+texture2D(u,vq-o.xw))*.125;}";
const UP: &str = "precision mediump float;uniform sampler2D u;uniform highp vec4 o;varying highp vec2 vq;void main(){highp vec2 a=vec2(o.x*2.,0.),b=vec2(0.,o.y*2.);vec3 c=((texture2D(u,vq+a)+texture2D(u,vq-a)+texture2D(u,vq+b)+texture2D(u,vq-b))/12.+(texture2D(u,vq-o.xy)+texture2D(u,vq+o.xy)+texture2D(u,vq+o.xw)+texture2D(u,vq-o.xw))/6.).rgb;float l=dot(c,vec3(.21,.72,.07));c=max(mix(vec3(l),c,1.5),0.);gl_FragColor=vec4(.05+c*(.87-.43*l),1.);}"; // the last step also gives the copy the colours of glass: more colourful, dark a little lighter, bright a lot darker
const QUADS: usize = 8000;
fn tex(gl: &Gl, w: i32, h: i32, f: u32) -> u32 { unsafe { // f = what a dot holds: 1906 how solid, 1907 colour, 1908 both
    let mut t = 0; (gl.glGenTextures)(1, &mut t); (gl.glBindTexture)(0x0DE1, t); for (k, v) in [(0x2800, 0x2601), (0x2801, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] { (gl.glTexParameteri)(0x0DE1, k, v) }
    let alpha = f == 0x1906; let zero = if alpha { vec![0u8; (w * h) as usize] } else { vec![] }; (gl.glTexImage2D)(0x0DE1, 0, f as i32, w, h, 0, f, 0x1401, if alpha { zero.as_ptr() as P } else { std::ptr::null_mut() }); t
} }
impl Gpu {
    pub fn open() -> Gpu { unsafe {
        #[cfg(unix)] let (le, lg) = (Lib::open("libEGL.so.1"), Lib::open("libGLESv2.so.2")); #[cfg(windows)] let (lg, le) = (Lib::open("libGLESv2.dll"), Lib::open("libEGL.dll"));
        let (egl, gl) = (Egl::load(&le), Gl::load(&lg)); #[cfg(unix)] let win = win::Win::open(&Lib::open("libwayland-egl.so.1"));
        #[cfg(unix)] let beat = { use std::os::fd::AsRawFd; extern "C" { fn ioctl(fd: i32, req: std::ffi::c_ulong, ...) -> i32; }
            let f = std::fs::OpenOptions::new().read(true).write(true).open("/dev/dri/card0").ok(); if let Some(f) = &f { ioctl(f.as_raw_fd(), 0x641F, 0); } (f, 0) }; // 641F: never be the one in charge of the display, that is the window system's job
        #[cfg(unix)] let nd = win.display; #[cfg(windows)] let nd = std::ptr::null_mut();
        let dpy = (egl.eglGetDisplay)(nd); let null = std::ptr::null_mut(); if (egl.eglInitialize)(dpy, null as _, null as _) == 0 { crate::die("no graphics chip") }
        (egl.eglBindAPI)(0x30A0); let (mut cfg, mut n) = (null, 0); let kind = if cfg!(unix) { 5 } else { 1 };
        (egl.eglChooseConfig)(dpy, [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3040, 4, 0x3033, kind, 0x3038].as_ptr(), &mut cfg, 1, &mut n); if n < 1 { crate::die("no fitting screen format") }
        let ctx = (egl.eglCreateContext)(dpy, cfg, null, [0x3098, 2, 0x3038].as_ptr()); let size = if cfg!(unix) { [1, 1] } else { [W as i32, H as i32] };
        let idle = (egl.eglCreatePbufferSurface)(dpy, cfg, [0x3057, size[0], 0x3056, size[1], 0x3038].as_ptr());
        if (egl.eglMakeCurrent)(dpy, idle, idle, ctx) == 0 { crate::die(&format!("graphics error {:x}", (egl.eglGetError)())) }
        let mut prog = [0; 14]; let mut fade_at = [0; 14]; let mut flip_at = [0; 14];
        for i in 0..14 {
            let sh = |k: u32, s: String| { let id = (gl.glCreateShader)(k); let c = CString::new(s).unwrap(); (gl.glShaderSource)(id, 1, &c.as_ptr(), null as _); (gl.glCompileShader)(id); let mut ok = 0; (gl.glGetShaderiv)(id, 0x8B81, &mut ok);
                if ok == 0 { let mut b = [0u8; 600]; (gl.glGetShaderInfoLog)(id, 600, null as _, b.as_mut_ptr() as _); crate::die(&format!("shader {i}: {}", String::from_utf8_lossy(&b))) } id };
            let p = (gl.glCreateProgram)(); (gl.glAttachShader)(p, sh(0x8B31, VS.into())); (gl.glAttachShader)(p, sh(0x8B30, match i { 4..=7 => format!("precision mediump float;\n#define N {}\n{}{GLASS}", [1, 2, 8, 1][i - 4], if i == 7 { "#define DROP\n" } else { "" }), 8 => DOWN.into(), 9 => UP.into(), 10 => SLAB.into(), 13 => LOOK.into(), 11 | 12 => format!("precision mediump float;varying highp vec2 vt;varying vec4 vc;{SDF}{}", if i == 11 { PLATE } else { CLEAR }), _ => format!("precision mediump float;varying vec2 vt;varying vec4 vc;{}{}", if i < 2 { SDF } else { "" }, FS[i]) }));
            for (j, a) in ["p", "t", "c", "r", "q"].iter().enumerate() { let c = CString::new(*a).unwrap(); (gl.glBindAttribLocation)(p, j as u32, c.as_ptr()) } (gl.glLinkProgram)(p);
            let mut ok = 0; (gl.glGetProgramiv)(p, 0x8B82, &mut ok); if ok == 0 { let mut b = [0u8; 600]; (gl.glGetProgramInfoLog)(p, 600, null as _, b.as_mut_ptr() as _); crate::die(&format!("program {i}: {}", String::from_utf8_lossy(&b))) } prog[i] = p; fade_at[i] = (gl.glGetUniformLocation)(p, c"d".as_ptr()); flip_at[i] = (gl.glGetUniformLocation)(p, c"f".as_ptr()); (gl.glUseProgram)(p); (gl.glUniform1fv)(flip_at[i], 1, &1.);
        }
        let mut at = [[0; 7]; 8]; for i in 0..8 { for (j, n) in ["b", "x", "o", "z", "y", "e", "u"].iter().enumerate() { let c = CString::new(*n).unwrap(); at[i][j] = (gl.glGetUniformLocation)(prog[if i == 7 { 13 } else { 4 + i }], c.as_ptr()) } }
        let mut small = [(0, 0); 3]; for (i, (w, h)) in SMALL.iter().enumerate() {
            let t = tex(&gl, *w, *h, 0x1908); let mut f = 0; (gl.glGenFramebuffers)(1, &mut f); (gl.glBindFramebuffer)(0x8D40, f); (gl.glFramebufferTexture2D)(0x8D40, 0x8CE0, 0x0DE1, t, 0); if (gl.glCheckFramebufferStatus)(0x8D40) != 0x8CD5 { crate::die("can't draw into a picture") } small[i] = (f, t);
        } (gl.glBindFramebuffer)(0x8D40, 0);
        let mut b = [0u32; 2]; (gl.glGenBuffers)(2, b.as_mut_ptr()); (gl.glBindBuffer)(0x8892, b[0]); (gl.glBindBuffer)(0x8893, b[1]);
        let ix: Vec<u16> = (0..QUADS as u16).flat_map(|q| [0, 1, 2, 1, 3, 2].map(|i| q * 4 + i)).collect(); (gl.glBufferData)(0x8893, ix.len() as isize * 2, ix.as_ptr() as P, 0x88E4);
        for (i, n, ty, norm, off) in [(0, 2, 0x1406, 0, 0), (1, 2, 0x1406, 0, 8), (2, 4, 0x1401, 1, 16), (3, 4, 0x1406, 0, 20), (4, 2, 0x1406, 0, 36usize)] { (gl.glEnableVertexAttribArray)(i); (gl.glVertexAttribPointer)(i, n, ty, norm, 44, off as P) }
        (gl.glPixelStorei)(0x0CF5, 1); (gl.glViewport)(0, 0, W as i32, H as i32);
        eprintln!("{}", std::ffi::CStr::from_ptr((gl.glGetString)(0x1F01)).to_string_lossy());
        Gpu { gl, egl, dpy, cfg, ctx, idle, surf: idle, #[cfg(unix)] win, #[cfg(unix)] lane: lane::Lane::default(), out: 0, flip: 1., flip_at, #[cfg(unix)] beat, visible: false, prog, fade_at, cells: None, v: vec![], runs: vec![], t: T { x: 0., y: 0., s: 1., a: 1. }, stack: vec![], glass: vec![], small, at, old: (0, [0.; 4]), film: false, fade: 1., stale: false, layer: 0 }
    } }
    pub fn show(&mut self, on: bool) { // no window = no screen memory used, and nothing for the box to combine with a film
        if on == self.visible { return } self.visible = on;
        #[cfg(unix)] unsafe {
            if on && self.lane.open(&self.gl, &self.egl, self.dpy) { self.out = self.lane.next(); self.flip = -1.; return } // the short way; without it an ordinary window
            if !on && self.out != 0 { self.lane.off(); self.out = 0; self.flip = 1.; return }
            if on {
                self.win.show(); self.surf = (self.egl.eglCreateWindowSurface)(self.dpy, self.cfg, self.win.native, std::ptr::null()); if self.surf.is_null() { crate::die(&format!("no window: {:x}", (self.egl.eglGetError)())) }
                (self.egl.eglMakeCurrent)(self.dpy, self.surf, self.surf, self.ctx); (self.egl.eglSwapInterval)(self.dpy, 0); (self.gl.glViewport)(0, 0, W as i32, H as i32);
            } else { (self.egl.eglMakeCurrent)(self.dpy, self.idle, self.idle, self.ctx); (self.egl.eglDestroySurface)(self.dpy, self.surf); self.win.hide(); self.surf = self.idle }
        }
    }
    pub fn events(&self) { #[cfg(unix)] self.win.events() }
    pub fn lost(&mut self) -> bool { #[cfg(unix)] if self.out != 0 { return match self.lane.lost() { 0 => false, 1 => true, _ => { eprintln!("ktv-ui: the display refused, back to a window"); self.lane.off(); self.out = 0; self.flip = 1.; self.visible = false; self.show(true); true } } } false } // the display was set up anew (cable, resolution): draw again
    // Waits for the screen's next refresh and says how many went by since the last call. The window system has its own timer for this, but it
    // drifts against the screen and holds us up now and then (a picture every 25 ms instead of 16.7), so we ask the display driver itself.
    #[cfg(unix)] pub fn refresh(&mut self, wait: bool) -> u32 {
        #[repr(C)] struct Vb { kind: u32, seq: u32, sec: std::ffi::c_long, us: std::ffi::c_long } extern "C" { fn ioctl(fd: i32, req: std::ffi::c_ulong, ...) -> i32; } use std::os::fd::AsRawFd;
        if let Some(f) = &self.beat.0 { let mut v = Vb { kind: !wait as u32, seq: if wait { self.beat.1.wrapping_add(1) } else { 0 }, sec: 0, us: 0 }; if unsafe { ioctl(f.as_raw_fd(), 0xC000_643A | (std::mem::size_of::<Vb>() as std::ffi::c_ulong) << 16, &mut v) } == 0 { let n = v.seq.wrapping_sub(self.beat.1); self.beat.1 = v.seq; return n } }
        if wait { std::thread::sleep(std::time::Duration::from_micros(15_500)) } 1 // no display signal (cable out)
    }
    #[cfg(windows)] pub fn refresh(&mut self, wait: bool) -> u32 { if wait { std::thread::sleep(std::time::Duration::from_millis(12)) } 1 }

    // ---------- pictures ----------
    pub fn texture(&self, w: i32, h: i32, alpha: bool) -> u32 { tex(&self.gl, w, h, if alpha { 0x1906 } else { 0x1907 }) }
    pub fn upload(&self, t: u32, x: i32, y: i32, w: i32, h: i32, alpha: bool, d: &[u8]) { assert!(d.len() >= (w * h) as usize * if alpha { 1 } else { 3 }); unsafe { (self.gl.glBindTexture)(0x0DE1, t); (self.gl.glTexSubImage2D)(0x0DE1, 0, x, y, w, h, if alpha { 0x1906 } else { 0x1907 }, 0x1401, d.as_ptr() as P) } }
    pub fn free(&self, t: u32) { unsafe { (self.gl.glDeleteTextures)(1, &t) } }

    // ---------- drawing: everything until pop() is moved, scaled and faded together ----------
    pub fn push(&mut self, x: f32, y: f32, s: f32, a: f32) { self.stack.push(self.t); let t = self.t; self.t = T { x: t.x + x * t.s, y: t.y + y * t.s, s: t.s * s, a: t.a * a } }
    pub fn zoom(&mut self, cx: f32, cy: f32, s: f32, a: f32) { self.push(cx - cx * s, cy - cy * s, s, a) }
    pub fn pop(&mut self) { self.t = self.stack.pop().unwrap() }
    pub fn quad(&mut self, k: K, tex: u32, b: [f32; 4], uv: [f32; 4], c: [C; 4], round: f32, q: f32) {
        let t = self.t; if t.a <= 0.002 || self.v.len() >= QUADS * 4 - 24 { return }
        let (x, y, w, h) = (t.x + b[0] * t.s, t.y + b[1] * t.s, b[2] * t.s, b[3] * t.s); let e = match k { K::Shape if q < 0. => -q * t.s, K::Shape | K::Pic | K::Hole | K::Clear => 1., _ => 0. };
        if x - e > W || y - e > H || x + w + e < 0. || y + h + e < 0. || w <= 0. || h <= 0. { return }
        let (hw, hh) = (w / 2., h / 2.); let rq = [(round * t.s).min(hw).min(hh), if k == K::Clear { q * t.a } else { q * t.s }];
        let u8c = c.map(|c| { let a = (c.3 * t.a).clamp(0., 1.); [c.0 * a, c.1 * a, c.2 * a, a] }); let flat = c == [c[0]; 4];
        // Only the rim needs the shape worked out, pixel by pixel; the middle is plain. A line has no middle at all.
        let i = rq[0].max(1.) + 1.; if matches!(k, K::Shape | K::Pic | K::Clear) && w > 3. * i && h > 3. * i {
            let soft = k == K::Shape && q < 0.; let t = match k { K::Shape if q > 0. => (rq[1] + 1.5).min(i), K::Shape | K::Pic => 1.5, _ => i }; let b = [x, y, w, h];
            for p in [[-e, -e, i, i], [w - i, -e, w + e, i], [-e, h - i, i, h + e], [w - i, h - i, w + e, h + e]] { self.part(k, tex, b, p, uv, &u8c, flat, rq) }
            if soft { let c = u8c[0]; let layer = self.layer + self.film as u8 * 4; Self::sides(w, h, i, &[-e, -0.75 * e, -0.5 * e, -0.25 * e, 0., i], |p, d, _| { let a = (1. + d / e).clamp(0., 1.).powi(2); self.v.push(V { p: [x + p[0], y + p[1]], t: [0.; 2], c: c.map(|c| (c * a * 255. + 0.5) as u8), r: [0.; 4], q: [-1., 0.] }) }); self.runs.push(Run { k, tex, n: 20, layer }) }
            else { for p in [[i, -e, w - i, t], [i, h - t, w - i, h + e], [-e, i, t, h - i], [w - t, i, w + e, h - i]] { self.part(k, tex, b, p, uv, &u8c, flat, rq) } }
            if !(k == K::Shape && (q > 0. || q < 0. && !self.film)) { // under a panel or poster its shadow isn't seen; through glass over a film it is
                let (k2, q2) = if k == K::Pic { (K::Full, rq) } else { (k, [-1., rq[1]]) }; self.part(k2, tex, b, [if soft { i } else { t }, i, if soft { w - i } else { w - t }, h - i], uv, &u8c, flat, q2); if t < i && !soft { for p in [[i, t, w - i, i], [i, h - i, w - i, h - t]] { self.part(k2, tex, b, p, uv, &u8c, flat, q2) } } }
        } else { self.part(k, tex, [x, y, w, h], [-e, -e, w + e, h + e], uv, &u8c, flat, rq) }
    }
    fn part(&mut self, k: K, tex: u32, b: [f32; 4], p: [f32; 4], uv: [f32; 4], c: &[[f32; 4]; 4], flat: bool, q: [f32; 2]) { // a piece p of the box b, measured from its corner
        let (hw, hh) = (b[2] / 2., b[3] / 2.);
        for i in 0..4 {
            let (px, py) = (p[(i & 1) * 2], p[1 + (i & 2)]); let (fx, fy) = (px / b[2], py / b[3]); let u = |v: f32| (v * 255. + 0.5) as u8;
            let c = if flat { c[0].map(u) } else { let (x, y) = (fx.clamp(0., 1.), fy.clamp(0., 1.)); let m = |j: usize| (c[0][j] * (1. - x) + c[1][j] * x) * (1. - y) + (c[2][j] * (1. - x) + c[3][j] * x) * y; [u(m(0)), u(m(1)), u(m(2)), u(m(3))] };
            self.v.push(V { p: [b[0] + px, b[1] + py], t: if k == K::Plate { [(b[0] + px) / W, 1. - (b[1] + py) / H] } else { [uv[0] + (uv[2] - uv[0]) * fx, uv[1] + (uv[3] - uv[1]) * fy] }, c, r: [px - hw, py - hh, hw, hh], q });
        }
        let layer = self.layer + self.film as u8 * 4; match self.runs.last_mut() { Some(l) if l.k == k && l.tex == tex && l.layer == layer => l.n += 1, _ => self.runs.push(Run { k, tex, n: 1, layer }) }
    }
    pub fn lens(&mut self, mut l: Glass) { // draws a piece of glass; the layer says what it can see: a panel only layer 0 (blurred), a drop layers 0 and 1
        let t = self.t; l.there *= t.a; if self.film && !l.drop { l.there /= t.a.max(0.01); for (b, r) in l.at { self.quad(K::Clear, 0, b, [0.; 4], [C(0.07, 0.07, 0.09, 0.6 * l.there); 4], r, l.shine * l.there) } return } if l.there <= 0.002 || l.at.is_empty() || self.v.len() >= QUADS * 4 - 8 { return }
        l.at.truncate(if l.drop { 1 } else { 8 }); for (b, r) in &mut l.at { *b = [t.x + b[0] * t.s, t.y + b[1] * t.s, b[2] * t.s, b[3] * t.s]; *r = (*r * t.s).min(b[2] / 2.).min(b[3] / 2.).max(0.5) }
        l.bend *= l.there * t.s; let near = l.at.iter().enumerate().any(|(i, (a, _))| l.at[i + 1..].iter().any(|(b, _)| (a[0] - b[0] - b[2]).max(b[0] - a[0] - a[2]).max(a[1] - b[1] - b[3]).max(b[1] - a[1] - a[3]) < l.melt));
        if l.at.len() > 1 && !near { for a in std::mem::take(&mut l.at) { self.piece(Glass { at: vec![a], ..l.clone() }) } } else { self.piece(l) } // apart from each other they are cheaper one by one
    }
    fn piece(&mut self, l: Glass) {
        let m = 2. + if l.at.len() > 1 { l.melt / 4. } else { 0. }; let b = l.at.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |a, (b, _)| [a[0].min(b[0] - m), a[1].min(b[1] - m), a[2].max(b[0] + b[2] + m), a[3].max(b[1] + b[3] + m)]);
        if b[0] > W || b[1] > H || b[2] < 0. || b[3] < 0. { return }
        let i = m + l.rim.min(l.at[0].1).max(l.at[0].1) + 1.; let big = l.at.len() == 1 && (!l.drop || l.hollow || !self.film) && b[2] - b[0] > 3. * i && b[3] - b[1] > 3. * i; let (t, thin) = (l.there, big && !l.drop); // only the rim bends light
        if thin { let ([x, y, w, h], r) = l.at[0]; let d = l.light; self.slab([x, y, w, h], i - m, 3., l.rim.min(r).max(1.), l.bend, [d, -(1. - d * d).max(0.).sqrt(), 0.55, l.ring, 0.32 * l.shine * t], l.tint, 0., (t * 2.).min(1.)) }
        let tex = self.glass.len() as u32; let layer = self.layer + self.film as u8 * 4; let mut put = |k: K, b: [f32; 4]| { for i in 0..4 { let p = [b[(i & 1) * 2], b[1 + (i & 2)]]; self.v.push(V { p, t: [0.; 2], c: [255; 4], r: [0.; 4], q: p }) } match self.runs.last_mut() { Some(l) if l.k == k && l.tex == tex && l.layer == layer => l.n += 1, _ => self.runs.push(Run { k, tex, n: 1, layer }) } };
        if thin { let e = m + 3.; for p in [[b[0], b[1], b[0] + i, b[1] + i], [b[2] - i, b[1], b[2], b[1] + i], [b[0], b[3] - i, b[0] + i, b[3]], [b[2] - i, b[3] - i, b[2], b[3]], [b[0] + i, b[1], b[2] - i, b[1] + e], [b[0] + i, b[3] - e, b[2] - i, b[3]], [b[0], b[1] + i, b[0] + e, b[3] - i], [b[2] - e, b[1] + i, b[2], b[3] - i]] { put(K::Glass, p) } self.glass.push(l); return }
        if big {
            for p in [[b[0], b[1], b[2], b[1] + i], [b[0], b[3] - i, b[2], b[3]], [b[0], b[1] + i, b[0] + i, b[3] - i], [b[2] - i, b[1] + i, b[2], b[3] - i]] { put(K::Glass, p) } if !l.hollow { put(K::Look, [b[0] + i, b[1] + i, b[2] - i, b[3] - i]) }
        } else { put(K::Glass, b) } self.glass.push(l);
    }
    // The straight sides of a box w x h between its corners (size c), cut into bands along them; f gets each point, how deep inside it lies and which way is out.
    fn sides(w: f32, h: f32, c: f32, cuts: &[f32], mut f: impl FnMut([f32; 2], f32, [f32; 2])) {
        for s in 0..4 { for d in cuts.windows(2) { for i in 0..4 { let (a, b) = (i & 1, i >> 1); f(match s { 0 => [[c, w - c][a], d[b]], 1 => [[c, w - c][a], h - d[1 - b]], 2 => [d[a], [c, h - c][b]], _ => [w - d[1 - a], [c, h - c][b]] }, match s { 0 => d[b], 1 => d[1 - b], 2 => d[a], _ => d[1 - a] }, [[0., -1.], [0., 1.], [-1., 0.], [1., 0.]][s]) } } }
    }
    // All of a piece of glass but its corners (size c) and the outermost dots (`thin`): where to look and how much light, worked out here for a few bands and spread
    // evenly between by the chip. Same formulas as in GLASS and PLATE. light = where from (x, y), how much at the back, all round, glow; lift = lighter at the top.
    fn slab(&mut self, b: [f32; 4], c: f32, thin: f32, rim: f32, bend: f32, light: [f32; 5], tint: C, lift: f32, o: f32) {
        let [x, y, w, h] = b; let v = &mut self.v; let mut put = |p: [f32; 2], d: f32, n: [f32; 2]| {
            let k = (1. - d / rim).clamp(0., 1.).powi(3); let f = n[0] * light[0] + n[1] * light[1]; let s = (f.max(0.).powi(2) + light[2] * (-f).max(0.).powi(2) + light[3]) * light[4] * k; let up = lift * (1. - p[1] / h); let u = |v: f32| (v * o * 255. + 0.5) as u8; let (px, py) = (x + p[0], y + p[1]);
            v.push(V { p: [px, py], t: [(px - n[0] * bend * k) / W, 1. - (py - n[1] * bend * k) / H], c: [u(tint.0 * tint.3 + up + s), u(tint.1 * tint.3 + up + s), u(tint.2 * tint.3 + up + s), u(1. - tint.3 - up)], r: [o, 0., 0., 0.], q: [0.; 2] }) };
        for p in [[c, c], [w - c, c], [c, h - c], [w - c, h - c]] { put(p, c, [0.; 2]) } Self::sides(w, h, c, &[thin, thin + (c - thin) * 0.25, thin + (c - thin) * 0.55, c], put);
        let (tex, layer) = ((o < 1.) as u32, self.layer + self.film as u8 * 4); match self.runs.last_mut() { Some(l) if l.k == K::Slab && l.tex == tex && l.layer == layer => l.n += 13, _ => self.runs.push(Run { k: K::Slab, tex, n: 13, layer }) }
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: C) { self.quad(K::Shape, 0, [x, y, w, h], [0.; 4], [c; 4], r, 0.) }
    pub fn fade(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, top: C, bottom: C) { self.quad(K::Shape, 0, [x, y, w, h], [0.; 4], [top, top, bottom, bottom], r, 0.) }
    pub fn line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, thick: f32, c: C) { self.quad(K::Shape, 0, [x, y, w, h], [0.; 4], [c; 4], r, thick) }
    pub fn shadow(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, blur: f32, c: C) { self.quad(K::Shape, 0, [x, y, w, h], [0.; 4], [c; 4], r, -blur) }
    // Small pieces of glass that stay where they are: box, corner, light, how solid. They see layer 0, so they and what is on them belong on layer 1.
    // All in one call where possible: the chip gets them as two lists instead of two for each.
    pub fn tiles(&mut self, l: &[([f32; 4], f32, f32, f32)]) {
        const C0: f32 = 21.; let t = self.t; let mut rest = vec![];
        for &([x, y, w, h], r, light, a) in l {
            let b = [t.x + x * t.s, t.y + y * t.s, w * t.s, h * t.s]; let o = a * t.a; if o <= 0.002 || b[0] > W || b[1] > H || b[0] + b[2] < 0. || b[1] + b[3] < 0. || self.v.len() + (rest.len() + 24) * 64 > QUADS * 4 { continue }
            let s = self.cells.unwrap_or([W, H, 0., 0.]); self.cells = Some([s[0].min(b[0]), s[1].min(b[1]), s[2].max(b[0] + b[2]), s[3].max(b[1] + b[3])]); let big = b[2] > 2. * C0 + 2. && b[3] > 2. * C0 + 2. && r * t.s < C0;
            if big { self.slab(b, C0, 2.5, 20., 44., [-0.55, -0.835, 0.5, 0.16, 0.16], white(light), 0.05, o.min(1.)) } rest.push((b, r * t.s, light, o, big));
        }
        for (b, r, light, o, big) in rest {
            let c = [light + 0.05, light + 0.05, light, light].map(|v| [v * o; 4]); let q = [r.min(b[2] / 2.).min(b[3] / 2.), o]; let (w, h) = (b[2], b[3]); let e = 1.; let k = 2.5; let i = C0;
            if !big { self.part(K::Plate, 0, b, [-e, -e, w + e, h + e], [0.; 4], &c, false, q); continue }
            for p in [[-e, -e, i, i], [w - i, -e, w + e, i], [-e, h - i, i, h + e], [w - i, h - i, w + e, h + e], [i, -e, w - i, k], [i, h - k, w - i, h + e], [-e, i, k, h - i], [w - k, i, w + e, h - i]] { self.part(K::Plate, 0, b, p, [0.; 4], &c, false, q) }
        }
    }
    pub fn tile(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, light: f32, a: f32) { self.tiles(&[([x, y, w, h], r, light, a)]) }
    pub fn chip(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, a: f32) { self.quad(K::Clear, 0, [x, y, w, h], [0.; 4], [white(0.17 * a); 4], r, 0.55 * a) } // a raised place on a piece of glass
    pub fn hole(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32) { self.quad(K::Hole, 0, [x, y, w, h], [0.; 4], [white(1.); 4], r, 0.) }

    // Draws the runs of these layers, in the order they were given.
    unsafe fn paint(&self, on: fn(u8) -> bool, screen: bool) {
        let g = &self.gl; let (mut at, mut prog, mut mode) = (0, u32::MAX, 9); let mut faded = [-1f32; 14];
        for r in &self.runs {
            let (k, here) = (r.k, at); at += r.n; if !on(r.layer) { continue }
            let fade = if screen && r.layer < 4 { self.fade } else { 1. }; let i = match k { K::Shape | K::Hole => 0, K::Pic => 1, K::Full => 2, K::Glyph => 3, K::Plate => 11, K::Clear => 12, K::Slab => 10, K::Look => 13, K::Glass => { let l = &self.glass[r.tex as usize]; if l.drop { 7 } else { [4, 5, 6][(l.at.len() > 1) as usize + (l.at.len() > 2) as usize] } } }; let p = self.prog[i]; if p != prog { (g.glUseProgram)(p); prog = p; (g.glUniform1fv)(self.flip_at[i], 1, if screen { &self.flip } else { &1. }) } let own = if k == K::Hole { 1. } else { fade }; if faded[i] != own { faded[i] = own; (g.glUniform1fv)(self.fade_at[i], 1, &own); }
            if k == K::Look { let l = &self.glass[r.tex as usize]; let u = &self.at[7]; (g.glBindTexture)(0x0DE1, self.small[0].1); { let b = l.at[0].0; (g.glUniform4fv)(u[0], 1, [b[0] + b[2] / 2., b[1] + b[3] / 2., 0., 0.].as_ptr()); (g.glUniform4fv)(u[2], 1, [0., 0., 0., l.zoom].as_ptr()) } (g.glUniform4fv)(u[4], 1, [l.tint.0, l.tint.1, l.tint.2, l.tint.3].as_ptr()); (g.glUniform4fv)(u[5], 1, [(l.there * 2.).min(1.) * fade, 0., 0., 0.].as_ptr()) }
            else if k == K::Glass {
                let l = &self.glass[r.tex as usize]; let n = if l.drop { 1 } else { [1, 2, 8][(l.at.len() > 1) as usize + (l.at.len() > 2) as usize] }; let u = &self.at[if l.drop { 3 } else { [0, 1, 2][(n > 1) as usize + (n > 2) as usize] }]; (g.glBindTexture)(0x0DE1, self.small[if l.drop { 0 } else { 1 }].1);
                let (mut b, mut c) = ([0f32; 32], [0f32; 8]); for (i, (s, r)) in l.at.iter().enumerate() { b[i * 4..i * 4 + 4].copy_from_slice(&[s[0] + s[2] / 2., s[1] + s[3] / 2., s[2] / 2., s[3] / 2.]); c[i] = *r }
                let rim = l.at.iter().fold(l.rim, |a, (_, r)| a.min(*r)).max(1.); let d = l.light; let (lx, ly) = (d, -(1. - d * d).max(0.).sqrt());
                (g.glUniform4fv)(u[0], n, b.as_ptr()); (g.glUniform1fv)(u[1], n, c.as_ptr()); (g.glUniform4fv)(u[2], 1, [l.melt.max(0.5), rim, l.bend, l.zoom].as_ptr());
                (g.glUniform4fv)(u[3], 1, [lx, ly, l.shine * l.there, l.ring].as_ptr()); (g.glUniform4fv)(u[4], 1, [l.tint.0, l.tint.1, l.tint.2, l.tint.3].as_ptr()); let e = |cut: f32| (g.glUniform4fv)(u[5], 1, [(l.there * 2.).min(1.) * fade, l.hollow as u8 as f32, 0., cut].as_ptr());
                if l.drop && r.layer > 3 { // over a film the drop replaces what is under it: first its shape is cut out, then it is put there with its own see-through
                    (g.glEnable)(0x0BE2); e(1.); (g.glBlendFunc)(0, 0x0303); (g.glDrawElements)(4, r.n as i32 * 6, 0x1403, (here * 12) as P); e(0.); (g.glBlendFunc)(1, 1); (g.glDrawElements)(4, r.n as i32 * 6, 0x1403, (here * 12) as P); mode = 9; continue
                }
                e(0.);
            } else if matches!(k, K::Plate | K::Slab) { (g.glBindTexture)(0x0DE1, self.small[1].1) } else if r.tex != 0 { (g.glBindTexture)(0x0DE1, r.tex) }
            let solid = fade == 1. && match k { K::Full => self.v[here * 4].c[3] == 255, K::Slab => r.tex == 0, K::Look => self.glass[r.tex as usize].there >= 0.5, _ => false }; let m = if solid { 0 } else if k == K::Hole { 3 } else { 1 };
            if m != mode { mode = m; match m { 0 => (g.glDisable)(0x0BE2), 1 => { (g.glEnable)(0x0BE2); (g.glBlendFunc)(1, 0x0303) } _ => { (g.glEnable)(0x0BE2); (g.glBlendFunc)(0, 0x0303) } } }
            (g.glDrawElements)(4, r.n as i32 * 6, 0x1403, (here * 12) as P);
        }
    }
    // The part of the small copy that pieces of glass can see, a little wider than the glass (not for a focus at rest: that is plain white). Everything else is left out.
    fn seen(&self, drops: bool) -> Option<[f32; 4]> {
        let l = self.glass.iter().filter(|l| l.drop == drops && l.tint.3 < 1.).flat_map(|l| l.at.iter().map(move |(b, _)| (*b, if l.drop { 8. } else { 90. }))).chain(self.cells.filter(|_| !drops).map(|c| ([c[0], c[1], c[2] - c[0], c[3] - c[1]], 40.))); let mut o: Option<[f32; 4]> = None;
        for (b, m) in l { let a = o.unwrap_or([W, H, 0., 0.]); o = Some([a[0].min(b[0] - m).max(0.), a[1].min(b[1] - m).max(0.), a[2].max(b[0] + b[2] + m).min(W), a[3].max(b[1] + b[3] + m).min(H)]) }
        o.map(|a| if drops { a } else { [(a[0] / 120.).floor() * 120., (a[1] / 120.).floor() * 120., (a[2] / 120.).ceil() * 120., (a[3] / 120.).ceil() * 120.] }) // in big steps, so rows that scroll don't ask for a new copy each time
    }
    unsafe fn on(&self, i: usize, a: [f32; 4]) { let g = &self.gl; let (w, h) = SMALL[i]; let (sx, sy) = (w as f32 / W, h as f32 / H); (g.glBindFramebuffer)(0x8D40, self.small[i].0); (g.glViewport)(0, 0, w, h); let (x, y) = ((a[0] * sx).floor() as i32, ((H - a[3]) * sy).floor() as i32); (g.glScissor)(x, y, (a[2] * sx).ceil() as i32 - x, ((H - a[1]) * sy).ceil() as i32 - y) }
    pub fn draw(&mut self) -> usize { unsafe {
        let whole = self.v.len() / 4; for i in 0..4 { let (x, y) = ((i & 1) as f32, (i >> 1) as f32); self.v.push(V { p: [x * W, y * H], t: [0.; 2], c: [255; 4], r: [0.; 4], q: [x, 1. - y] }) } // for the blur
        let g = &self.gl; (g.glBufferData)(0x8892, (self.v.len() * 44) as isize, self.v.as_ptr() as P, 0x88E0);
        let some = |a: &[f32; 4]| a[2] > a[0] && a[3] > a[1]; (g.glEnable)(0x0C11); let clear = |c: f32| (g.glClearColor)(INK.0 * c, INK.1 * c, INK.2 * c, c); clear((self.fade > 0.) as u8 as f32);
        if let Some(a) = self.seen(false).filter(some) { // a small blurred copy of what lies behind the panels; kept while nothing there changes
            let mut now = 0xcbf29ce484222325u64; let mut at = 0; for r in &self.runs { let v = &self.v[at * 4..(at + r.n) * 4]; at += r.n; if r.layer == 0 { now = (now ^ r.tex as u64 ^ (r.k as u64) << 32).wrapping_mul(0x100000001b3); for w in std::slice::from_raw_parts(v.as_ptr() as *const u32, v.len() * 11) { now = (now ^ *w as u64).wrapping_mul(0x100000001b3) } } }
            let o = self.old.1; let wider = a[0] < o[0] || a[1] < o[1] || a[2] > o[2] || a[3] > o[3]; let changed = now != self.old.0; if changed && !wider && !self.stale { self.stale = true } else if changed || wider { // while things move, every second picture is enough for something this blurred
                self.stale = false;
                self.old = (now, a); self.on(1, a); (g.glClear)(0x4000); self.paint(|l| l == 0, false); (g.glDisable)(0x0BE2);
                for (to, from, p) in [(2, 1, 4), (1, 2, 5)] { self.on(to, a); (g.glUseProgram)(self.prog[4 + p]); (g.glBindTexture)(0x0DE1, self.small[from].1); let (w, h) = SMALL[from]; let (x, y) = (0.5 / w as f32, 0.5 / h as f32); (g.glUniform4fv)(self.at[p][2], 1, [x, y, 0., -y].as_ptr()); (g.glDrawElements)(4, 6, 0x1403, (whole * 12) as P) }
            }
        }
        if let Some(a) = self.seen(true).filter(some) { self.on(0, a); (g.glClear)(0x4000); self.paint(|l| l & 3 < 2, false) } // and a sharp one, only as big as the focus drop
        (g.glDisable)(0x0C11); (g.glBindFramebuffer)(0x8D40, self.out); (g.glViewport)(0, 0, W as i32, H as i32);
        clear(self.fade); (g.glClear)(0x4000); self.paint(|_| true, true); let n = self.runs.len(); self.v.clear(); self.runs.clear(); self.glass.clear(); self.cells = None; self.layer = 0; n
    } }
    pub fn begin(&self) { #[cfg(unix)] if self.out != 0 { self.lane.begin(self.film) } }
    pub fn swap(&mut self) { unsafe { #[cfg(unix)] if self.out != 0 { (self.gl.glFinish)(); self.out = self.lane.send(); return } if self.surf != self.idle || cfg!(windows) { (self.egl.eglSwapBuffers)(self.dpy, self.surf); } } }
    pub fn finish(&self) { unsafe { (self.gl.glFinish)() } }
    pub fn read(&self) -> Vec<u8> { let mut d = vec![0u8; W as usize * H as usize * 4]; unsafe { (self.gl.glReadPixels)(0, 0, W as i32, H as i32, 0x1908, 0x1401, d.as_mut_ptr() as P) } if self.flip < 0. { let n = W as usize * 4; for y in 0..H as usize / 2 { let (a, b) = d.split_at_mut((H as usize - 1 - y) * n); a[y * n..(y + 1) * n].swap_with_slice(&mut b[..n]) } } d } // bottom row first
}
