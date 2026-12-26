// ktv-lane: the short way to the screen for ktv-ui. The box's window system (infomir-shell) is the only program allowed to hand pictures to the
// display, and through its own timers a picture takes 4-5 screen refreshes. This library is loaded into it (LD_PRELOAD, see ktv-lane.sh) and sits
// between it and two calls of libdrm: whenever the window system sends its picture out, ktv-ui's newest one goes along, on the display's second
// layer, which nobody else uses. It knows nothing about the picture: ktv-ui writes the whole wish into shared memory (/run/ktv-lane, struct Lane).
// If ktv-ui dies, the kernel takes its pictures off the screen and the window system's own show again.
#![cfg(unix)]
use std::{ffi::{c_char, c_int, c_long, c_void}, ptr::null, sync::atomic::{AtomicPtr, AtomicU32, AtomicUsize, Ordering::*}};
type P = *mut c_void;
extern "C" {
    fn dlsym(h: P, n: *const c_char) -> P; fn open(p: *const c_char, f: c_int, ...) -> c_int; fn ftruncate(f: c_int, n: c_long) -> c_int; fn close(f: c_int) -> c_int;
    fn mmap(a: P, n: usize, p: c_int, f: c_int, fd: c_int, o: c_long) -> P; fn syscall(n: c_long, ...) -> c_long; fn clock_gettime(c: c_int, t: *mut [c_long; 2]) -> c_int;
}
mod shared; use shared::*;
static LANE: AtomicPtr<Lane> = AtomicPtr::new(null::<Lane>() as *mut Lane); static REAL: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5]; static FD: AtomicU32 = AtomicU32::new(u32::MAX);

fn lane() -> Option<&'static Lane> { unsafe { // only the window system's one display thread comes here
    let l = LANE.load(Relaxed); if l as usize == 1 { return None } if !l.is_null() { return Some(&*l) }
    let fd = open(FILE.as_ptr(), 0o2000102, 0o600); let mut m = usize::MAX as P; if fd >= 0 { if ftruncate(fd, SIZE as c_long) == 0 { m = mmap(null::<c_void>() as P, SIZE, 3, 1, fd, 0) } close(fd); }
    if m as usize == usize::MAX { LANE.store(1 as *mut Lane, Relaxed); return None }
    let l = m as *mut Lane; (*l).want.store(0, Relaxed); (*l).shown.store(0, Relaxed); (*l).magic.store(MAGIC, Release); LANE.store(l, Relaxed); Some(&*l)
} }
fn real(i: usize, name: &std::ffi::CStr) -> usize { let f = REAL[i].load(Relaxed); if f != 0 { return f } let f = unsafe { dlsym(-1isize as P, name.as_ptr()) } as usize; REAL[i].store(f, Relaxed); f } // -1 = the next one after this library
macro_rules! real { ($i:expr, $n:expr, $t:ty) => { std::mem::transmute::<usize, $t>(real($i, $n)) } }
type Commit = unsafe extern "C" fn(c_int, P, u32, P) -> c_int;
fn us() -> i64 { let mut t = [0; 2]; unsafe { clock_gettime(1, &mut t) }; t[0] as i64 * 1_000_000 + t[1] as i64 / 1000 }

// Adds list n to what is about to go out.
unsafe fn add(l: &Lane, n: u32, req: P) { let f = real!(1, c"drmModeAtomicAddProperty", unsafe extern "C" fn(P, u32, u32, u64) -> c_int); for p in &l.lists[(n & 7).min(4) as usize] { let p = std::ptr::read_volatile(p); if p.obj == 0 { break } f(req, p.obj, p.id, p.val); } }
#[no_mangle] pub unsafe extern "C" fn drmModeAtomicCommit(fd: c_int, req: P, flags: u32, user: P) -> c_int {
    let send = real!(0, c"drmModeAtomicCommit", Commit); let Some(l) = lane() else { return send(fd, req, flags, user) }; FD.store(fd as u32, Relaxed);
    let (want, shown) = (l.want.load(Acquire), l.shown.load(Relaxed)); let anew = flags & 0x400 != 0; // the display is being set up: without us, sizes may change
    if anew { if shown & 7 != 0 && shown & 7 != 4 { add(l, 4, req) } let r = send(fd, req, flags, user); if r == 0 { l.shown.store(0, Relaxed); l.lost.fetch_add(1, Release); } return r }
    if want == shown || want == 0 { return send(fd, req, flags, user) }
    let (at, back) = (real!(2, c"drmModeAtomicGetCursor", unsafe extern "C" fn(P) -> c_int), real!(3, c"drmModeAtomicSetCursor", unsafe extern "C" fn(P, c_int))); let mark = at(req);
    add(l, want, req); let mut r = send(fd, req, flags, user);
    if r == 0 { l.shown.store(want, Release) } else if r != -16 { // not "busy": our part was not accepted, so the window system's goes alone and ktv-ui is told
        l.errno.store(-r as u32, Relaxed); back(req, mark); r = send(fd, req, flags, user); l.shown.store(want, Relaxed); l.failed.fetch_add(1, Release); }
    r
}
// The window system calls this once per screen refresh, right after sending its picture out. That picture shows at the next refresh, so everything drawn
// meanwhile would have to wait for the one after. While ktv-ui is on the screen we therefore come back late: as soon as its new picture is there, or
// just before it is too late for this refresh.
#[no_mangle] pub unsafe extern "C" fn drmWaitVBlank(fd: c_int, v: *mut [c_long; 4]) -> c_int { // [kind, number, seconds, microseconds] in the answer
    let wait = real!(4, c"drmWaitVBlank", unsafe extern "C" fn(c_int, *mut [c_long; 4]) -> c_int); let Some(l) = lane() else { return wait(fd, v) }; l.alive.fetch_add(1, Relaxed);
    let on = |w: u32| w & 7 != 0 && w & 7 != 4; let want = l.want.load(Acquire);
    if want != l.shown.load(Relaxed) && want != 0 && FD.load(Relaxed) == fd as u32 { // the window system had nothing to send: ours goes alone
        let alloc: unsafe extern "C" fn() -> P = std::mem::transmute(dlsym(-1isize as P, c"drmModeAtomicAlloc".as_ptr())); let done: unsafe extern "C" fn(P) = std::mem::transmute(dlsym(-1isize as P, c"drmModeAtomicFree".as_ptr()));
        let req = alloc(); if !req.is_null() { add(l, want, req); let r = real!(0, c"drmModeAtomicCommit", Commit)(fd, req, 0x200, null::<c_void>() as P); if r == 0 { l.shown.store(want, Release) } else if r != -16 { l.errno.store(-r as u32, Relaxed); l.shown.store(want, Relaxed); l.failed.fetch_add(1, Release); } done(req) }
    }
    let r = wait(fd, v); if r != 0 { return r }
    let from = l.want.load(Acquire); if !on(from) && l.drawing.load(Relaxed) == 0 { return r } // nothing of ours on the screen: exactly as without us
    let end = (*v)[2] as i64 * 1_000_000 + (*v)[3] as i64 + (l.wait.load(Relaxed) as i64).min(16_000);
    loop { let left = end - us(); if left <= 0 || left > 16_700 || l.want.load(Acquire) != from { return r }
        let t: [c_long; 2] = [0, left as c_long * 1000]; syscall(FUTEX, &l.want as *const AtomicU32, 0 as c_long, from as c_long, t.as_ptr(), 0 as c_long, 0 as c_long); }
}
