//! The original `Tzar.exe` run as it is by an interpreter ([`super::cpu`]),
//! with the little of Windows it calls ([`super::win32`]). Nothing of it
//! reaches the computer: its files are those given to it, what it writes
//! stays in memory, it has no network and no sound card, and its clock is
//! the one [`Machine::clock`] keeps.
use super::{
    cpu::{Cpu, EAX, ESP, HOST, Memory, Stop},
    ddraw::Screen,
    heap::Heap,
};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::Arc,
};

/// 384 MB: the program, its stack and its heap, that never needs 256.
const MEMORY: usize = 384 << 20;
const STACK_TOP: u32 = 0x0180_0000;
const STACK_SIZE: u32 = 0x0040_0000;
/// The thread block, at `fs`, and small things of the host.
const TEB: u32 = 0x0100_0000;
pub(super) const SCRATCH: u32 = 0x0101_0000;
const HEAP: u32 = 0x0200_0000;
/// Returning here ends a call the host made.
const BACK: u32 = HOST + 0xff_fff0;

/// Where the program's files come from: by name in capitals, folders parted
/// by `\`, from the folder of the game.
pub trait Files: Send + Sync {
    fn read(&self, name: &str) -> Option<Arc<Vec<u8>>>;
    /// The names, without folders, of the files (and folders) of a folder.
    fn list(&self, folder: &str) -> Vec<(String, bool, u32)>;
}

#[derive(Clone, Debug)]
pub struct Open {
    pub name: String,
    pub data: Arc<Vec<u8>>,
    pub at: usize,
    pub writes: bool,
}
#[derive(Clone, Debug)]
pub struct Window {
    pub proc: u32,
    pub words: BTreeMap<i32, u32>,
    pub size: [i32; 2],
}
#[derive(Clone, Copy, Debug)]
pub struct Message {
    pub window: u32,
    pub kind: u32,
    pub w: u32,
    pub l: u32,
}

/// What Windows remembers for the program; with the memory and registers,
/// all of its state.
#[derive(Clone)]
pub struct System {
    pub heap: Heap,
    pub open: BTreeMap<u32, Open>,
    pub written: BTreeMap<String, Arc<Vec<u8>>>,
    pub finds: BTreeMap<u32, (VecDeque<(String, bool, u32)>, String)>,
    pub next_handle: u32,
    pub classes: BTreeMap<String, u32>,
    pub windows: BTreeMap<u32, Window>,
    pub messages: VecDeque<Message>,
    pub timers: Vec<(u32, u32, u32, u64)>,
    pub keys: [bool; 256],
    pub mouse: [i32; 2],
    /// The program's time, in microseconds.
    pub clock: u64,
    /// Calls that asked the time since it moved.
    pub asked: u32,
    pub last_error: u32,
    pub screen: Screen,
    pub filter: u32,
    pub quit: bool,
}

pub struct Machine {
    pub cpu: Cpu,
    pub sys: System,
    pub files: Arc<dyn Files>,
    pub command_line: String,
    /// The host's functions, by their place from [`HOST`], 16 apart.
    names: Vec<String>,
    by_name: HashMap<String, u32>,
    pub(super) resources: u32,
    /// Print the calls, to study the program.
    pub trace: bool,
    /// The errors the program showed.
    pub shown: Vec<String>,
    depth: u32,
    /// Told of each call to one of [`Cpu::watch`], before it runs. `true`
    /// makes [`Machine::run`] return there.
    pub on_watch: fn(&mut Machine, u32) -> bool,
    /// What [`Machine::on_watch`] keeps, for its owner.
    pub noted: Vec<u32>,
}

/// Why [`Machine::run`] came back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pause {
    Spent,
    Watched,
    Ended,
}

/// Everything the program is at one moment.
pub struct Snapshot {
    regs: super::cpu::Regs,
    sys: System,
    noted: Vec<u32>,
    /// The pages that are not all zero, in order.
    pages: Vec<(u32, Arc<[u8]>)>,
}
impl Snapshot {
    pub fn pages(&self) -> impl Iterator<Item = &Arc<[u8]>> {
        self.pages.iter().map(|(_, p)| p)
    }
}
const PAGE: usize = 4096;

pub(super) type Done<T> = Result<T, String>;

impl Machine {
    /// `exe` ready to run, with `command_line` after its name.
    pub fn new(exe: &[u8], command_line: &str, files: Arc<dyn Files>) -> Done<Self> {
        let mut mem = Memory::new(MEMORY);
        let d16 = |a: usize| -> Done<u32> {
            let b = exe.get(a..a + 2).ok_or("truncated program")?;
            Ok(u16::from_le_bytes([b[0], b[1]]) as u32)
        };
        let d32 = |a: usize| -> Done<u32> { Ok(d16(a)? | d16(a + 2)? << 16) };
        let pe = d32(60)? as usize;
        if !exe.starts_with(b"MZ") || exe.get(pe..pe + 4) != Some(b"PE\0\0") {
            return Err("not a Windows program".into());
        }
        if d16(pe + 4)? != 0x14c || d32(pe + 52)? != 0x40_0000 {
            return Err("not a program of this kind".into());
        }
        let (sections, opt) = (d16(pe + 6)?, d16(pe + 20)? as usize);
        let base = 0x40_0000u32;
        let entry = base + d32(pe + 40)?;
        let mut text = 0..0;
        for n in 0..sections as usize {
            let s = pe + 24 + opt + 40 * n;
            let (size, at, raw, from) = (
                d32(s + 8)?,
                d32(s + 12)?,
                d32(s + 16)?,
                d32(s + 20)? as usize,
            );
            let raw = raw.min(size.next_multiple_of(4096)) as usize;
            let to = base + at;
            if to as usize + size as usize > TEB as usize {
                return Err("program too large".into());
            }
            let bytes = exe.get(from..from + raw).ok_or("truncated program")?;
            mem.slice_mut(to, raw as u32)
                .ok_or("bad section")?
                .copy_from_slice(bytes);
            if exe[s..].starts_with(b".text") {
                text = to..to + size;
            }
        }
        // The headers: the program looks for its resources through them.
        let head = exe.get(..4096.min(exe.len())).unwrap_or(exe);
        mem.slice_mut(base, head.len() as u32)
            .ok_or("bad headers")?
            .copy_from_slice(head);
        let (imports, resources) = (d32(pe + 24 + 104)?, d32(pe + 24 + 112)?);
        let mut m = Self {
            cpu: Cpu::new(mem, text, TEB),
            sys: System {
                heap: Heap::new(HEAP..MEMORY as u32),
                open: BTreeMap::new(),
                written: BTreeMap::new(),
                finds: BTreeMap::new(),
                next_handle: 0x100,
                classes: BTreeMap::new(),
                windows: BTreeMap::new(),
                messages: VecDeque::new(),
                timers: Vec::new(),
                keys: [false; 256],
                mouse: [400, 300],
                clock: 60_000_000,
                asked: 0,
                last_error: 0,
                screen: Screen::default(),
                filter: 0,
                quit: false,
            },
            files,
            command_line: command_line.into(),
            names: Vec::new(),
            by_name: HashMap::new(),
            resources: base + resources,
            trace: false,
            shown: Vec::new(),
            depth: 0,
            on_watch: |_, _| true,
            noted: Vec::new(),
        };
        let mut d = base + imports;
        loop {
            let (names, dll, first) = (m.r32(d)?, m.r32(d + 12)?, m.r32(d + 16)?);
            if first == 0 {
                break;
            }
            let dll = m.text(base + dll).to_ascii_uppercase();
            let names = if names == 0 { first } else { names };
            for k in 0.. {
                let n = m.r32(base + names + 4 * k)?;
                if n == 0 {
                    break;
                }
                let name = if n >> 31 != 0 {
                    format!("{dll}#{}", n & 0xffff)
                } else {
                    m.text(base + n + 2)
                };
                let to = m.host(&name);
                m.w32(base + first + 4 * k, to)?;
            }
            d += 20;
        }
        m.w32(TEB, 0xffff_ffff)?;
        m.w32(TEB + 4, STACK_TOP)?;
        m.w32(TEB + 8, STACK_TOP - STACK_SIZE)?;
        m.w32(TEB + 0x18, TEB)?;
        m.cpu.regs.r[ESP] = STACK_TOP - 64;
        m.push(BACK)?;
        m.cpu.regs.eip = entry;
        Ok(m)
    }
    /// The address the program calls for the host's function `name`.
    pub(super) fn host(&mut self, name: &str) -> u32 {
        if let Some(a) = self.by_name.get(name) {
            return *a;
        }
        let a = HOST + 16 * self.names.len() as u32;
        self.names.push(name.into());
        self.by_name.insert(name.into(), a);
        a
    }
    pub(super) fn r32(&self, a: u32) -> Done<u32> {
        self.cpu
            .mem
            .r32(a)
            .ok_or_else(|| format!("host read at {a:#x}"))
    }
    pub(super) fn w32(&mut self, a: u32, v: u32) -> Done<()> {
        (self.cpu.mem.w32(a, v)).ok_or_else(|| format!("host write at {a:#x}"))
    }
    pub(super) fn text(&self, a: u32) -> String {
        self.cpu.mem.text(a).iter().map(|b| *b as char).collect()
    }
    /// Writes a text and its final zero, as many bytes as `room` allows.
    pub(super) fn put_text(&mut self, a: u32, text: &str, room: u32) -> Done<u32> {
        let mut b: Vec<u8> = text.chars().map(|c| c as u32 as u8).collect();
        b.truncate(room.saturating_sub(1) as usize);
        let n = b.len() as u32;
        b.push(0);
        self.put(a, &b)?;
        Ok(n)
    }
    pub(super) fn put(&mut self, a: u32, bytes: &[u8]) -> Done<()> {
        self.cpu
            .mem
            .slice_mut(a, bytes.len() as u32)
            .ok_or_else(|| format!("host write at {a:#x}"))?
            .copy_from_slice(bytes);
        Ok(())
    }
    fn push(&mut self, v: u32) -> Done<()> {
        self.cpu.push(v)
    }
    /// Argument `n` of the host's function being called.
    pub(super) fn arg(&self, n: u32) -> Done<u32> {
        self.r32(self.cpu.regs.r[ESP] + 4 + 4 * n)
    }
    pub(super) fn handle(&mut self) -> u32 {
        self.sys.next_handle += 4;
        self.sys.next_handle
    }

    /// Goes on for up to `steps` instructions, or until the program ends or
    /// [`Machine::on_watch`] stops it.
    pub fn run(&mut self, steps: u64) -> Done<Pause> {
        let end = self.cpu.regs.count + steps;
        while !self.sys.quit {
            let left = end.saturating_sub(self.cpu.regs.count);
            if left == 0 {
                return Ok(Pause::Spent);
            }
            match self.cpu.run(left) {
                Stop::Spent => {}
                Stop::Watched(at) => {
                    if (self.on_watch)(self, at) {
                        return Ok(Pause::Watched);
                    }
                }
                Stop::Host(BACK) => self.sys.quit = true,
                Stop::Host(a) => self.serve(a)?,
                Stop::Fault(why) => return Err(self.fault(why)),
            }
        }
        Ok(Pause::Ended)
    }
    /// The function about to run does not: the program goes on as if it had
    /// returned, having taken `args` arguments.
    pub fn leave(&mut self, args: u32) -> Done<()> {
        let sp = self.cpu.regs.r[ESP];
        self.cpu.regs.eip = self.r32(sp)?;
        self.cpu.regs.r[ESP] = sp + 4 + 4 * args;
        Ok(())
    }
    pub fn fault(&self, why: String) -> String {
        let r = &self.cpu.regs;
        let mut calls = String::new();
        // What looks like return addresses on the stack.
        for k in 0..160 {
            if let Ok(v) = self.r32(r.r[ESP] + 4 * k)
                && (0x40_1000..0x55_a000).contains(&v)
                && calls.len() < 200
            {
                calls += &format!(" {v:x}");
            }
        }
        format!("{why}; registers {:x?}; stack{calls}", &r.r[..8])
    }
    /// Calls the program's function at `at` and waits for it.
    pub(super) fn call(&mut self, at: u32, args: &[u32]) -> Done<u32> {
        if self.depth > 40 {
            return Err("calls too deep".into());
        }
        let regs = self.cpu.regs.clone();
        for a in args.iter().rev() {
            self.push(*a)?;
        }
        self.push(BACK)?;
        self.cpu.regs.eip = at;
        self.depth += 1;
        let out = loop {
            match self.cpu.run(1 << 40) {
                Stop::Spent => {}
                Stop::Watched(at) => {
                    (self.on_watch)(self, at);
                }
                Stop::Host(BACK) => break Ok(self.cpu.regs.r[EAX]),
                Stop::Host(a) => {
                    if let Err(e) = self.serve(a) {
                        break Err(e);
                    }
                    if self.sys.quit {
                        break Ok(0);
                    }
                }
                Stop::Fault(why) => break Err(self.fault(why)),
            }
        };
        self.depth -= 1;
        let count = self.cpu.regs.count;
        self.cpu.regs = regs;
        self.cpu.regs.count = count;
        out
    }
    fn serve(&mut self, at: u32) -> Done<()> {
        let Some(name) = self.names.get(((at - HOST) / 16) as usize) else {
            return Err(format!("host call at {at:#x}"));
        };
        let name = name.clone();
        let back = self.r32(self.cpu.regs.r[ESP])?;
        if self.trace {
            let a: Vec<_> = (0..6).map(|n| self.arg(n).unwrap_or(0)).collect();
            eprintln!("{name} {a:x?} from {back:x}");
        }
        match name.as_str() {
            "RaiseException" => return self.raise(),
            "handler returned" => return self.declined(),
            _ => {}
        }
        // How many arguments the function takes off the stack.
        let (value, args) = self
            .windows_call(&name)
            .map_err(|e| format!("{name}: {e} (from {back:#x})"))?;
        let r = &mut self.cpu.regs;
        r.r[EAX] = value;
        r.r[ESP] += 4 + 4 * args;
        r.eip = back;
        Ok(())
    }

    /// The program as it is now. Only between two calls of [`Machine::run`].
    pub fn snapshot(&self, before: Option<&Snapshot>) -> Snapshot {
        let top = self.sys.heap.top() as usize;
        let mem = self.cpu.mem.bytes();
        let old: HashMap<u32, &Arc<[u8]>> = before
            .map(|s| s.pages.iter().map(|(n, p)| (*n, p)).collect())
            .unwrap_or_default();
        let mut pages = Vec::new();
        for (n, p) in mem[..top.next_multiple_of(PAGE)]
            .chunks_exact(PAGE)
            .enumerate()
        {
            let n = n as u32;
            // Pages that did not change are shared with the one before.
            if let Some(o) = old.get(&n).filter(|o| o.as_ref() == p) {
                pages.push((n, Arc::clone(o)));
            } else if p.iter().any(|b| *b != 0) {
                pages.push((n, Arc::from(p)));
            }
        }
        Snapshot {
            regs: self.cpu.regs.clone(),
            sys: self.sys.clone(),
            noted: self.noted.clone(),
            pages,
        }
    }
    pub fn restore(&mut self, s: &Snapshot) {
        let top = (self.sys.heap.top().max(s.sys.heap.top()) as usize).next_multiple_of(PAGE);
        let mem = &mut self.cpu.mem.bytes_mut()[..top];
        let mut pages = s.pages.iter().peekable();
        for (n, p) in mem.chunks_exact_mut(PAGE).enumerate() {
            match pages.next_if(|(k, _)| *k as usize == n) {
                Some((_, from)) => p.copy_from_slice(from),
                None => p.fill(0),
            }
        }
        self.cpu.regs = s.regs.clone();
        self.sys = s.sys.clone();
        self.noted.clone_from(&s.noted);
    }
}
