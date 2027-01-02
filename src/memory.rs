//! The memory of the computer: how much is left, and what happens when none
//! is. A program that asks for memory and gets none is ended by Rust at once,
//! without a word. Here it waits a moment, since other programs give memory
//! back and Windows enlarges its paging file while it is asked; if there is
//! still none, it says so before it closes.
use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, AtomicPtr, Ordering::*},
    },
    time::Duration,
};

/// Megabytes the computer can still lend and has in all. On Windows, what
/// all the programs may ask for together, with the paging file: the limit
/// that ends them.
pub fn left() -> Option<[u64; 2]> {
    #[cfg(windows)]
    return windows::left();
    #[cfg(target_os = "linux")]
    {
        let all = std::fs::read_to_string("/proc/meminfo").ok()?;
        let field = |key: &str| -> Option<u64> {
            let line = all.lines().find_map(|l| l.strip_prefix(key))?;
            Some(line.split_whitespace().next()?.parse::<u64>().ok()? / 1024)
        };
        let swap = |key| field(key).unwrap_or(0);
        Some([
            field("MemAvailable:")? + swap("SwapFree:"),
            field("MemTotal:")? + swap("SwapTotal:"),
        ])
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    None
}
/// Less than this is little: a map with many units takes as much again.
pub const LITTLE: u64 = 1024;
/// Whether to go on saying that little memory is left, having said it: the
/// warning does not come and go around one number.
pub fn little(free: u64, said: bool) -> bool {
    free < if said { LITTLE + LITTLE / 4 } else { LITTLE }
}
/// Whether the computer lends `needed` megabytes now. On Windows they are
/// asked for and given back, since it can enlarge its paging file for them.
pub fn room_for(needed: u64) -> bool {
    match left() {
        Some([free, _]) if free < needed => {
            #[cfg(windows)]
            return windows::lends(needed);
            #[cfg(not(windows))]
            false
        }
        _ => true,
    }
}

/// The game's allocator: the system's, that does not fail in silence.
pub struct Careful;
/// Kept aside for the last words.
const RESERVE: Layout = match Layout::from_size_align(16 << 20, 4096) {
    Ok(l) => l,
    Err(_) => panic!(),
};
static RESERVED: AtomicPtr<u8> = AtomicPtr::new(std::ptr::null_mut());
static OVER: AtomicBool = AtomicBool::new(false);
/// What is told, in the player's language, and who writes it down.
static WORDS: Mutex<String> = Mutex::new(String::new());
static LAST: OnceLock<fn(&str)> = OnceLock::new();
/// A request larger than any the game makes is a mistake in some file, and
/// its reader answers for it.
const ABSURD: usize = 1 << 30;

/// Sets aside the memory for the last words; `write` notes them in the
/// journal without waiting for anyone.
pub fn prepare(write: fn(&str)) {
    if LAST.set(write).is_ok() {
        // SAFETY: a layout of more than zero bytes, written whole so that it
        // is really the game's.
        unsafe {
            let p = System.alloc(RESERVE);
            if !p.is_null() {
                p.write_bytes(1, RESERVE.size());
                RESERVED.store(p, SeqCst);
            }
        }
    }
}
/// The words for the player, again whenever the language changes.
pub fn set_words(text: String) {
    if let Ok(mut words) = WORDS.lock() {
        *words = text;
    }
}

/// Asks again for a while; then the game is over.
#[cold]
fn insist(size: usize, ask: impl Fn() -> *mut u8) -> *mut u8 {
    // Before the game has begun, and for what no computer has, as always.
    if size >= ABSURD || LAST.get().is_none() {
        return std::ptr::null_mut();
    }
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(50));
        let p = ask();
        if !p.is_null() {
            return p;
        }
    }
    if OVER.swap(true, SeqCst) {
        // Another thread is telling it: a little of the reserve may be left.
        let p = ask();
        if p.is_null() {
            loop {
                std::thread::sleep(Duration::from_secs(1));
            }
        }
        return p;
    }
    let reserve = RESERVED.swap(std::ptr::null_mut(), SeqCst);
    if !reserve.is_null() {
        // SAFETY: allocated in `prepare` with this layout, and taken once.
        unsafe { System.dealloc(reserve, RESERVE) };
    }
    if let Some(write) = LAST.get() {
        let [free, all] = left().unwrap_or_default();
        write(&format!(
            "closed: no memory for {} KB more, {free} MB of {all} left",
            size / 1024
        ));
    }
    let words = WORDS.try_lock().map(|w| w.clone()).unwrap_or_default();
    farewell(&words);
}
fn farewell(words: &str) -> ! {
    #[cfg(windows)]
    windows::farewell(words);
    #[cfg(not(windows))]
    {
        eprintln!("{words}");
        crate::picker::error(words);
        std::process::exit(EXIT);
    }
}
/// The code the game ends with.
pub const EXIT: i32 = 103;

// SAFETY: every call goes to the system's allocator with what it was given.
unsafe impl GlobalAlloc for Careful {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(l) };
        if p.is_null() {
            return insist(l.size(), || unsafe { System.alloc(l) });
        }
        p
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        let p = unsafe { System.alloc_zeroed(l) };
        if p.is_null() {
            return insist(l.size(), || unsafe { System.alloc_zeroed(l) });
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        let new = unsafe { System.realloc(p, l, size) };
        if new.is_null() {
            // The old block is still whole after a refusal.
            return insist(size, || unsafe { System.realloc(p, l, size) });
        }
        new
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    /// `MEMORYSTATUSEX`.
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        length: u32,
        load: u32,
        total: u64,
        free: u64,
        total_page_file: u64,
        free_page_file: u64,
        total_virtual: u64,
        free_virtual: u64,
        free_extended: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
        fn VirtualAlloc(at: *mut c_void, size: usize, kind: u32, protect: u32) -> *mut c_void;
        fn VirtualFree(at: *mut c_void, size: usize, kind: u32) -> i32;
        fn GetCurrentProcess() -> *mut c_void;
        fn TerminateProcess(process: *mut c_void, code: u32) -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            window: *mut c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    pub fn left() -> Option<[u64; 2]> {
        let mut s = Status {
            length: size_of::<Status>() as u32,
            ..Default::default()
        };
        // SAFETY: a structure of the length it says.
        (unsafe { GlobalMemoryStatusEx(&mut s) } != 0)
            .then(|| [s.free_page_file >> 20, s.total_page_file >> 20])
    }
    pub fn lends(megabytes: u64) -> bool {
        for attempt in 0..8 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            // SAFETY: MEM_RESERVE | MEM_COMMIT of new pages, never touched,
            // then MEM_RELEASE of the same.
            unsafe {
                let p = VirtualAlloc(
                    std::ptr::null_mut(),
                    (megabytes as usize) << 20,
                    0x3000,
                    0x04,
                );
                if !p.is_null() {
                    VirtualFree(p, 0, 0x8000);
                    return true;
                }
            }
        }
        false
    }
    pub fn farewell(words: &str) -> ! {
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, caption) = (wide(words), wide("ReTzar"));
        // SAFETY: two strings that end in zero. An error over every window,
        // the game's own included. The process ends without the farewells of
        // its threads, which would want memory too.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                caption.as_ptr(),
                0x10 | 0x1_0000 | 0x4_0000,
            );
            TerminateProcess(GetCurrentProcess(), super::EXIT as u32);
        }
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_warning_does_not_come_and_go() {
        assert!(!little(LITTLE, false));
        assert!(little(LITTLE - 1, false));
        assert!(little(LITTLE + 10, true));
        assert!(!little(LITTLE * 2, true));
    }
    #[test]
    fn a_request_that_fails_is_made_again() {
        // Without `prepare` the refusal goes back at once.
        assert!(insist(10, || panic!("asked again")).is_null());
        assert!(insist(ABSURD, || panic!("asked again")).is_null());
    }
    #[cfg(any(windows, target_os = "linux"))]
    #[test]
    fn the_computer_says_what_it_has_left() {
        let [free, all] = left().unwrap();
        assert!(free > 0 && all >= free);
        assert!(room_for(1));
        assert!(!room_for(1 << 30));
    }
}
