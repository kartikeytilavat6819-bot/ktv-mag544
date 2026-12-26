// What ktv-ui and ktv-lane say to each other, in shared memory (/run/ktv-lane).
// want = what ktv-ui wants on the screen: a counter * 8 + the number of a list (0 = nothing yet, 1-3 = its three pictures, 4 = layer off); shown = the want
// that went out last; drawing = ktv-ui is about to finish a picture; lost = how often the display was set up anew (cable, resolution), which switches
// the layer off; failed = how often the display said no; alive counts screen refreshes; wait = how long after a refresh ktv-lane waits for a picture (µs).
use std::sync::atomic::AtomicU32;
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct Prop { pub obj: u32, pub id: u32, pub val: u64 }
#[repr(C)] pub struct Lane { pub magic: AtomicU32, pub alive: AtomicU32, pub want: AtomicU32, pub shown: AtomicU32, pub drawing: AtomicU32, pub lost: AtomicU32, pub failed: AtomicU32, pub errno: AtomicU32, pub wait: AtomicU32, pub spare: [AtomicU32; 7], pub lists: [[Prop; 16]; 5] }
pub const MAGIC: u32 = 0x4B54_5632; pub const SIZE: usize = 4096; pub const FILE: &std::ffi::CStr = c"/run/ktv-lane";
#[cfg(target_arch = "arm")] pub const FUTEX: std::ffi::c_long = 240;
#[cfg(not(target_arch = "arm"))] pub const FUTEX: std::ffi::c_long = 202;
