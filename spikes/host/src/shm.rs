//! What the two processes share: one block of audio and the words they wake each other on.
//! The words are futexes (`os_sync_wait_on_address`, macOS 14.4): a wait is on the memory
//! itself, so it crosses the processes, takes a deadline, and a wake allocates nothing.

use std::cell::UnsafeCell;
use std::ffi::CString;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::SeqCst};

pub const MAX_BLOCK: usize = 4096;

#[repr(C)]
pub struct Shared {
    /// The block the host asks for: one more for every block.
    pub req: AtomicU32,
    /// The block the helper has done.
    pub done: AtomicU32,
    /// Whether each side sleeps on its word, so the other only makes the call when it must.
    pub helper_parked: AtomicU32,
    pub host_parked: AtomicU32,
    pub frames: AtomicU32,
    pub quit: AtomicU32,
    /// Whether the helper's audio thread got into the host's workgroup.
    pub joined: AtomicU32,
    _pad: AtomicU32,
    /// When the helper saw the last request and when it had done it, on the clock of `now`.
    pub seen_ns: AtomicU64,
    pub done_ns: AtomicU64,
    l: UnsafeCell<[f32; MAX_BLOCK]>,
    r: UnsafeCell<[f32; MAX_BLOCK]>,
}

impl Shared {
    /// The block's two channels. The protocol is what keeps the sides apart: the host has
    /// them until it asks, the helper until it says it is done.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn block(&self, frames: usize) -> (&mut [f32], &mut [f32]) {
        unsafe { (&mut (&mut *self.l.get())[..frames], &mut (&mut *self.r.get())[..frames]) }
    }
}

/// A mapping of the shared block, made by the host and opened by name in the helper.
pub struct Region {
    ptr: *mut Shared,
    pub name: String,
}

// SAFETY: the mapping lives as long as the region and all in it is atomics or the block.
unsafe impl Send for Region {}
unsafe impl Sync for Region {}

impl Region {
    pub fn create(tag: u32) -> Region {
        let name = format!("/moody-spike-{}-{tag}", std::process::id());
        Self::map(&name, true)
    }

    pub fn open(name: &str) -> Region {
        Self::map(name, false)
    }

    fn map(name: &str, create: bool) -> Region {
        let c = CString::new(name).unwrap();
        let size = size_of::<Shared>();
        // SAFETY: plain POSIX shared memory; a fresh object is all zeroes, which is a valid
        // `Shared`.
        unsafe {
            let flags = if create { libc::O_CREAT | libc::O_EXCL | libc::O_RDWR } else { libc::O_RDWR };
            let fd = libc::shm_open(c.as_ptr(), flags, 0o600 as libc::c_uint);
            assert!(fd >= 0, "shm_open {name}: {}", std::io::Error::last_os_error());
            if create {
                assert_eq!(libc::ftruncate(fd, size as libc::off_t), 0, "ftruncate: {}", std::io::Error::last_os_error());
            }
            let ptr = libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0);
            assert!(ptr != libc::MAP_FAILED, "mmap: {}", std::io::Error::last_os_error());
            libc::close(fd);
            // Its pages are in memory for good before the audio thread first touches them.
            libc::mlock(ptr, size);
            Region { ptr: ptr as *mut Shared, name: name.to_owned() }
        }
    }

    /// Takes the name away: the memory lives on while either side has it mapped.
    pub fn unlink(&self) {
        let c = CString::new(self.name.as_str()).unwrap();
        // SAFETY: a name of ours.
        unsafe { libc::shm_unlink(c.as_ptr()) };
    }
}

impl std::ops::Deref for Region {
    type Target = Shared;
    fn deref(&self) -> &Shared {
        // SAFETY: mapped for the region's life.
        unsafe { &*self.ptr }
    }
}

impl Drop for Region {
    fn drop(&mut self) {
        // SAFETY: the mapping made in `map`.
        unsafe { libc::munmap(self.ptr as *mut libc::c_void, size_of::<Shared>()) };
    }
}

/// Nanoseconds on a clock both processes read the same.
pub fn now() -> u64 {
    // SAFETY: no arguments to get wrong.
    unsafe { clock_gettime_nsec_np(libc::CLOCK_UPTIME_RAW) }
}

fn wake(word: &AtomicU32) {
    // SAFETY: the word is in the shared mapping.
    unsafe { libc::os_sync_wake_by_address_any(word.as_ptr() as *mut libc::c_void, 4, libc::OS_SYNC_WAKE_BY_ADDRESS_SHARED) };
}

/// Sets `word` and wakes the other side if it sleeps on it.
pub fn post(word: &AtomicU32, value: u32, other_parked: &AtomicU32) {
    word.store(value, SeqCst);
    if other_parked.load(SeqCst) != 0 {
        wake(word);
    }
}

/// Waits until `word` is no longer `old`: spinning for `spin_ns`, then asleep until
/// `deadline` (on `now`'s clock; none is for ever, in slices so a quit is seen). Gives what
/// the word became, or none when the deadline passed first.
pub fn wait(word: &AtomicU32, old: u32, parked: &AtomicU32, spin_ns: u64, deadline: Option<u64>) -> Option<u32> {
    let start = now();
    loop {
        let v = word.load(SeqCst);
        if v != old {
            return Some(v);
        }
        let t = now();
        if deadline.is_some_and(|d| t >= d) {
            return None;
        }
        if t - start < spin_ns {
            std::hint::spin_loop();
            continue;
        }
        parked.store(1, SeqCst);
        if word.load(SeqCst) == old {
            let left = deadline.map_or(100_000_000, |d| d - t);
            // SAFETY: the word is in the shared mapping; a wake, a timeout and a spurious
            // return all lead back to the check above.
            unsafe {
                libc::os_sync_wait_on_address_with_timeout(
                    word.as_ptr() as *mut libc::c_void,
                    old as u64,
                    4,
                    libc::OS_SYNC_WAIT_ON_ADDRESS_SHARED,
                    libc::OS_CLOCK_MACH_ABSOLUTE_TIME,
                    left,
                );
            }
        }
        parked.store(0, SeqCst);
        if deadline.is_none() && word.load(SeqCst) == old {
            return None;
        }
    }
}

unsafe extern "C" {
    fn mach_wait_until(deadline: u64) -> libc::c_int;
    fn clock_gettime_nsec_np(clock: libc::clockid_t) -> u64;
}

// libc points at the `mach2` crate for these; a spike takes no crate for two numbers.
#[allow(deprecated)]
fn timebase() -> (u64, u64) {
    let mut tb = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: fills the struct.
    unsafe { libc::mach_timebase_info(&mut tb) };
    (tb.numer as u64, tb.denom as u64)
}

/// Sleeps until `ns` on `now`'s clock.
pub fn sleep_until(ns: u64) {
    let (numer, denom) = timebase();
    // SAFETY: a deadline in mach ticks.
    unsafe { mach_wait_until(ns * denom / numer) };
}

/// Makes this thread a real-time one, as an audio device's thread is: it runs every
/// `period_secs` and must be done within that.
pub fn realtime(period_secs: f64) -> bool {
    let (numer, denom) = timebase();
    let ticks = |secs: f64| (secs * 1e9 * denom as f64 / numer as f64) as u32;
    let mut policy = libc::thread_time_constraint_policy {
        period: ticks(period_secs),
        computation: ticks(period_secs * 0.5),
        constraint: ticks(period_secs),
        preemptible: 1,
    };
    // SAFETY: the policy struct is the one this flavour takes, with its count.
    unsafe {
        libc::thread_policy_set(
            libc::pthread_mach_thread_np(libc::pthread_self()),
            libc::THREAD_TIME_CONSTRAINT_POLICY as libc::thread_policy_flavor_t,
            &mut policy as *mut _ as libc::thread_policy_t,
            libc::THREAD_TIME_CONSTRAINT_POLICY_COUNT,
        ) == 0
    }
}

/// An audio workgroup: how macOS is told that threads work toward a deadline every block,
/// so that it keeps fast cores awake and fast for them. A device's thread is in the
/// device's own; this one is made without a device (`AudioWorkIntervalCreate`).
pub struct Workgroup(pub *mut libc::c_void);

// SAFETY: a workgroup object is made to be shared between the threads that join it.
unsafe impl Send for Workgroup {}
unsafe impl Sync for Workgroup {}

/// What a thread holds while it is in a workgroup.
#[repr(C, align(8))]
pub struct Joined([u8; 64]);

#[link(name = "AudioToolbox", kind = "framework")]
unsafe extern "C" {
    fn AudioWorkIntervalCreate(name: *const libc::c_char, clock: u32, attr: *const libc::c_void) -> *mut libc::c_void;
}

unsafe extern "C" {
    fn os_workgroup_join(wg: *mut libc::c_void, token: *mut Joined) -> libc::c_int;
    fn os_workgroup_leave(wg: *mut libc::c_void, token: *mut Joined);
    fn os_workgroup_interval_start(wg: *mut libc::c_void, start: u64, deadline: u64, data: *mut libc::c_void) -> libc::c_int;
    fn os_workgroup_interval_finish(wg: *mut libc::c_void, data: *mut libc::c_void) -> libc::c_int;
}

impl Workgroup {
    pub fn new() -> Workgroup {
        // SAFETY: a name that lives for the call; the clock is the one `now` reads.
        let wg = unsafe { AudioWorkIntervalCreate(c"moody-spike".as_ptr(), libc::OS_CLOCK_MACH_ABSOLUTE_TIME, std::ptr::null()) };
        assert!(!wg.is_null(), "no workgroup");
        Workgroup(wg)
    }

    /// Puts the calling thread in the workgroup until it `leave`s with what this gives:
    /// a thread must not end while it is in one.
    pub fn join(&self) -> Option<Box<Joined>> {
        let mut token = Box::new(Joined([0; 64]));
        // SAFETY: the token lives until `leave`.
        (unsafe { os_workgroup_join(self.0, &mut *token) } == 0).then_some(token)
    }

    pub fn leave(&self, mut token: Box<Joined>) {
        // SAFETY: the token of this thread's `join`.
        unsafe { os_workgroup_leave(self.0, &mut *token) };
    }

    /// Says that a block's work starts now and is due at `deadline`, both on `now`'s clock.
    pub fn start(&self, start: u64, deadline: u64) {
        let (numer, denom) = timebase();
        // SAFETY: the workgroup is live; the times are in mach ticks as it was made for.
        unsafe { os_workgroup_interval_start(self.0, start * denom / numer, deadline * denom / numer, std::ptr::null_mut()) };
    }

    pub fn finish(&self) {
        // SAFETY: after a `start` on this thread.
        unsafe { os_workgroup_interval_finish(self.0, std::ptr::null_mut()) };
    }
}
