//! N41: threads, monitors, wait events, atomics and thread statics: what the
//! corlib's `System.Threading` (Threading.bf, Interlocked.bf) calls.
//!
//! All of it is Rust's `std::thread` and `std::sync`, so a static musl program
//! (no `dlopen`) has it too. A handle is a leaked `Arc`. Every call takes its
//! own reference first, so an object may be given up by one thread while
//! another is still on its way out of a call on it: `WaitFor` returns, the
//! waiter deletes the event, and the thread inside `Set` still has it.

use std::sync::atomic::{AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A lock that another thread's panic can't poison (no panic may cross into
/// Beef code; what is guarded here is whole between statements).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Wait on `cv` until `ready`, at most `ms` milliseconds (negative: for
/// ever). The deadline is worked out once, so that being woken for nothing
/// doesn't start the wait again.
fn wait_until<'a, T>(
    cv: &Condvar,
    mut g: MutexGuard<'a, T>,
    ms: i32,
    mut ready: impl FnMut(&mut T) -> bool,
) -> (MutexGuard<'a, T>, bool) {
    let deadline = (ms >= 0).then(|| Instant::now() + Duration::from_millis(ms as u64));
    loop {
        if ready(&mut g) {
            return (g, true);
        }
        g = match deadline {
            None => cv.wait(g).unwrap_or_else(|e| e.into_inner()),
            Some(d) => {
                let left = d.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    return (g, false);
                }
                cv.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner()).0
            }
        };
    }
}

fn give<T>(v: T) -> i64 {
    Arc::into_raw(Arc::new(v)) as i64
}

/// The object of a handle, with a reference of its own.
///
/// # Safety
/// `h` must come from [`give`] of the same `T` and not have been released.
unsafe fn take<T>(h: i64) -> Arc<T> {
    let p = h as *const T;
    unsafe {
        Arc::increment_strong_count(p);
        Arc::from_raw(p)
    }
}

/// # Safety
/// As [`take`]; the handle must not be used again.
unsafe fn release<T>(h: i64) {
    if h != 0 {
        drop(unsafe { Arc::from_raw(h as *const T) });
    }
}

// ── Threads ───────────────────────────────────────────────────────── //

#[derive(Default)]
struct ThreadState {
    /// 0 not started, 1 running, 2 done.
    phase: u8,
    background: bool,
}

struct Thread {
    id: u64,
    state: Mutex<ThreadState>,
    done: Condvar,
}

/// The running threads that the program waits for at its end.
static LIVE: Mutex<usize> = Mutex::new(0);
static NONE_LIVE: Condvar = Condvar::new();

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
thread_local! {
    static MY_ID: core::cell::Cell<u64> = const { core::cell::Cell::new(0) };
}

/// This thread's number (a small one, given at its first use). Never 0.
fn my_id() -> u64 {
    MY_ID.with(|m| {
        if m.get() == 0 {
            m.set(NEXT_ID.fetch_add(1, SeqCst));
        }
        m.get()
    })
}

fn live(add: bool) {
    let mut n = lock(&LIVE);
    if add {
        *n += 1;
    } else {
        *n -= 1;
        if *n == 0 {
            NONE_LIVE.notify_all();
        }
    }
}

/// A thread that has not started.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_thread_new() -> i64 {
    give(Thread { id: NEXT_ID.fetch_add(1, SeqCst), state: Mutex::default(), done: Condvar::new() })
}

/// Pointers that go to the new thread.
struct Entry(extern "C" fn(*mut u8, *mut u8), *mut u8);
// SAFETY: the corlib hands the thread object over to the thread it starts.
unsafe impl Send for Entry {}

/// The stack of a thread whose program asked for none in particular. The main
/// thread's is as large on macOS and Linux; only the pages touched are used.
const DEFAULT_STACK: usize = 8 << 20;

/// Run `proc(arg)` on a new thread: 1, 0 when it was started already or the
/// system has no thread to give, -1 while the compiler runs a method.
///
/// `proc` is a Beef static method, which is called as a function value is:
/// with its target, here null, last.
///
/// # Safety
/// `h` must come from [`newbf_thread_new`]; `proc` and `arg` must stay valid
/// until the thread is done.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_run(
    h: i64,
    proc: extern "C" fn(*mut u8, *mut u8),
    arg: *mut u8,
    stack: i64,
) -> i32 {
    if crate::crash_dump::runs_comptime() {
        // The compiler's sandbox catches a fault on its own thread only.
        return -1;
    }
    let t: Arc<Thread> = unsafe { take(h) };
    {
        let mut s = lock(&t.state);
        if s.phase != 0 {
            return 0;
        }
        s.phase = 1;
        if !s.background {
            live(true);
        }
    }
    let entry = Entry(proc, arg);
    let mine = t.clone();
    let size = if stack <= 0 { DEFAULT_STACK } else { (stack as usize).max(64 << 10) };
    let started = std::thread::Builder::new().stack_size(size).spawn(move || {
        let entry = entry;
        MY_ID.with(|m| m.set(mine.id));
        // Before any Beef code, so that this thread's faults are reported.
        let _stack = crate::crash_dump::ThreadSignalStack::new();
        entry.0(entry.1, core::ptr::null_mut());
        finish(&mine);
    });
    if started.is_err() {
        finish(&t);
        return 0;
    }
    1
}

fn finish(t: &Thread) {
    let mut s = lock(&t.state);
    s.phase = 2;
    let counted = !s.background;
    t.done.notify_all();
    drop(s);
    if counted {
        live(false);
    }
}

/// Wait for a thread to be done, at most `ms` milliseconds (negative: for
/// ever): 1 when it is done. One that was never started has nothing to wait
/// for (as upstream).
///
/// # Safety
/// `h` must be a thread's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_join(h: i64, ms: i32) -> i32 {
    let t: Arc<Thread> = unsafe { take(h) };
    let g = lock(&t.state);
    wait_until(&t.done, g, ms, |s| s.phase != 1).1 as i32
}

/// # Safety
/// `h` must be a thread's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_alive(h: i64) -> i32 {
    let t: Arc<Thread> = unsafe { take(h) };
    let alive = lock(&t.state).phase == 1;
    alive as i32
}

/// A thread's number; with no handle, the calling thread's.
///
/// # Safety
/// `h` must be 0 or a thread's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_id(h: i64) -> i64 {
    if h == 0 {
        return my_id() as i64;
    }
    unsafe { take::<Thread>(h) }.id as i64
}

/// Whether the program may end while the thread runs.
///
/// # Safety
/// `h` must be a thread's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_background(h: i64, background: i32) {
    let t: Arc<Thread> = unsafe { take(h) };
    let mut s = lock(&t.state);
    let background = background != 0;
    if s.background != background {
        s.background = background;
        if s.phase == 1 {
            live(!background);
        }
    }
}

/// # Safety
/// `h` must be 0 or a thread's handle, not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_release(h: i64) {
    unsafe { release::<Thread>(h) };
}

#[unsafe(no_mangle)]
pub extern "C" fn newbf_thread_yield() {
    std::thread::yield_now();
}

/// Wait for every thread that isn't a background one: called by a program
/// that has threads where its `Main` returns, as upstream's shutdown does.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_threads_wait() {
    let g = lock(&LIVE);
    let _ = wait_until(&NONE_LIVE, g, -1, |n| *n == 0);
}

// ── Monitors ──────────────────────────────────────────────────────── //

/// A lock that the thread that holds it may take again.
#[derive(Default)]
struct Monitor {
    /// The holder's number (0: none) and how many times it has it.
    held: Mutex<(u64, u64)>,
    free: Condvar,
}

#[unsafe(no_mangle)]
pub extern "C" fn newbf_monitor_new() -> i64 {
    give(Monitor::default())
}

/// Take a monitor, waiting at most `ms` milliseconds (negative: for ever):
/// 1 when it was taken.
///
/// # Safety
/// `h` must be a monitor's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_monitor_enter(h: i64, ms: i32) -> i32 {
    let m: Arc<Monitor> = unsafe { take(h) };
    let me = my_id();
    let g = lock(&m.held);
    wait_until(&m.free, g, ms, |held| {
        if held.0 != 0 && held.0 != me {
            return false;
        }
        *held = (me, held.1 + 1);
        true
    })
    .1 as i32
}

/// Give a monitor up once: 1, or 0 when this thread doesn't hold it.
///
/// # Safety
/// `h` must be a monitor's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_monitor_exit(h: i64) -> i32 {
    let m: Arc<Monitor> = unsafe { take(h) };
    let mut held = lock(&m.held);
    if held.0 != my_id() {
        return 0;
    }
    held.1 -= 1;
    if held.1 == 0 {
        held.0 = 0;
        m.free.notify_one();
    }
    1
}

/// # Safety
/// `h` must be 0 or a monitor's handle, not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_monitor_release(h: i64) {
    unsafe { release::<Monitor>(h) };
}

// ── Wait events ───────────────────────────────────────────────────── //

#[derive(Default)]
struct Event {
    /// Set, and whether it stays so until `Reset` (else the first waiter
    /// takes it).
    state: Mutex<(bool, bool)>,
    changed: Condvar,
}

/// # Safety
/// None: no pointers.
#[unsafe(no_mangle)]
pub extern "C" fn newbf_event_new(set: i32) -> i64 {
    give(Event { state: Mutex::new((set != 0, set != 0)), changed: Condvar::new() })
}

/// # Safety
/// `h` must be an event's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_event_set(h: i64, stays: i32) {
    let e: Arc<Event> = unsafe { take(h) };
    let mut s = lock(&e.state);
    s.0 = true;
    s.1 |= stays != 0;
    if s.1 {
        e.changed.notify_all();
    } else {
        e.changed.notify_one();
    }
}

/// # Safety
/// `h` must be an event's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_event_reset(h: i64) {
    let e: Arc<Event> = unsafe { take(h) };
    *lock(&e.state) = (false, false);
}

/// 1 when the event was set within `ms` milliseconds (negative: no limit).
///
/// # Safety
/// `h` must be an event's handle.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_event_wait(h: i64, ms: i32) -> i32 {
    let e: Arc<Event> = unsafe { take(h) };
    let g = lock(&e.state);
    wait_until(&e.changed, g, ms, |s| {
        let set = s.0;
        if set && !s.1 {
            s.0 = false;
        }
        set
    })
    .1 as i32
}

/// # Safety
/// `h` must be 0 or an event's handle, not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_event_release(h: i64) {
    unsafe { release::<Event>(h) };
}

// ── Atomics ───────────────────────────────────────────────────────── //
//
// One function for each shape, by the size in bytes (1, 2, 4 or 8). The value
// comes and goes in the low bytes of an i64. All are sequentially consistent,
// which every weaker order a program asks for allows.

macro_rules! sized {
    ($p:expr, $size:expr, |$a:ident: $t:ident| $body:expr) => {
        // SAFETY: the corlib passes the address of a live variable of `size`
        // bytes, aligned as its type is.
        unsafe {
            match $size {
                1 => { type $t = u8; let $a = AtomicU8::from_ptr($p as *mut u8); $body }
                2 => { type $t = u16; let $a = AtomicU16::from_ptr($p as *mut u16); $body }
                4 => { type $t = u32; let $a = AtomicU32::from_ptr($p as *mut u32); $body }
                _ => { type $t = u64; let $a = AtomicU64::from_ptr($p as *mut u64); $body }
            }
        }
    };
}

/// # Safety
/// `p` must point to `size` readable bytes, aligned to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_atomic_load(p: *mut u8, size: i32) -> i64 {
    sized!(p, size, |a: T| { let v: T = a.load(SeqCst); v as i64 })
}

/// # Safety
/// `p` must point to `size` writable bytes, aligned to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_atomic_store(p: *mut u8, size: i32, v: i64) {
    sized!(p, size, |a: T| a.store(v as T, SeqCst))
}

/// Store `v` if the variable holds `want`; what it held.
///
/// # Safety
/// `p` must point to `size` writable bytes, aligned to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_atomic_cas(p: *mut u8, size: i32, want: i64, v: i64) -> i64 {
    sized!(p, size, |a: T| match a.compare_exchange(want as T, v as T, SeqCst, SeqCst) {
        Ok(old) | Err(old) => old as i64,
    })
}

/// What [`newbf_atomic_rmw`] does with the old value and the new one. The
/// numbers are in Interlocked.bf too.
fn combine(op: i32, size: i32, old: i64, v: i64) -> i64 {
    // The low `size` bytes, with or without the sign.
    let shift = 64 - 8 * size.clamp(1, 8) as u32;
    let signed = |x: i64| (x << shift) >> shift;
    let unsigned = |x: i64| ((x as u64) << shift) >> shift;
    let float = |f: fn(f64, f64) -> f64, g: fn(f32, f32) -> f32| {
        if size == 4 {
            g(f32::from_bits(old as u32), f32::from_bits(v as u32)).to_bits() as i64
        } else {
            f(f64::from_bits(old as u64), f64::from_bits(v as u64)).to_bits() as i64
        }
    };
    match op {
        0 => v,
        1 => old.wrapping_add(v),
        2 => old.wrapping_sub(v),
        3 => old & v,
        4 => !(old & v),
        5 => old | v,
        6 => old ^ v,
        7 => if signed(v) > signed(old) { v } else { old },
        8 => if signed(v) < signed(old) { v } else { old },
        9 => if unsigned(v) > unsigned(old) { v } else { old },
        10 => if unsigned(v) < unsigned(old) { v } else { old },
        11 => float(|a, b| a + b, |a, b| a + b),
        _ => float(|a, b| a - b, |a, b| a - b),
    }
}

/// Replace the variable by `combine(op, old, v)` in one step; what it held.
///
/// # Safety
/// `p` must point to `size` writable bytes, aligned to it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_atomic_rmw(p: *mut u8, size: i32, op: i32, v: i64) -> i64 {
    sized!(p, size, |a: T| match op {
        0 => a.swap(v as T, SeqCst) as i64,
        1 => a.fetch_add(v as T, SeqCst) as i64,
        2 => a.fetch_sub(v as T, SeqCst) as i64,
        _ => match a.fetch_update(SeqCst, SeqCst, |old| Some(combine(op, size, old as i64, v) as T)) {
            Ok(old) | Err(old) => old as i64,
        },
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn newbf_atomic_fence() {
    std::sync::atomic::fence(SeqCst);
}

// ── Thread statics ────────────────────────────────────────────────── //

thread_local! {
    /// This thread's copies of the `[ThreadStatic]` variables it has used, by
    /// the address of the program's own.
    static STATICS: core::cell::RefCell<std::collections::HashMap<usize, Box<[u128]>>> =
        core::cell::RefCell::new(std::collections::HashMap::new());
}

/// The calling thread's copy of the `size` bytes at `p`. The first call on a
/// thread makes it, from the variable's initial value: no thread writes to
/// the variable itself.
///
/// # Safety
/// `p` must be a `[ThreadStatic]` global of `size` bytes, which nothing
/// writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn newbf_thread_static(p: *mut u8, size: i64) -> *mut u8 {
    STATICS
        .try_with(|s| {
            s.borrow_mut()
                .entry(p as usize)
                .or_insert_with(|| {
                    let mut b = vec![0u128; (size.max(1) as usize).div_ceil(16)].into_boxed_slice();
                    // SAFETY: the caller's contract; `b` has room for `size`.
                    unsafe { core::ptr::copy_nonoverlapping(p, b.as_mut_ptr().cast(), size.max(0) as usize) };
                    b
                })
                .as_mut_ptr()
                .cast()
        })
        // Only a destructor of this thread's own, after its Beef code.
        .unwrap_or(p)
}

/// `(symbol, address)` of them all, for a JIT host.
pub(crate) fn symbols() -> Vec<(&'static str, usize)> {
    macro_rules! list {
        ($($f:ident),* $(,)?) => { vec![$((stringify!($f), $f as *const () as usize)),*] };
    }
    list![
        newbf_thread_new,
        newbf_thread_run,
        newbf_thread_join,
        newbf_thread_alive,
        newbf_thread_id,
        newbf_thread_background,
        newbf_thread_release,
        newbf_thread_yield,
        newbf_threads_wait,
        newbf_thread_static,
        newbf_monitor_new,
        newbf_monitor_enter,
        newbf_monitor_exit,
        newbf_monitor_release,
        newbf_event_new,
        newbf_event_set,
        newbf_event_reset,
        newbf_event_wait,
        newbf_event_release,
        newbf_atomic_load,
        newbf_atomic_store,
        newbf_atomic_cas,
        newbf_atomic_rmw,
        newbf_atomic_fence,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn count(arg: *mut u8, _: *mut u8) {
        // Every kind of table the runtime shares: the memory guard, the
        // console, the clock, the monitor, the statics.
        let (m, n) = unsafe { *(arg as *const (i64, i64)) };
        for i in 0..2000u64 {
            let g = crate::guard::tests::one_block(i as usize % 200 + 1);
            assert!(g, "a block another thread owns");
            unsafe {
                assert_eq!(newbf_monitor_enter(m, -1), 1);
                assert_eq!(newbf_monitor_enter(m, 0), 1, "the holder may take it again");
                let p = n as *mut u64;
                *p += 1;
                newbf_monitor_exit(m);
                newbf_monitor_exit(m);
                let s = newbf_thread_static(&raw const ZERO as *mut u8, 8) as *mut u64;
                assert_eq!(*s, i);
                *s += 1;
            }
        }
    }
    static ZERO: u64 = 0;

    #[test]
    fn many_threads_share_the_runtime() {
        let _g = crate::guard::tests::MODE_TEST_LOCK.lock().unwrap();
        let mut n = 0u64;
        let m = newbf_monitor_new();
        let arg = (m, &raw mut n as i64);
        let ts: Vec<i64> = (0..8)
            .map(|_| {
                let t = newbf_thread_new();
                unsafe {
                    assert_eq!(newbf_thread_run(t, count, &raw const arg as *mut u8, 0), 1);
                    assert_eq!(newbf_thread_run(t, count, core::ptr::null_mut(), 0), 0, "started once");
                }
                t
            })
            .collect();
        for &t in &ts {
            unsafe {
                assert_eq!(newbf_thread_join(t, -1), 1);
                assert_eq!(newbf_thread_join(t, 0), 1);
                assert_eq!(newbf_thread_alive(t), 0);
                newbf_thread_release(t);
            }
        }
        newbf_threads_wait();
        assert_eq!(unsafe { newbf_monitor_exit(m) }, 0, "this thread never took it");
        unsafe { newbf_monitor_release(m) };
        assert_eq!(n, 16000);
        crate::guard::reset();
    }

    #[test]
    fn an_event_lets_one_or_all_through() {
        let e = newbf_event_new(0);
        unsafe {
            assert_eq!(newbf_event_wait(e, 5), 0);
            newbf_event_set(e, 0);
            assert_eq!(newbf_event_wait(e, 0), 1);
            assert_eq!(newbf_event_wait(e, 0), 0, "the first waiter took it");
            newbf_event_set(e, 1);
            assert_eq!(newbf_event_wait(e, 0), 1);
            assert_eq!(newbf_event_wait(e, -1), 1, "it stays");
            newbf_event_reset(e);
            assert_eq!(newbf_event_wait(e, 0), 0);
            newbf_event_release(e);
        }
    }

    #[test]
    fn atomics_have_their_size_and_sign() {
        let mut v = [0xFFu8, 0xFF, 1, 0];
        let p = v.as_mut_ptr();
        unsafe {
            assert_eq!(newbf_atomic_rmw(p, 1, 1, 1), 0xFF);
            assert_eq!(v, [0, 0xFF, 1, 0], "an int8 wraps in its own byte");
            let mut s = -5i16;
            newbf_atomic_rmw(&raw mut s as *mut u8, 2, 7, 3);
            assert_eq!(s, 3, "signed max");
            newbf_atomic_rmw(&raw mut s as *mut u8, 2, 9, -1);
            assert_eq!(s, -1, "unsigned max");
            let mut f = 1.5f32;
            newbf_atomic_rmw(&raw mut f as *mut u8, 4, 11, 2.25f32.to_bits() as i64);
            assert_eq!(f, 3.75);
            let mut q = 7u64;
            assert_eq!(newbf_atomic_cas(&raw mut q as *mut u8, 8, 6, 9), 7);
            assert_eq!(q, 7);
            assert_eq!(newbf_atomic_cas(&raw mut q as *mut u8, 8, 7, 9), 7);
            assert_eq!(newbf_atomic_load(&raw mut q as *mut u8, 8), 9);
        }
    }
}
