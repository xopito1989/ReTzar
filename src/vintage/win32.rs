//! The functions of Windows the program calls, as far as it needs them.
use super::{
    cpu::{EAX, EBP, EBX, EDI, ESI, ESP},
    machine::{Done, Machine, Message, Open, SCRATCH, Window},
};
use std::sync::Arc;

const NOT_FOUND: u32 = 2;
const BAD_HANDLE: u32 = 0xffff_ffff;
const MODULE: u32 = 0x40_0000;
const PEEK_REMOVE: u32 = 1;
const FOLDER: &str = "C:\\TZAR";
/// Real time goes on this much, in microseconds, when the program does
/// nothing but ask for it.
const PATIENCE: u32 = 16;

const WM_TIMER: u32 = 0x113;

/// A path of the program, from the folder of the game and in capitals.
fn inside(path: &str) -> String {
    let mut p = path.trim().to_ascii_uppercase().replace('/', "\\");
    if let Some(rest) = p.strip_prefix(FOLDER) {
        p = rest.into();
    }
    let mut out: Vec<&str> = Vec::new();
    for part in p.split('\\') {
        match part {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out.join("\\")
}
/// Whether `name` fits a pattern with `*` and `?`, both in capitals.
fn fits(pattern: &[u8], name: &[u8]) -> bool {
    match (pattern.first(), name.first()) {
        (None, None) => true,
        (Some(b'*'), _) => {
            fits(&pattern[1..], name) || !name.is_empty() && fits(pattern, &name[1..])
        }
        (Some(b'?'), Some(_)) => fits(&pattern[1..], &name[1..]),
        (Some(a), Some(b)) if a == b => fits(&pattern[1..], &name[1..]),
        _ => false,
    }
}

impl Machine {
    fn file(&self, path: &str) -> Option<Arc<Vec<u8>>> {
        let p = inside(path);
        self.sys
            .written
            .get(&p)
            .cloned()
            .or_else(|| self.files.read(&p))
    }
    fn is_folder(&self, path: &str) -> bool {
        let p = inside(path);
        let (up, name) = p.rsplit_once('\\').unwrap_or(("", &p));
        p.is_empty()
            || (self.files.list(up).iter())
                .any(|(n, folder, _)| *folder && n.eq_ignore_ascii_case(name))
    }
    fn open(&mut self, path: &str, writes: bool, mode: u32) -> u32 {
        let found = self.file(path);
        // CREATE_NEW 1, CREATE_ALWAYS 2, OPEN_EXISTING 3, OPEN_ALWAYS 4,
        // TRUNCATE 5.
        let data = match (mode, found) {
            (2 | 5, _) | (1 | 4, None) => Arc::default(),
            (_, Some(d)) => d,
            (_, None) => {
                self.sys.last_error = NOT_FOUND;
                return BAD_HANDLE;
            }
        };
        let name = inside(path);
        if writes {
            self.sys.written.insert(name.clone(), Arc::clone(&data));
        }
        let h = self.handle();
        self.sys.open.insert(
            h,
            Open {
                name,
                data,
                at: 0,
                writes,
            },
        );
        h
    }
    fn close(&mut self, h: u32) {
        if let Some(o) = self.sys.open.remove(&h)
            && o.writes
        {
            self.sys.written.insert(o.name, o.data);
        }
    }
    fn post(&mut self, window: u32, kind: u32, w: u32, l: u32) {
        self.sys.messages.push_back(Message { window, kind, w, l });
    }
    fn send(&mut self, window: u32, kind: u32, w: u32, l: u32) -> Done<u32> {
        match self.sys.windows.get(&window).map(|w| w.proc) {
            Some(p) if p != 0 => self.call(p, &[window, kind, w, l]),
            _ => Ok(0),
        }
    }
    /// The time in milliseconds, for a program that asks for it.
    fn now(&mut self) -> u32 {
        self.sys.asked += 1;
        if self.sys.asked > PATIENCE {
            self.sys.clock += 1000;
        }
        (self.sys.clock / 1000) as u32
    }
    /// The host's time goes on: the program sees it at its next question.
    pub fn advance(&mut self, micros: u64) {
        self.sys.clock += micros;
        self.sys.asked = 0;
    }
    /// A key goes down or up.
    pub fn key(&mut self, code: u8, down: bool) {
        self.sys.keys[code as usize] = down;
        if let Some(w) = self.sys.windows.keys().next().copied() {
            self.post(
                w,
                if down { 0x100 } else { 0x101 },
                code as u32,
                if down { 1 } else { 0xc000_0001 },
            );
        }
    }
    /// The pointer moves to `at`.
    pub fn point(&mut self, at: [i32; 2]) {
        if at != self.sys.mouse {
            self.sys.mouse = at;
            self.mouse_message(0x200);
        }
    }
    /// The left button goes down or up.
    pub fn click(&mut self, down: bool) {
        self.sys.keys[1] = down;
        self.mouse_message(if down { 0x201 } else { 0x202 });
    }
    fn mouse_message(&mut self, kind: u32) {
        if let Some(w) = self.sys.windows.keys().next().copied() {
            let [x, y] = self.sys.mouse;
            let held = self.sys.keys[1] as u32;
            self.post(w, kind, held, (x as u32 & 0xffff) | (y as u32) << 16);
        }
    }
    fn next_message(&mut self, remove: bool) -> Option<Message> {
        let now = self.sys.clock / 1000;
        if self.sys.messages.is_empty()
            && let Some(t) = self.sys.timers.iter_mut().find(|t| t.3 <= now)
        {
            t.3 = now + t.2 as u64;
            let (window, id, ..) = *t;
            self.post(window, WM_TIMER, id, 0);
        }
        if remove {
            self.sys.messages.pop_front()
        } else {
            self.sys.messages.front().copied()
        }
    }
    fn put_find(&mut self, at: u32, e: &(String, bool, u32)) -> Done<()> {
        self.w32(at, if e.1 { 0x10 } else { 0x20 })?;
        for k in 1..8 {
            self.w32(at + 4 * k, 0)?;
        }
        self.w32(at + 32, e.2)?;
        self.put_text(at + 44, &e.0, 260)?;
        self.put_text(at + 304, "", 14)?;
        Ok(())
    }
    /// A resource by type and name, both a number or a text.
    fn resource(&self, kind: u32, name: u32) -> Done<u32> {
        let root = self.resources;
        let find = |dir: u32, id: u32| -> Done<Option<u32>> {
            let n = self.r32(dir + 12)?;
            let count = (n & 0xffff) + (n >> 16);
            let wanted = (id >> 16 != 0).then(|| self.text(id).to_ascii_uppercase());
            for k in 0..count {
                let (key, to) = (self.r32(dir + 16 + 8 * k)?, self.r32(dir + 20 + 8 * k)?);
                let same = match (&wanted, key >> 31 != 0) {
                    (Some(w), true) => {
                        let at = root + (key & 0x7fff_ffff);
                        let len = self.r32(at)? & 0xffff;
                        let mut t = String::new();
                        for c in 0..len {
                            t.push(self.cpu.mem.r8(at + 2 + 2 * c).unwrap_or(0) as char);
                        }
                        t.eq_ignore_ascii_case(w)
                    }
                    (None, false) => key == id,
                    _ => false,
                };
                if same {
                    return Ok(Some(to));
                }
            }
            Ok(None)
        };
        let Some(a) = find(root, kind)? else {
            return Ok(0);
        };
        let Some(b) = find(root + (a & 0x7fff_ffff), name)? else {
            return Ok(0);
        };
        // The first language.
        let c = self.r32(root + (b & 0x7fff_ffff) + 20)?;
        Ok(root + c)
    }

    /// The function `name`: what it answers and how many arguments it takes.
    pub(super) fn windows_call(&mut self, name: &str) -> Done<(u32, u32)> {
        if let Some(rest) = name.strip_prefix("com:") {
            let (kind, n) = rest.split_once(':').ok_or("method")?;
            return self.com(kind, n.parse().map_err(|_| "method")?);
        }
        let a = [
            self.arg(0)?,
            self.arg(1)?,
            self.arg(2)?,
            self.arg(3)?,
            self.arg(4)?,
            self.arg(5)?,
        ];
        Ok(match name {
            // Memory.
            "HeapCreate" => (self.handle(), 3),
            "HeapDestroy" => (1, 1),
            "HeapAlloc" => {
                let at = self.sys.heap.take(a[2], 16).unwrap_or(0);
                if at != 0 && a[1] & 8 != 0 {
                    self.cpu.mem.slice_mut(at, a[2]).ok_or("heap")?.fill(0);
                }
                (at, 3)
            }
            "HeapFree" => (self.sys.heap.give(a[2]) as u32, 3),
            "HeapSize" => (self.sys.heap.size(a[2]).unwrap_or(BAD_HANDLE), 3),
            "HeapReAlloc" => {
                let old = self.sys.heap.size(a[2]).ok_or("block not known")?;
                let at = self.moved(a[2], old, a[3])?;
                if at != 0 && a[3] > old && a[1] & 8 != 0 {
                    (self.cpu.mem.slice_mut(at + old, a[3] - old))
                        .ok_or("heap")?
                        .fill(0);
                }
                (at, 4)
            }
            "GlobalAlloc" => {
                let at = self.sys.heap.take(a[1], 16).unwrap_or(0);
                if at != 0 {
                    self.cpu.mem.slice_mut(at, a[1]).ok_or("heap")?.fill(0);
                }
                (at, 2)
            }
            "GlobalReAlloc" => {
                let old = self.sys.heap.size(a[0]).ok_or("block not known")?;
                (self.moved(a[0], old, a[1])?, 3)
            }
            "GlobalFree" => {
                self.sys.heap.give(a[0]);
                (0, 1)
            }
            "GlobalLock" | "GlobalHandle" | "LockResource" => (a[0], 1),
            "GlobalUnlock" | "FreeResource" => (0, 1),
            "VirtualAlloc" => {
                if a[0] != 0 {
                    // Pages of a block already reserved.
                    let ok = self.sys.heap.holding(a[0]).is_some();
                    (if ok { a[0] } else { 0 }, 4)
                } else {
                    let len = a[1].next_multiple_of(4096);
                    let at = self.sys.heap.take(len, 4096).unwrap_or(0);
                    if at != 0 {
                        self.cpu.mem.slice_mut(at, len).ok_or("pages")?.fill(0);
                    }
                    (at, 4)
                }
            }
            "VirtualFree" => {
                if a[2] & 0x8000 != 0 {
                    self.sys.heap.give(a[0]);
                } else if let Some(p) = self.cpu.mem.slice_mut(a[0], a[1]) {
                    p.fill(0);
                }
                (1, 3)
            }
            "VirtualQuery" => {
                let (from, size) = self.sys.heap.holding(a[0]).unwrap_or((a[0] & !0xfff, 4096));
                for (n, v) in [a[0] & !0xfff, from, 4, size, 0x1000, 4, 0x2_0000]
                    .into_iter()
                    .enumerate()
                {
                    self.w32(a[1] + 4 * n as u32, v)?;
                }
                (28, 3)
            }
            "IsBadReadPtr" | "IsBadWritePtr" => {
                (self.cpu.mem.slice(a[0], a[1]).is_none() as u32, 2)
            }
            "IsBadCodePtr" => (0, 1),
            "GlobalMemoryStatus" => {
                let v = [
                    32,
                    30,
                    128 << 20,
                    90 << 20,
                    256 << 20,
                    200 << 20,
                    0x7fff_0000,
                    0x7000_0000,
                ];
                for (n, v) in v.into_iter().enumerate() {
                    self.w32(a[0] + 4 * n as u32, v)?;
                }
                (0, 1)
            }

            // Threads: only the first runs.
            "InitializeCriticalSection"
            | "EnterCriticalSection"
            | "LeaveCriticalSection"
            | "DeleteCriticalSection" => (0, 1),
            "CreateEventA" => (self.handle(), 4),
            "SetEvent" | "ResetEvent" | "ReleaseMutex" => (1, 1),
            "CreateMutexA" => {
                self.sys.last_error = 0;
                (self.handle(), 3)
            }
            "CreateThread" => {
                let id = self.handle();
                if a[5] != 0 {
                    self.w32(a[5], id)?;
                }
                (id, 6)
            }
            "ResumeThread" | "SuspendThread" => (0, 1),
            "TerminateThread" | "SetThreadPriority" => (1, 2),
            "WaitForMultipleObjects" => (0x102, 4),
            "GetCurrentThread" => (0xffff_fffe, 0),
            "GetCurrentThreadId" => (1, 0),
            "GetCurrentProcess" => (0xffff_ffff, 0),
            "Sleep" => {
                self.sys.clock += a[0].min(1000) as u64 * 1000;
                (0, 1)
            }
            "ExitProcess" => {
                self.sys.quit = true;
                (0, 1)
            }
            "TerminateProcess" => {
                self.sys.quit = true;
                (1, 2)
            }

            // Errors and exceptions.
            "GetLastError" => (self.sys.last_error, 0),
            "SetLastError" => {
                self.sys.last_error = a[0];
                (0, 1)
            }
            "SetUnhandledExceptionFilter" => (std::mem::replace(&mut self.sys.filter, a[0]), 1),
            "UnhandledExceptionFilter" => return Err("unhandled exception".into()),
            "RtlUnwind" => {
                self.unwind(a[0], a[2])?;
                (a[3], 4)
            }

            // Time.
            "GetTickCount" => (self.now(), 0),
            "QueryPerformanceFrequency" => {
                self.w32(a[0], 1_000_000)?;
                self.w32(a[0] + 4, 0)?;
                (1, 1)
            }
            "QueryPerformanceCounter" => {
                self.now();
                let t = self.sys.clock;
                self.w32(a[0], t as u32)?;
                self.w32(a[0] + 4, (t >> 32) as u32)?;
                (1, 1)
            }
            // A fixed day: nothing of the program may depend on today's.
            "GetSystemTime" | "GetLocalTime" => {
                for (n, v) in [2002 | 3 << 16, 6 | 2 << 16, 12, 0].into_iter().enumerate() {
                    self.w32(a[0] + 4 * n as u32, v)?;
                }
                (0, 1)
            }
            "GetSystemTimeAsFileTime" => {
                self.w32(a[0], 0)?;
                self.w32(a[0] + 4, 0x01c1_c000)?;
                (0, 1)
            }
            "GetTimeZoneInformation" => {
                self.cpu.mem.slice_mut(a[0], 172).ok_or("zone")?.fill(0);
                (0, 1)
            }
            "FileTimeToLocalFileTime" => {
                let v = [self.r32(a[0])?, self.r32(a[0] + 4)?];
                self.w32(a[1], v[0])?;
                self.w32(a[1] + 4, v[1])?;
                (1, 2)
            }
            "FileTimeToDosDateTime" => {
                self.cpu.mem.w16(a[1], 0x2c62).ok_or("time")?;
                self.cpu.mem.w16(a[2], 0x6000).ok_or("time")?;
                (1, 3)
            }

            // The program itself.
            "GetCommandLineA" => {
                let line = format!("\"{FOLDER}\\Tzar.exe\" {}", self.command_line);
                self.put_text(SCRATCH, &line, 1024)?;
                (SCRATCH, 0)
            }
            "GetStartupInfoA" => {
                self.cpu.mem.slice_mut(a[0], 68).ok_or("startup")?.fill(0);
                self.w32(a[0], 68)?;
                (0, 1)
            }
            "GetModuleHandleA" => (if a[0] == 0 { MODULE } else { 0x7000_0000 }, 1),
            "GetModuleFileNameA" => {
                let n = self.put_text(a[1], &format!("{FOLDER}\\Tzar.exe"), a[2])?;
                (n, 3)
            }
            "GetEnvironmentStrings" => {
                self.put(SCRATCH + 0x600, &[0; 4])?;
                (SCRATCH + 0x600, 0)
            }
            "GetEnvironmentStringsW" => (0, 0),
            "FreeEnvironmentStringsA" | "FreeEnvironmentStringsW" => (1, 1),
            "SetEnvironmentVariableA" => (1, 2),
            // Windows 98: what the program was made for.
            "GetVersion" => (0xc000_0a04, 0),
            "GetVersionExA" => {
                for (n, v) in [4, 10, 0x040a_07ce, 1, 0].into_iter().enumerate() {
                    self.w32(a[0] + 4 + 4 * n as u32, v)?;
                }
                (1, 1)
            }
            "GetSystemInfo" => {
                let v = [
                    0,
                    4096,
                    0x40_0000,
                    0x7fff_0000,
                    1,
                    1,
                    586,
                    65536,
                    0x0005_0005,
                ];
                for (n, v) in v.into_iter().enumerate() {
                    self.w32(a[0] + 4 * n as u32, v)?;
                }
                (0, 1)
            }
            "LoadLibraryA" => {
                let dll = self.text(a[0]).to_ascii_lowercase();
                let known = ["ddraw.dll", "user32.dll", "kernel32.dll"].contains(&dll.as_str());
                self.sys.last_error = NOT_FOUND;
                (if known { 0x7100_0000 } else { 0 }, 1)
            }
            "FreeLibrary" => (1, 1),
            "GetProcAddress" => {
                let name = self.text(a[1]);
                let known = ["DirectDrawCreate", "DirectDrawEnumerateA"].contains(&name.as_str());
                (if known { self.host(&name) } else { 0 }, 2)
            }
            "FindResourceA" => (self.resource(a[2], a[1])?, 3),
            "LoadResource" => (MODULE + self.r32(a[1])?, 2),
            "SizeofResource" => (self.r32(a[1] + 4)?, 2),
            "WinExec" => (0, 2),
            "ShellExecuteExA" => (0, 1),
            "MulDiv" => {
                let v = a[0] as i32 as i64 * a[1] as i32 as i64;
                let d = a[2] as i32 as i64;
                let half = if (v < 0) == (d < 0) { d / 2 } else { -d / 2 };
                (
                    if d == 0 {
                        BAD_HANDLE
                    } else {
                        ((v + half) / d) as u32
                    },
                    3,
                )
            }
            "lstrcpynA" => {
                let t = self.text(a[1]);
                self.put_text(a[0], &t, a[2])?;
                (a[0], 3)
            }
            "GlobalAddAtomA" => (0xc001, 1),
            "GlobalDeleteAtom" => (0, 1),
            "GlobalGetAtomNameA" => (0, 3),

            // Texts: one byte per character.
            "GetACP" | "GetOEMCP" => (1252, 0),
            "GetCPInfo" => {
                self.cpu.mem.slice_mut(a[1], 20).ok_or("page")?.fill(0);
                self.w32(a[1], 1)?;
                self.w32(a[1] + 4, 0x3f)?;
                (1, 2)
            }
            "MultiByteToWideChar" => {
                let from = self.counted(a[2], a[3]);
                if a[5] != 0 {
                    let to = a[4];
                    for (n, b) in from.iter().take(a[5] as usize).enumerate() {
                        self.cpu
                            .mem
                            .w16(to + 2 * n as u32, *b as u16)
                            .ok_or("text")?;
                    }
                }
                (from.len() as u32, 6)
            }
            "WideCharToMultiByte" => {
                let mut from = Vec::new();
                let count = a[3] as i32;
                loop {
                    if count >= 0 && from.len() as i32 >= count {
                        break;
                    }
                    let c = self
                        .cpu
                        .mem
                        .r16(a[2] + 2 * from.len() as u32)
                        .ok_or("text")?;
                    from.push(c as u8);
                    if count < 0 && c == 0 {
                        break;
                    }
                }
                if a[5] != 0 {
                    let n = from.len().min(a[5] as usize);
                    self.put(a[4], &from[..n])?;
                }
                (from.len() as u32, 8)
            }
            "LCMapStringA" => {
                let mut from = self.counted(a[2], a[3]);
                if a[5] != 0 {
                    for b in &mut from {
                        *b = case(*b, a[1]);
                    }
                    let n = from.len().min(a[5] as usize);
                    self.put(a[4], &from[..n])?;
                }
                (from.len() as u32, 6)
            }
            "LCMapStringW" => {
                let n = a[3];
                if a[5] != 0 {
                    for k in 0..n.min(a[5]) {
                        let c = self.cpu.mem.r16(a[2] + 2 * k).ok_or("text")?;
                        let c = if c < 256 {
                            case(c as u8, a[1]) as u16
                        } else {
                            c
                        };
                        self.cpu.mem.w16(a[4] + 2 * k, c).ok_or("text")?;
                    }
                }
                (n, 6)
            }
            "GetStringTypeW" => {
                for k in 0..a[2] {
                    let c = self.cpu.mem.r16(a[1] + 2 * k).ok_or("text")?;
                    self.cpu
                        .mem
                        .w16(a[3] + 2 * k, kind(c as u8))
                        .ok_or("text")?;
                }
                (1, 4)
            }
            "GetStringTypeA" => {
                let from = self.counted(a[2], a[3]);
                for (k, b) in from.iter().enumerate() {
                    self.cpu
                        .mem
                        .w16(a[4] + 2 * k as u32, kind(*b))
                        .ok_or("text")?;
                }
                (1, 5)
            }
            "CompareStringA" => {
                let (x, y) = (self.counted(a[2], a[3]), self.counted(a[4], a[5]));
                let low = |v: Vec<u8>| v.iter().map(|b| case(*b, 0x100)).collect::<Vec<_>>();
                let o = if a[1] & 1 != 0 {
                    low(x).cmp(&low(y))
                } else {
                    x.cmp(&y)
                };
                (2u32.wrapping_add_signed(o as i32), 6)
            }

            // Files.
            // There is no network: WSAStartup says so.
            "WSOCK32.DLL#115" => (10091, 2),
            "WSOCK32.DLL#111" => (10091, 0),
            "WSOCK32.DLL#116" => (0, 0),
            "CreateFileA" => {
                let path = self.text(a[0]);
                (self.open(&path, a[1] & 0x4000_0000 != 0, a[4]), 7)
            }
            "OpenFile" => {
                let path = self.text(a[0]);
                let h = self.open(&path, a[2] & 3 != 0, if a[2] & 0x1000 != 0 { 2 } else { 3 });
                (h, 3)
            }
            "CloseHandle" => {
                self.close(a[0]);
                (1, 1)
            }
            "ReadFile" => {
                let (bytes, at) = match self.sys.open.get_mut(&a[0]) {
                    Some(o) => {
                        let from = o.at.min(o.data.len());
                        let n = (a[2] as usize).min(o.data.len() - from);
                        o.at = from + n;
                        (Arc::clone(&o.data), from..from + n)
                    }
                    None => return Ok((0, 5)),
                };
                let n = at.len() as u32;
                self.put(a[1], &bytes[at])?;
                if a[3] != 0 {
                    self.w32(a[3], n)?;
                }
                (1, 5)
            }
            "WriteFile" => {
                let from = self.cpu.mem.slice(a[1], a[2]).ok_or("write")?.to_vec();
                if let Some(o) = self.sys.open.get_mut(&a[0]) {
                    let d = Arc::make_mut(&mut o.data);
                    if d.len() < o.at + from.len() {
                        d.resize(o.at + from.len(), 0);
                    }
                    d[o.at..o.at + from.len()].copy_from_slice(&from);
                    o.at += from.len();
                }
                if a[3] != 0 {
                    self.w32(a[3], a[2])?;
                }
                (1, 5)
            }
            "SetFilePointer" => match self.sys.open.get_mut(&a[0]) {
                Some(o) => {
                    let from = match a[3] {
                        0 => 0,
                        1 => o.at as i64,
                        _ => o.data.len() as i64,
                    };
                    o.at = (from + a[1] as i32 as i64).max(0) as usize;
                    self.sys.last_error = 0;
                    (self.sys.open[&a[0]].at as u32, 4)
                }
                None => (BAD_HANDLE, 4),
            },
            "SetEndOfFile" => {
                if let Some(o) = self.sys.open.get_mut(&a[0]) {
                    let n = o.at;
                    Arc::make_mut(&mut o.data).resize(n, 0);
                }
                (1, 1)
            }
            "FlushFileBuffers" => (1, 1),
            "GetFileSize" => {
                let n = self
                    .sys
                    .open
                    .get(&a[0])
                    .map_or(BAD_HANDLE, |o| o.data.len() as u32);
                if a[1] != 0 {
                    self.w32(a[1], 0)?;
                }
                (n, 2)
            }
            "GetFileTime" => {
                for p in &a[1..4] {
                    if *p != 0 {
                        self.w32(*p, 0)?;
                        self.w32(*p + 4, 0x01c1_c000)?;
                    }
                }
                (1, 4)
            }
            "GetFileType" => (
                if self.sys.open.contains_key(&a[0]) {
                    1
                } else {
                    2
                },
                1,
            ),
            "GetFileAttributesA" => {
                let p = self.text(a[0]);
                let v = if self.file(&p).is_some() {
                    0x20
                } else if self.is_folder(&p) {
                    0x10
                } else {
                    self.sys.last_error = NOT_FOUND;
                    BAD_HANDLE
                };
                (v, 1)
            }
            "DeleteFileA" => {
                let p = inside(&self.text(a[0]));
                (self.sys.written.remove(&p).is_some() as u32, 1)
            }
            "MoveFileA" => {
                let (from, to) = (inside(&self.text(a[0])), inside(&self.text(a[1])));
                match self.sys.written.remove(&from) {
                    Some(d) => {
                        self.sys.written.insert(to, d);
                        (1, 2)
                    }
                    None => (0, 2),
                }
            }
            "CreateDirectoryA" => (1, 2),
            "RemoveDirectoryA" => (1, 1),
            "FindFirstFileA" => {
                let p = inside(&self.text(a[0]));
                let (folder, pattern) = p.rsplit_once('\\').unwrap_or(("", &p));
                let pattern = if pattern == "*.*" { "*" } else { pattern };
                let mut found: Vec<_> = (self.files.list(folder).into_iter())
                    .filter(|e| fits(pattern.as_bytes(), e.0.to_ascii_uppercase().as_bytes()))
                    .collect();
                for (name, d) in &self.sys.written {
                    let (up, name) = name.rsplit_once('\\').unwrap_or(("", name));
                    if up == folder
                        && fits(pattern.as_bytes(), name.as_bytes())
                        && !found.iter().any(|e| e.0.eq_ignore_ascii_case(name))
                    {
                        found.push((name.into(), false, d.len() as u32));
                    }
                }
                // Every folder begins with itself and its parent, and the
                // program counts on it: it throws the first one away.
                if pattern == "*" {
                    found.insert(0, (".".into(), true, 0));
                    found.insert(1, ("..".into(), true, 0));
                }
                let mut found = std::collections::VecDeque::from(found);
                match found.pop_front() {
                    Some(e) => {
                        self.put_find(a[1], &e)?;
                        let h = self.handle();
                        self.sys.finds.insert(h, (found, String::new()));
                        (h, 2)
                    }
                    None => {
                        self.sys.last_error = NOT_FOUND;
                        (BAD_HANDLE, 2)
                    }
                }
            }
            "FindNextFileA" => match self.sys.finds.get_mut(&a[0]).and_then(|f| f.0.pop_front()) {
                Some(e) => {
                    self.put_find(a[1], &e)?;
                    (1, 2)
                }
                None => {
                    self.sys.last_error = 18;
                    (0, 2)
                }
            },
            "FindClose" => {
                self.sys.finds.remove(&a[0]);
                (1, 1)
            }
            "GetFullPathNameA" => {
                let p = self.text(a[0]);
                let full = format!("{FOLDER}\\{}", inside(&p));
                let n = self.put_text(a[2], &full, a[1])?;
                if a[3] != 0 {
                    let tail = full.rfind('\\').map_or(0, |i| i + 1) as u32;
                    self.w32(a[3], a[2] + tail)?;
                }
                (n, 4)
            }
            "GetDriveTypeA" => (3, 1),
            "GetDiskFreeSpaceA" => {
                for (p, v) in a[1..5].iter().zip([64, 512, 30_000, 60_000]) {
                    self.w32(*p, v)?;
                }
                (1, 5)
            }
            "GetCurrentDirectoryA" => (self.put_text(a[1], FOLDER, a[0])?, 2),
            "GetWindowsDirectoryA" | "GetSystemDirectoryA" => {
                (self.put_text(a[0], "C:\\WINDOWS", a[1])?, 2)
            }
            "GetStdHandle" => (a[0].wrapping_neg(), 1),
            "SetStdHandle" => (1, 2),
            "SetHandleCount" => (a[0], 1),
            "GetFileVersionInfoSizeA" => (0, 2),
            "GetFileVersionInfoA" | "VerQueryValueA" => (0, 4),
            "ImageLoad" => (0, 2),
            "ImageUnload" => (1, 1),
            "RegOpenKeyA" => (NOT_FOUND, 3),
            "RegCreateKeyExA" => (5, 9),
            "RegQueryValueExA" | "RegSetValueExA" => (NOT_FOUND, 6),
            "RegCloseKey" => (0, 1),

            // Windows: the first is the game's.
            "RegisterClassA" | "RegisterClassExA" => {
                let k = if name == "RegisterClassA" { 0 } else { 4 };
                let class = self.r32(a[0] + k + 36)?;
                let class = if class >> 16 != 0 {
                    self.text(class)
                } else {
                    format!("#{class}")
                };
                let f = self.r32(a[0] + k + 4)?;
                self.sys.classes.insert(class, f);
                (0xc100, 1)
            }
            "CreateWindowExA" => {
                let class = if a[1] >> 16 != 0 {
                    self.text(a[1])
                } else {
                    format!("#{}", a[1])
                };
                let f = self.sys.classes.get(&class).copied().unwrap_or(0);
                let (w, h, param) = (self.arg(6)?, self.arg(7)?, self.arg(11)?);
                let id = self.handle();
                let size = [w as i32, h as i32];
                let size = if size[0] <= 0 || size[1] <= 0 {
                    [1024, 768]
                } else {
                    size
                };
                self.sys.windows.insert(
                    id,
                    Window {
                        proc: f,
                        words: Default::default(),
                        size,
                    },
                );
                let s = SCRATCH + 0x900;
                for (n, v) in [param, MODULE, 0, 0, h, w, 0, 0, a[3], a[2], a[1], a[0]]
                    .into_iter()
                    .enumerate()
                {
                    self.w32(s + 4 * n as u32, v)?;
                }
                self.send(id, 0x81, 0, s)?;
                self.send(id, 1, 0, s)?;
                (id, 12)
            }
            "ShowWindow" => {
                self.post(a[0], 0x1c, 1, 0);
                self.post(a[0], 6, 1, 0);
                self.post(a[0], 7, 0, 0);
                (0, 2)
            }
            "DestroyWindow" => {
                self.send(a[0], 2, 0, 0)?;
                self.sys.windows.remove(&a[0]);
                (1, 1)
            }
            "DefWindowProcA" => (if a[1] == 0x81 { 1 } else { 0 }, 4),
            "CallWindowProcA" => {
                let v = if a[0] >> 24 == 0 {
                    self.call(a[0], &a[1..5])?
                } else {
                    0
                };
                (v, 5)
            }
            "SendMessageA" => (self.send(a[0], a[1], a[2], a[3])?, 4),
            "PostMessageA" => {
                self.post(a[0], a[1], a[2], a[3]);
                (1, 4)
            }
            "PostQuitMessage" => {
                self.post(0, 0x12, a[0], 0);
                (0, 1)
            }
            "PeekMessageA" => match self.next_message(a[4] & PEEK_REMOVE != 0) {
                Some(m) => {
                    let [x, y] = self.sys.mouse;
                    let t = (self.sys.clock / 1000) as u32;
                    for (n, v) in [m.window, m.kind, m.w, m.l, t, x as u32, y as u32]
                        .into_iter()
                        .enumerate()
                    {
                        self.w32(a[0] + 4 * n as u32, v)?;
                    }
                    (1, 5)
                }
                None => (0, 5),
            },
            "TranslateMessage" => (0, 1),
            "DispatchMessageA" => {
                let m = [
                    self.r32(a[0])?,
                    self.r32(a[0] + 4)?,
                    self.r32(a[0] + 8)?,
                    self.r32(a[0] + 12)?,
                ];
                (self.send(m[0], m[1], m[2], m[3])?, 1)
            }
            "SetTimer" => {
                let at = self.sys.clock / 1000 + a[2] as u64;
                self.sys.timers.retain(|t| (t.0, t.1) != (a[0], a[1]));
                self.sys.timers.push((a[0], a[1], a[2].max(10), at));
                (a[1].max(1), 4)
            }
            "KillTimer" => {
                self.sys.timers.retain(|t| (t.0, t.1) != (a[0], a[1]));
                (1, 2)
            }
            "GetWindowLongA" => {
                let v = self
                    .sys
                    .windows
                    .get(&a[0])
                    .map_or(0, |w| match a[1] as i32 {
                        -4 => w.proc,
                        n => w.words.get(&n).copied().unwrap_or(0),
                    });
                (v, 2)
            }
            "SetWindowLongA" => {
                let old = self
                    .sys
                    .windows
                    .get_mut(&a[0])
                    .and_then(|w| match a[1] as i32 {
                        -4 => Some(std::mem::replace(&mut w.proc, a[2])),
                        n => w.words.insert(n, a[2]),
                    });
                (old.unwrap_or(0), 3)
            }
            "GetClientRect" | "GetWindowRect" => {
                let size = self.sys.screen.size;
                for (n, v) in [0, 0, size[0], size[1]].into_iter().enumerate() {
                    self.w32(a[1] + 4 * n as u32, v)?;
                }
                (1, 2)
            }
            "ClientToScreen" | "ScreenToClient" => (1, 2),
            "AdjustWindowRectEx" => (1, 4),
            "SetWindowPos" => (1, 7),
            "GetDesktopWindow" => (1, 0),
            "GetFocus" => (self.sys.windows.keys().next().copied().unwrap_or(0), 0),
            "SetFocus" | "SetCapture" => (a[0], 1),
            "ReleaseCapture" => (1, 0),
            "WindowFromPoint" => (self.sys.windows.keys().next().copied().unwrap_or(0), 2),
            "IsIconic" => (0, 1),
            "InvalidateRect" => (1, 3),
            "ValidateRect" => (1, 2),
            "BeginPaint" => {
                self.cpu.mem.slice_mut(a[1], 64).ok_or("paint")?.fill(0);
                (0x7200_0000, 2)
            }
            "EndPaint" => (1, 2),
            "GetDC" => (0x7200_0000, 1),
            "ReleaseDC" => (1, 2),
            "SetWindowTextA" => (1, 2),
            "MessageBoxA" => {
                let t = format!("{}: {}", self.text(a[2]), self.text(a[1]));
                self.shown.push(t);
                (1, 4)
            }
            "ChangeDisplaySettingsA" => (0, 2),
            "EnumDisplaySettingsA" => {
                let modes = [[640, 480], [800, 600], [1024, 768], [1280, 1024]];
                let size = match a[1] {
                    u32::MAX => Some(self.sys.screen.size),
                    n => modes.get(n as usize).copied(),
                };
                if let Some([w, h]) = size {
                    self.w32(a[2] + 40, 0x5c_0000)?;
                    for (n, v) in [16, w, h, 0, 60].into_iter().enumerate() {
                        self.w32(a[2] + 104 + 4 * n as u32, v)?;
                    }
                }
                (size.is_some() as u32, 3)
            }
            "GetSystemMetrics" => {
                let size = self.sys.screen.size;
                let v = match a[0] {
                    0 | 16 => size[0],
                    1 | 17 => size[1],
                    19 | 23 | 75 => 1,
                    43 => 3,
                    _ => 0,
                };
                (v, 1)
            }
            "GetAsyncKeyState" | "GetKeyState" => (
                if self.sys.keys[a[0] as usize & 255] {
                    0x8000
                } else {
                    0
                },
                1,
            ),
            "MapVirtualKeyA" => (0, 2),
            "GetCursorPos" => {
                let [x, y] = self.sys.mouse;
                self.w32(a[0], x as u32)?;
                self.w32(a[0] + 4, y as u32)?;
                (1, 1)
            }
            "ShowCursor" => (0, 1),
            "SetCursor" => (0, 1),
            "LoadCursorA" | "LoadIconA" | "LoadMenuA" => (0x7300_0000, 2),
            "CreateCursor" => (0x7300_0000, 7),
            "DestroyCursor" | "DestroyMenu" => (1, 1),
            "SetClassLongA" => (0, 3),
            "SetMenu" => (1, 2),
            "SetMenuItemInfoA" => (1, 4),
            "CheckMenuItem" | "EnableMenuItem" => (0, 3),
            "ShowScrollBar" => (1, 3),
            "GetScrollPos" => (0, 2),
            "SetScrollPos" | "GetScrollRange" => (0, 4),
            "SetScrollRange" => (0, 5),
            "OpenClipboard" | "SetClipboardData" | "EmptyClipboard" | "CloseClipboard"
            | "GetClipboardData" => {
                let n = match name {
                    "OpenClipboard" | "GetClipboardData" => 1,
                    "SetClipboardData" => 2,
                    _ => 0,
                };
                (0, n)
            }

            // The screen by other means than DirectDraw.
            "GetDeviceCaps" => {
                let size = self.sys.screen.size;
                let v = match a[1] {
                    8 => size[0],
                    10 => size[1],
                    12 => 16,
                    14 => 1,
                    _ => 0,
                };
                (v, 2)
            }
            "CreateSolidBrush" | "GetStockObject" | "CreatePalette" => (0x7400_0000, 1),
            "CreatePen" => (0x7400_0000, 3),
            "SelectObject" => (0x7400_0000, 2),
            "DeleteObject" | "UnrealizeObject" => (1, 1),
            "SelectPalette" => (0x7400_0000, 3),
            "RealizePalette" => (0, 1),
            "GetSystemPaletteEntries" | "GetPaletteEntries" => (0, 4),
            "SetPixel" => (0, 4),
            "LineTo" => (1, 3),
            "MoveToEx" => (1, 4),
            "Rectangle" => (1, 5),
            "SetDIBitsToDevice" => {
                let mut v = [0; 11];
                for (n, v) in v.iter_mut().enumerate() {
                    *v = self.arg(n as u32 + 1)?;
                }
                (self.show(&v)?, 12)
            }
            "DirectDrawCreate" => (self.create_draw(a[1])?, 3),
            "DirectDrawEnumerateA" => {
                let t = SCRATCH + 0x700;
                self.put_text(t, "display", 16)?;
                self.call(a[0], &[0, t, t, a[1]])?;
                (0, 2)
            }

            // No sound card: the replayer's own sounds are the host's.
            "waveOutGetNumDevs" | "midiOutGetNumDevs" => (0, 0),
            "waveOutOpen" => (2, 6),
            "midiStreamOpen" => (2, 6),
            "waveOutGetDevCapsA" | "midiOutGetDevCapsA" => (2, 3),
            "waveOutWrite"
            | "waveOutPrepareHeader"
            | "waveOutUnprepareHeader"
            | "waveOutGetPosition"
            | "midiOutPrepareHeader"
            | "midiOutUnprepareHeader"
            | "midiStreamProperty"
            | "midiStreamOut" => (2, 3),
            "waveOutGetVolume" | "waveOutSetVolume" | "midiOutGetVolume" | "midiOutSetVolume" => {
                (2, 2)
            }
            "waveOutReset" | "waveOutClose" | "midiStreamClose" | "midiStreamRestart"
            | "midiStreamPause" | "midiStreamStop" | "midiOutReset" => (2, 1),
            "mciSendCommandA" => (0x101, 4),
            // Nor a network.
            "WSAStartup" => (10091, 2),
            "WSACleanup" => (0, 0),
            "WSAGetLastError" => (10091, 0),
            "htons" => ((a[0] as u16).swap_bytes() as u32, 1),
            _ => return Err("function not known".into()),
        })
    }
    /// A picture of 16 bits, or a part of it, goes to the screen: `x`, `y`,
    /// width, height, those of the source, first row, rows, pixels, header.
    fn show(&mut self, v: &[u32; 11]) -> Done<u32> {
        let head = v[9];
        let (w, h) = (self.r32(head + 4)?, self.r32(head + 8)? as i32);
        let depth = self.r32(head + 12)? >> 16;
        if depth != 16 {
            return Err(format!("picture of {depth} bits"));
        }
        // Three masks after the header say 5-6-5; without them it is 5-5-5.
        let wide = self.r32(head + 16)? == 3 && self.r32(head + 44)? == 0x7e0;
        let rows = h.unsigned_abs();
        let pitch = (w * 2).next_multiple_of(4);
        let [sw, sh] = self.sys.screen.size;
        for y in 0..v[3].min(sh.saturating_sub(v[1])) {
            // The rows asked for count from the bottom, also when the picture
            // is stored from the top.
            let from_top = rows.wrapping_sub(v[5] + v[3]).wrapping_add(y);
            if from_top >= rows {
                continue;
            }
            let line = if h < 0 { from_top } else { rows - 1 - from_top };
            let n = v[2]
                .min(sw.saturating_sub(v[0]))
                .min(w.saturating_sub(v[4]));
            let a = v[8] + line * pitch + v[4] * 2;
            let from = self.cpu.mem.slice(a, n * 2).ok_or("picture")?;
            let at = ((v[1] + y) * sw + v[0]) as usize;
            let out = &mut self.sys.screen.pixels;
            out.resize((sw * sh) as usize, 0);
            for (o, c) in out[at..].iter_mut().zip(from.chunks_exact(2)) {
                let c = u16::from_le_bytes([c[0], c[1]]);
                *o = if wide {
                    c
                } else {
                    (c & 0x7fe0) << 1 | c & 0x1f
                };
            }
        }
        self.sys.screen.shown += 1;
        Ok(v[7])
    }
    fn counted(&self, at: u32, n: u32) -> Vec<u8> {
        if (n as i32) < 0 {
            let mut t = self.cpu.mem.text(at);
            t.push(0);
            t
        } else {
            self.cpu.mem.slice(at, n).unwrap_or(&[]).to_vec()
        }
    }
    fn moved(&mut self, at: u32, old: u32, size: u32) -> Done<u32> {
        let Some(to) = self.sys.heap.take(size, 16) else {
            return Ok(0);
        };
        let from = self
            .cpu
            .mem
            .slice(at, old.min(size))
            .ok_or("block")?
            .to_vec();
        self.put(to, &from)?;
        self.sys.heap.give(at);
        Ok(to)
    }
    /// Offers an exception to the handlers of the stack, as Windows does:
    /// the first here, the others when one declines it ([`Machine::declined`]).
    /// The handler that takes it goes on elsewhere, and never comes back.
    pub(super) fn raise(&mut self) -> Done<()> {
        let regs = self.cpu.regs.clone();
        let sp = regs.r[ESP];
        let back = self.r32(sp)?;
        let (code, flags) = (self.arg(0)?, self.arg(1)?);
        let (count, args) = (self.arg(2)?.min(15), self.arg(3)?);
        let context = (sp - 0x400) & !15;
        let record = context - 0x80;
        self.cpu
            .mem
            .slice_mut(context, 0x300)
            .ok_or("stack")?
            .fill(0);
        for (n, v) in [code, flags & 1, 0, back, count].into_iter().enumerate() {
            self.w32(record + 4 * n as u32, v)?;
        }
        for k in 0..count {
            let v = self.r32(args + 4 * k)?;
            self.w32(record + 20 + 4 * k, v)?;
        }
        // As after the call: four arguments off the stack.
        let r = regs.r;
        for (at, v) in [
            (0x9c, r[EDI]),
            (0xa0, r[ESI]),
            (0xa4, r[EBX]),
            (0xb4, r[EBP]),
            (0xb8, back),
            (0xc4, sp + 20),
        ] {
            self.w32(context + at, v)?;
        }
        let first = self.r32(self.cpu.fs)?;
        self.offer(first, record, context)
    }
    fn offer(&mut self, frame: u32, record: u32, context: u32) -> Done<()> {
        if frame == u32::MAX {
            return Err(format!("exception {:#x} not handled", self.r32(record)?));
        }
        let handler = self.r32(frame + 4)?;
        let ret = self.host("handler returned");
        self.cpu.regs.r[ESP] = record - 0x40;
        for v in [0, context, frame, record, ret] {
            self.cpu.push(v)?;
        }
        self.cpu.regs.eip = handler;
        Ok(())
    }
    /// A handler came back: on to the next one, or to where it was raised.
    pub(super) fn declined(&mut self) -> Done<()> {
        let sp = self.cpu.regs.r[ESP];
        let (record, frame, context) = (self.r32(sp)?, self.r32(sp + 4)?, self.r32(sp + 8)?);
        if self.cpu.regs.r[EAX] == 1 {
            let next = self.r32(frame)?;
            return self.offer(next, record, context);
        }
        for (at, n) in [
            (0x9c, EDI),
            (0xa0, ESI),
            (0xa4, EBX),
            (0xb4, EBP),
            (0xc4, ESP),
        ] {
            self.cpu.regs.r[n] = self.r32(context + at)?;
        }
        self.cpu.regs.eip = self.r32(context + 0xb8)?;
        Ok(())
    }
    /// Runs the endings of the frames above `frame`, and takes them off.
    fn unwind(&mut self, frame: u32, record: u32) -> Done<()> {
        let fs = self.cpu.fs;
        let record = if record == 0 {
            let r = SCRATCH + 0xa00;
            for (n, v) in [0xc000_0027, 0, 0, 0, 0].into_iter().enumerate() {
                self.w32(r + 4 * n as u32, v)?;
            }
            r
        } else {
            record
        };
        let flags = self.r32(record + 4)?;
        self.w32(record + 4, flags | 2)?;
        loop {
            let f = self.r32(fs)?;
            if f == frame || f == u32::MAX {
                return Ok(());
            }
            let handler = self.r32(f + 4)?;
            self.call(handler, &[record, f, SCRATCH + 0xb00, 0])?;
            let next = self.r32(f)?;
            self.w32(fs, next)?;
        }
    }
}
fn case(b: u8, how: u32) -> u8 {
    let high = |b: u8| matches!(b, 0xc0..=0xd6 | 0xd8..=0xde);
    let low = |b: u8| matches!(b, 0xe0..=0xf6 | 0xf8..=0xfe);
    match b {
        b'A'..=b'Z' if how & 0x100 != 0 => b + 32,
        b'a'..=b'z' if how & 0x200 != 0 => b - 32,
        _ if how & 0x100 != 0 && high(b) => b + 32,
        _ if how & 0x200 != 0 && low(b) => b - 32,
        _ => b,
    }
}
/// The kinds of a character: `CT_CTYPE1` of the western code page.
fn kind(b: u8) -> u16 {
    let c = b as char;
    let mut k = 0;
    if c.is_ascii_uppercase() || matches!(b, 0xc0..=0xd6 | 0xd8..=0xde) {
        k |= 0x101;
    }
    if c.is_ascii_lowercase() || matches!(b, 0xdf..=0xf6 | 0xf8..=0xff) {
        k |= 0x102;
    }
    if c.is_ascii_digit() {
        k |= 4;
    }
    if matches!(b, 9..=13 | 32 | 0xa0) {
        k |= 8;
    }
    if c.is_ascii_punctuation() || matches!(b, 0xa1..=0xbf | 0xd7 | 0xf7) {
        k |= 0x10;
    }
    if c.is_ascii_control() {
        k |= 0x20;
    }
    if matches!(b, 9 | 32 | 0xa0) {
        k |= 0x40;
    }
    if c.is_ascii_hexdigit() {
        k |= 0x80;
    }
    k
}
