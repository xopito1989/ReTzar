//! An interpreter of the 32-bit x86 code of `Tzar.exe`: the integer
//! instructions and the x87 ones, without protection, segments (but `fs`) or
//! MMX, which `cpuid` denies. Instructions are decoded once and kept.
//!
//! The x87 registers are `f64`: the program computes at the 53 bits its C
//! runtime sets, so the results are the same.

/// The memory of the program: addresses from 0 to its length.
pub struct Memory(Vec<u8>);
/// Why the interpreter stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stop {
    /// The code called an address of the host ([`HOST`]).
    Host(u32),
    /// The code called one of [`Cpu::watch`], and waits at its first
    /// instruction.
    Watched(u32),
    /// The steps given are spent.
    Spent,
    /// An access out of memory, or an instruction not known.
    Fault(String),
}
/// Addresses from here on belong to the host: calling one stops the code.
pub const HOST: u32 = 0xf000_0000;
/// The first bytes are never memory: null pointers fault.
const LOW: u32 = 0x1000;

impl Memory {
    pub fn new(len: usize) -> Self {
        Self(vec![0; len])
    }
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.0
    }
    fn at(&self, a: u32, n: usize) -> Option<usize> {
        (a >= LOW && a as usize + n <= self.0.len()).then_some(a as usize)
    }
    pub fn r8(&self, a: u32) -> Option<u8> {
        self.at(a, 1).map(|i| self.0[i])
    }
    pub fn r16(&self, a: u32) -> Option<u16> {
        let i = self.at(a, 2)?;
        Some(u16::from_le_bytes(self.0[i..i + 2].try_into().ok()?))
    }
    #[inline(always)]
    pub fn r32(&self, a: u32) -> Option<u32> {
        if a < LOW {
            return None;
        }
        let i = a as usize;
        let b = self.0.get(i..i + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn r64(&self, a: u32) -> Option<u64> {
        let i = self.at(a, 8)?;
        Some(u64::from_le_bytes(self.0[i..i + 8].try_into().ok()?))
    }
    pub fn w8(&mut self, a: u32, v: u8) -> Option<()> {
        let i = self.at(a, 1)?;
        self.0[i] = v;
        Some(())
    }
    pub fn w16(&mut self, a: u32, v: u16) -> Option<()> {
        let i = self.at(a, 2)?;
        self.0[i..i + 2].copy_from_slice(&v.to_le_bytes());
        Some(())
    }
    #[inline(always)]
    pub fn w32(&mut self, a: u32, v: u32) -> Option<()> {
        if a < LOW {
            return None;
        }
        let i = a as usize;
        self.0.get_mut(i..i + 4)?.copy_from_slice(&v.to_le_bytes());
        Some(())
    }
    pub fn w64(&mut self, a: u32, v: u64) -> Option<()> {
        let i = self.at(a, 8)?;
        self.0[i..i + 8].copy_from_slice(&v.to_le_bytes());
        Some(())
    }
    pub fn slice(&self, a: u32, n: u32) -> Option<&[u8]> {
        let i = self.at(a, n as usize)?;
        Some(&self.0[i..i + n as usize])
    }
    pub fn slice_mut(&mut self, a: u32, n: u32) -> Option<&mut [u8]> {
        let i = self.at(a, n as usize)?;
        Some(&mut self.0[i..i + n as usize])
    }
    /// The bytes at `a` up to a zero.
    pub fn text(&self, a: u32) -> Vec<u8> {
        let from = self.0.get(a as usize..).unwrap_or(&[]);
        if a < LOW {
            return Vec::new();
        }
        let n = from.iter().position(|b| *b == 0).unwrap_or(0);
        from[..n].to_vec()
    }
}

pub const EAX: usize = 0;
pub const ECX: usize = 1;
pub const EDX: usize = 2;
pub const EBX: usize = 3;
pub const ESP: usize = 4;
pub const EBP: usize = 5;
pub const ESI: usize = 6;
pub const EDI: usize = 7;
/// The register that is always zero, for addresses without a base.
const NONE: u8 = 8;
/// `rm` of an operand in memory.
const MEM: u8 = 0xff;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Alu32RR,
    Alu32RM,
    Alu32MR,
    Alu32RI,
    Alu32MI,
    /// The most common ones of the five above, each by itself.
    AddRR,
    OrRR,
    AndRR,
    SubRR,
    XorRR,
    CmpRR,
    AddRI,
    OrRI,
    AndRI,
    SubRI,
    CmpRI,
    AddRM,
    SubRM,
    CmpRM,
    CmpMI,
    CmpMR,
    /// A comparison and the jump that follows it: the condition is in
    /// `size`, and where it goes in `next`.
    CmpRRJcc,
    CmpRIJcc,
    CmpMIJcc,
    CmpRMJcc,
    TestRRJcc,
    /// By size: destination `rm`, source `reg`.
    AluMr,
    /// By size: destination `reg`, source `rm`.
    AluRm,
    AluMi,
    Test32RR,
    TestMr,
    TestMi,
    Mov32RR,
    Mov32RM,
    Mov32MR,
    Mov32RI,
    MovMr,
    MovRm,
    MovMi,
    Lea,
    Inc32,
    Dec32,
    Push32,
    PushRm,
    PushI,
    Pop32,
    PopRm,
    PushA,
    PopA,
    PushF,
    PopF,
    Sahf,
    Lahf,
    Jcc,
    Jmp,
    JmpRm,
    Call,
    CallRm,
    Ret,
    Jcxz,
    Loop,
    Leave,
    Shift,
    ShiftCl,
    Shld,
    Shrd,
    ImulRm,
    ImulRmI,
    Movzx8,
    Movzx16,
    Movsx8,
    Movsx16,
    Movsx8To16,
    Movzx8To16,
    Setcc,
    Cmovcc,
    Bt,
    Bts,
    Btr,
    Btc,
    Bsf,
    Bsr,
    Bswap,
    Xchg,
    XchgReg16,
    Cbw,
    Cwde,
    Cwd,
    Cdq,
    Group3,
    IncRm,
    DecRm,
    Str,
    Clc,
    Stc,
    Cmc,
    Cld,
    Std,
    Nop,
    Cpuid,
    Rdtsc,
    Fpu,
    /// Goes on at `imm`: the end of a run of decoded instructions.
    Goto,
    /// Not an instruction: a function of [`Cpu::watch`] begins here.
    Watch,
    Bad,
}
#[derive(Clone, Copy, Debug)]
struct Insn {
    op: Op,
    /// Bytes of the operands: 1, 2 or 4.
    size: u8,
    sub: u8,
    reg: u8,
    rm: u8,
    base: u8,
    index: u8,
    shift: u8,
    disp: u32,
    imm: u32,
    /// The address after it.
    next: u32,
}

#[derive(Clone, Debug)]
pub struct Regs {
    /// The eight registers; the others are always zero.
    pub r: [u32; 16],
    pub eip: u32,
    pub cf: bool,
    pub of: bool,
    pub df: bool,
    /// Zero when ZF is set, negative when SF is; PF by its low byte.
    zr: u32,
    sr: u32,
    pr: u8,
    pub st: [f64; 8],
    pub top: u8,
    pub cw: u16,
    pub sw: u16,
    /// Instructions run.
    pub count: u64,
}
pub struct Cpu {
    pub regs: Regs,
    pub mem: Memory,
    pub fs: u32,
    /// Functions of the program the host wants to know about.
    /// Before the first instruction runs.
    pub watch: Vec<u32>,
    code: Vec<Insn>,
    /// By address from 0: where it is in `code`, plus one.
    known: Vec<u32>,
    /// Code may only be here: the program's own section.
    text: std::ops::Range<u32>,
}

struct Fetch<'a> {
    m: &'a Memory,
    at: u32,
}
impl Fetch<'_> {
    fn b(&mut self) -> u8 {
        self.at += 1;
        self.m.r8(self.at - 1).unwrap_or(0)
    }
    fn w(&mut self) -> u32 {
        self.b() as u32 | (self.b() as u32) << 8
    }
    fn d(&mut self) -> u32 {
        self.w() | self.w() << 16
    }
    fn sb(&mut self) -> u32 {
        self.b() as i8 as i32 as u32
    }
    fn imm(&mut self, size: u8) -> u32 {
        match size {
            1 => self.b() as u32,
            2 => self.w(),
            _ => self.d(),
        }
    }
}

/// Where the code goes on after an instruction.
enum Go {
    Next,
    /// Past the one after it, already done.
    Skip,
    To(u32),
    Watch,
}
/// The operation by itself, for the most common ones.
fn sharp(i: Insn) -> Insn {
    let op = match (i.op, i.sub) {
        (Op::Alu32RR, 0) => Op::AddRR,
        (Op::Alu32RR, 1) => Op::OrRR,
        (Op::Alu32RR, 4) => Op::AndRR,
        (Op::Alu32RR, 5) => Op::SubRR,
        (Op::Alu32RR, 6) => Op::XorRR,
        (Op::Alu32RR, 7) => Op::CmpRR,
        (Op::Alu32RI, 0) => Op::AddRI,
        (Op::Alu32RI, 1) => Op::OrRI,
        (Op::Alu32RI, 4) => Op::AndRI,
        (Op::Alu32RI, 5) => Op::SubRI,
        (Op::Alu32RI, 7) => Op::CmpRI,
        (Op::Alu32RM, 0) => Op::AddRM,
        (Op::Alu32RM, 5) => Op::SubRM,
        (Op::Alu32RM, 7) => Op::CmpRM,
        (Op::Alu32MI, 7) => Op::CmpMI,
        (Op::Alu32MR, 7) => Op::CmpMR,
        _ => i.op,
    };
    Insn { op, ..i }
}
/// A comparison with the jump `j` that comes right after.
fn fused(i: Insn, j: &Insn) -> Insn {
    let op = match i.op {
        Op::CmpRR => Op::CmpRRJcc,
        Op::CmpRI => Op::CmpRIJcc,
        Op::CmpMI => Op::CmpMIJcc,
        Op::CmpRM => Op::CmpRMJcc,
        Op::Test32RR => Op::TestRRJcc,
        _ => return i,
    };
    Insn {
        op,
        size: j.sub,
        next: j.imm,
        ..i
    }
}

fn decode(m: &Memory, at: u32, fs: u32) -> Insn {
    let mut f = Fetch { m, at };
    let mut i = Insn {
        op: Op::Bad,
        size: 4,
        sub: 0,
        reg: 0,
        rm: MEM,
        base: NONE,
        index: NONE,
        shift: 0,
        disp: 0,
        imm: 0,
        next: 0,
    };
    let (mut rep, mut seg) = (0u8, 0u32);
    let code = loop {
        match f.b() {
            0x66 => i.size = 2,
            0xf2 => rep = 2,
            0xf3 => rep = 1,
            0x64 => seg = fs,
            0x2e | 0x3e | 0x26 | 0x36 | 0xf0 => {}
            c => break c,
        }
    };
    fn modrm(i: &mut Insn, f: &mut Fetch, seg: u32) {
        let b = f.b();
        i.reg = b >> 3 & 7;
        let (md, rm) = (b >> 6, b & 7);
        if md == 3 {
            i.rm = rm;
            return;
        }
        i.disp = seg;
        if rm == 4 {
            let s = f.b();
            let (sh, idx, base) = (s >> 6, s >> 3 & 7, s & 7);
            if idx != 4 {
                i.index = idx;
                i.shift = sh;
            }
            if base == 5 && md == 0 {
                i.disp = i.disp.wrapping_add(f.d());
            } else {
                i.base = base;
            }
        } else if rm == 5 && md == 0 {
            i.disp = i.disp.wrapping_add(f.d());
        } else {
            i.base = rm;
        }
        match md {
            1 => i.disp = i.disp.wrapping_add(f.sb()),
            2 => i.disp = i.disp.wrapping_add(f.d()),
            _ => {}
        }
    }
    let wide = if code & 1 == 1 { i.size } else { 1 };
    match code {
        0x00..=0x3f if code & 7 < 6 => {
            i.sub = code >> 3;
            i.size = wide;
            match code & 7 {
                0 | 1 => {
                    modrm(&mut i, &mut f, seg);
                    i.op = match (wide, i.rm) {
                        (4, MEM) => Op::Alu32MR,
                        (4, _) => Op::Alu32RR,
                        _ => Op::AluMr,
                    };
                }
                2 | 3 => {
                    modrm(&mut i, &mut f, seg);
                    i.op = match (wide, i.rm) {
                        (4, MEM) => Op::Alu32RM,
                        (4, _) => {
                            std::mem::swap(&mut i.reg, &mut i.rm);
                            Op::Alu32RR
                        }
                        _ => Op::AluRm,
                    };
                }
                _ => {
                    i.rm = 0;
                    i.imm = f.imm(wide);
                    i.op = if wide == 4 { Op::Alu32RI } else { Op::AluMi };
                }
            }
        }
        0x40..=0x4f => {
            i.rm = code & 7;
            i.op = match (code < 0x48, i.size) {
                (true, 4) => Op::Inc32,
                (false, 4) => Op::Dec32,
                (true, _) => Op::IncRm,
                (false, _) => Op::DecRm,
            };
        }
        0x50..=0x57 => {
            i.rm = code & 7;
            i.op = if i.size == 4 { Op::Push32 } else { Op::PushRm };
        }
        0x58..=0x5f => {
            i.rm = code & 7;
            i.op = if i.size == 4 { Op::Pop32 } else { Op::PopRm };
        }
        0x60 => i.op = Op::PushA,
        0x61 => i.op = Op::PopA,
        0x68 => {
            i.op = Op::PushI;
            i.imm = f.imm(i.size);
        }
        0x6a => {
            i.op = Op::PushI;
            i.imm = f.sb();
        }
        0x69 | 0x6b => {
            modrm(&mut i, &mut f, seg);
            i.op = Op::ImulRmI;
            i.imm = if code == 0x6b { f.sb() } else { f.imm(i.size) };
        }
        0x70..=0x7f => {
            i.op = Op::Jcc;
            i.sub = code & 15;
            i.imm = f.sb().wrapping_add(f.at);
        }
        0x80..=0x83 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.sub = i.reg;
            i.imm = if code == 0x83 { f.sb() } else { f.imm(wide) };
            i.op = match (wide, i.rm) {
                (4, MEM) => Op::Alu32MI,
                (4, _) => Op::Alu32RI,
                _ => Op::AluMi,
            };
        }
        0x84 | 0x85 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.op = if wide == 4 && i.rm != MEM {
                Op::Test32RR
            } else {
                Op::TestMr
            };
        }
        0x86 | 0x87 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.op = Op::Xchg;
        }
        0x88 | 0x89 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.op = match (wide, i.rm) {
                (4, MEM) => Op::Mov32MR,
                (4, _) => Op::Mov32RR,
                _ => Op::MovMr,
            };
        }
        0x8a | 0x8b => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.op = match (wide, i.rm) {
                (4, MEM) => Op::Mov32RM,
                (4, _) => {
                    std::mem::swap(&mut i.reg, &mut i.rm);
                    Op::Mov32RR
                }
                _ => Op::MovRm,
            };
        }
        0x8d => {
            modrm(&mut i, &mut f, 0);
            i.op = Op::Lea;
        }
        0x8f => {
            modrm(&mut i, &mut f, seg);
            i.op = Op::PopRm;
        }
        0x90 => i.op = Op::Nop,
        0x91..=0x97 => {
            i.reg = 0;
            i.rm = code & 7;
            i.op = if i.size == 4 { Op::Xchg } else { Op::XchgReg16 };
        }
        0x98 => i.op = if i.size == 4 { Op::Cwde } else { Op::Cbw },
        0x99 => i.op = if i.size == 4 { Op::Cdq } else { Op::Cwd },
        0x9b => i.op = Op::Nop,
        0x9c => i.op = Op::PushF,
        0x9d => i.op = Op::PopF,
        0x9e => i.op = Op::Sahf,
        0x9f => i.op = Op::Lahf,
        0xa0..=0xa3 => {
            i.disp = f.d().wrapping_add(seg);
            i.reg = 0;
            i.size = wide;
            i.op = match (code < 0xa2, wide) {
                (true, 4) => Op::Mov32RM,
                (true, _) => Op::MovRm,
                (false, 4) => Op::Mov32MR,
                (false, _) => Op::MovMr,
            };
        }
        0xa4..=0xa7 | 0xaa..=0xaf => {
            i.op = Op::Str;
            i.sub = code & 0xfe;
            i.size = wide;
            i.imm = rep as u32;
        }
        0xa8 | 0xa9 => {
            i.rm = 0;
            i.size = wide;
            i.imm = f.imm(wide);
            i.op = Op::TestMi;
        }
        0xb0..=0xb7 => {
            i.rm = code & 7;
            i.size = 1;
            i.imm = f.b() as u32;
            i.op = Op::MovMi;
        }
        0xb8..=0xbf => {
            i.rm = code & 7;
            i.imm = f.imm(i.size);
            i.op = if i.size == 4 { Op::Mov32RI } else { Op::MovMi };
        }
        0xc0 | 0xc1 | 0xd0..=0xd3 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.sub = i.reg;
            i.op = if code >= 0xd2 { Op::ShiftCl } else { Op::Shift };
            i.imm = if code < 0xd0 { f.b() as u32 & 31 } else { 1 };
        }
        0xc2 => {
            i.imm = f.w();
            i.op = Op::Ret;
        }
        0xc3 => i.op = Op::Ret,
        0xc6 | 0xc7 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.imm = f.imm(wide);
            i.op = Op::MovMi;
        }
        0xc9 => i.op = Op::Leave,
        0xd8..=0xdf => {
            modrm(&mut i, &mut f, seg);
            i.op = Op::Fpu;
            i.sub = code & 7;
        }
        0xe0..=0xe2 => {
            i.sub = code & 3;
            i.imm = f.sb().wrapping_add(f.at);
            i.op = Op::Loop;
        }
        0xe3 => {
            i.imm = f.sb().wrapping_add(f.at);
            i.op = Op::Jcxz;
        }
        0xe8 => {
            i.imm = f.d().wrapping_add(f.at);
            i.op = Op::Call;
        }
        0xe9 => {
            i.imm = f.d().wrapping_add(f.at);
            i.op = Op::Jmp;
        }
        0xeb => {
            i.imm = f.sb().wrapping_add(f.at);
            i.op = Op::Jmp;
        }
        0xf5 => i.op = Op::Cmc,
        0xf8 => i.op = Op::Clc,
        0xf9 => i.op = Op::Stc,
        0xfc => i.op = Op::Cld,
        0xfd => i.op = Op::Std,
        0xf6 | 0xf7 => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.sub = i.reg;
            if i.reg < 2 {
                i.imm = f.imm(wide);
                i.op = Op::TestMi;
            } else {
                i.op = Op::Group3;
            }
        }
        0xfe | 0xff => {
            modrm(&mut i, &mut f, seg);
            i.size = wide;
            i.op = match i.reg {
                0 => Op::IncRm,
                1 => Op::DecRm,
                2 => Op::CallRm,
                4 => Op::JmpRm,
                6 => Op::PushRm,
                _ => Op::Bad,
            };
        }
        0x0f => {
            let c = f.b();
            match c {
                0x31 => i.op = Op::Rdtsc,
                0xa2 => i.op = Op::Cpuid,
                0x40..=0x4f => {
                    modrm(&mut i, &mut f, seg);
                    i.sub = c & 15;
                    i.op = Op::Cmovcc;
                }
                0x80..=0x8f => {
                    i.sub = c & 15;
                    i.imm = f.d().wrapping_add(f.at);
                    i.op = Op::Jcc;
                }
                0x90..=0x9f => {
                    modrm(&mut i, &mut f, seg);
                    i.sub = c & 15;
                    i.size = 1;
                    i.op = Op::Setcc;
                }
                0xa3 | 0xab | 0xb3 | 0xbb => {
                    modrm(&mut i, &mut f, seg);
                    i.sub = 1;
                    i.op = match c {
                        0xa3 => Op::Bt,
                        0xab => Op::Bts,
                        0xb3 => Op::Btr,
                        _ => Op::Btc,
                    };
                }
                0xba => {
                    modrm(&mut i, &mut f, seg);
                    i.imm = f.b() as u32;
                    i.op = match i.reg {
                        4 => Op::Bt,
                        5 => Op::Bts,
                        6 => Op::Btr,
                        7 => Op::Btc,
                        _ => Op::Bad,
                    };
                }
                0xa4 | 0xa5 | 0xac | 0xad => {
                    modrm(&mut i, &mut f, seg);
                    i.sub = c & 1;
                    if c & 1 == 0 {
                        i.imm = f.b() as u32 & 31;
                    }
                    i.op = if c < 0xa8 { Op::Shld } else { Op::Shrd };
                }
                0xaf => {
                    modrm(&mut i, &mut f, seg);
                    i.op = Op::ImulRm;
                }
                0xb6 | 0xb7 | 0xbe | 0xbf => {
                    modrm(&mut i, &mut f, seg);
                    i.op = match (c, i.size) {
                        (0xb6, 4) => Op::Movzx8,
                        (0xb6, _) => Op::Movzx8To16,
                        (0xb7, 2) => Op::MovRm,
                        (0xb7, _) => Op::Movzx16,
                        (0xbe, 4) => Op::Movsx8,
                        (0xbe, _) => Op::Movsx8To16,
                        _ => Op::Movsx16,
                    };
                }
                0xbc => {
                    modrm(&mut i, &mut f, seg);
                    i.op = Op::Bsf;
                }
                0xbd => {
                    modrm(&mut i, &mut f, seg);
                    i.op = Op::Bsr;
                }
                0xc8..=0xcf => {
                    i.rm = c & 7;
                    i.op = Op::Bswap;
                }
                _ => {}
            }
        }
        _ => {}
    }
    i.next = f.at;
    i
}

fn sign(v: u32, size: u8) -> u32 {
    match size {
        1 => v as u8 as i8 as i32 as u32,
        2 => v as u16 as i16 as i32 as u32,
        _ => v,
    }
}
fn mask(v: u32, size: u8) -> u32 {
    match size {
        1 => v & 0xff,
        2 => v & 0xffff,
        _ => v,
    }
}
/// An 80-bit float as `f64`, and back.
pub fn from_ext(m: u64, se: u16) -> f64 {
    let (neg, e) = (se & 0x8000 != 0, (se & 0x7fff) as i32);
    let v = if m == 0 {
        0.0
    } else if e == 0x7fff {
        if m << 1 == 0 { f64::INFINITY } else { f64::NAN }
    } else {
        let p = e - 16383 - 63;
        // In two goes: the first power alone may be out of range.
        let half = p / 2;
        m as f64 * 2f64.powi(half) * 2f64.powi(p - half)
    };
    if neg { -v } else { v }
}
pub fn to_ext(v: f64) -> (u64, u16) {
    let bits = v.to_bits();
    let s = ((bits >> 63) as u16) << 15;
    let (e, f) = ((bits >> 52 & 0x7ff) as i32, bits << 12 >> 12);
    match e {
        0 if f == 0 => (0, s),
        0 => {
            let n = f.leading_zeros();
            (f << n, s | (16383 - 1022 - 52 + 63 - n as i32) as u16)
        }
        0x7ff => (1 << 63 | f << 11, s | 0x7fff),
        _ => (1 << 63 | f << 11, s | (e - 1023 + 16383) as u16),
    }
}

type Flow = Result<(), String>;
fn gone(at: u32) -> String {
    format!("memory access at {at:#x}")
}

impl Cpu {
    pub fn new(mem: Memory, text: std::ops::Range<u32>, fs: u32) -> Self {
        let known = vec![0; text.len()];
        Self {
            regs: Regs {
                r: [0; 16],
                eip: 0,
                cf: false,
                of: false,
                df: false,
                zr: 1,
                sr: 0,
                pr: 0,
                st: [0.0; 8],
                top: 0,
                cw: 0x27f,
                sw: 0,
                count: 0,
            },
            mem,
            fs,
            watch: Vec::new(),
            code: Vec::with_capacity(1 << 18),
            known,
            text,
        }
    }
    fn locate(&mut self, at: u32) -> Result<usize, Stop> {
        let Some(slot) = at.checked_sub(self.text.start) else {
            return Err(Stop::Fault(format!("jump to {at:#x}")));
        };
        match self.known.get(slot as usize) {
            None if at >= HOST => {
                self.regs.eip = at;
                Err(Stop::Host(at))
            }
            None => Err(Stop::Fault(format!("jump to {at:#x}"))),
            Some(0) => {
                let first = self.code.len();
                let mut a = at;
                loop {
                    let slot = (a - self.text.start) as usize;
                    if a >= self.text.end || self.known[slot] != 0 {
                        self.code.push(Insn {
                            op: Op::Goto,
                            imm: a,
                            ..decode(&self.mem, at, self.fs)
                        });
                        break;
                    }
                    let i = sharp(decode(&self.mem, a, self.fs));
                    if i.op == Op::Jcc
                        && self.code.len() > first
                        && let Some(before) = self.code.last_mut()
                        && !self.watch.contains(&a)
                    {
                        *before = fused(*before, &i);
                    }
                    if self.watch.contains(&a) {
                        self.known[slot] = self.code.len() as u32 + 1;
                        self.code.push(Insn {
                            op: Op::Watch,
                            imm: a,
                            ..i
                        });
                        self.code.push(i);
                        a = i.next;
                        continue;
                    }
                    self.known[slot] = self.code.len() as u32 + 1;
                    self.code.push(i);
                    if matches!(i.op, Op::Jmp | Op::JmpRm | Op::Ret | Op::Bad) {
                        break;
                    }
                    a = i.next;
                }
                Ok(first)
            }
            Some(n) => Ok(*n as usize - 1),
        }
    }
    #[inline(always)]
    fn ea(&self, i: &Insn) -> u32 {
        let r = &self.regs.r;
        r[i.base as usize & 15]
            .wrapping_add(r[i.index as usize & 15] << (i.shift & 3))
            .wrapping_add(i.disp)
    }
    #[inline(always)]
    fn l32(&self, a: u32) -> Result<u32, String> {
        match self.mem.r32(a) {
            Some(v) => Ok(v),
            None => Err(gone(a)),
        }
    }
    #[inline(always)]
    fn s32(&mut self, a: u32, v: u32) -> Flow {
        match self.mem.w32(a, v) {
            Some(()) => Ok(()),
            None => Err(gone(a)),
        }
    }
    fn load(&self, a: u32, size: u8) -> Result<u32, String> {
        match size {
            1 => self.mem.r8(a).map(u32::from),
            2 => self.mem.r16(a).map(u32::from),
            _ => self.mem.r32(a),
        }
        .ok_or_else(|| gone(a))
    }
    fn store(&mut self, a: u32, v: u32, size: u8) -> Flow {
        match size {
            1 => self.mem.w8(a, v as u8),
            2 => self.mem.w16(a, v as u16),
            _ => self.mem.w32(a, v),
        }
        .ok_or_else(|| gone(a))
    }
    fn reg(&self, n: u8, size: u8) -> u32 {
        let r = &self.regs.r;
        match size {
            1 if n < 4 => r[n as usize] & 0xff,
            1 => r[n as usize - 4] >> 8 & 0xff,
            2 => r[n as usize] & 0xffff,
            _ => r[n as usize],
        }
    }
    fn set_reg(&mut self, n: u8, v: u32, size: u8) {
        let r = &mut self.regs.r;
        match size {
            1 if n < 4 => r[n as usize] = r[n as usize] & !0xff | v & 0xff,
            1 => r[n as usize - 4] = r[n as usize - 4] & !0xff00 | (v & 0xff) << 8,
            2 => r[n as usize] = r[n as usize] & !0xffff | v & 0xffff,
            _ => r[n as usize] = v,
        }
    }
    fn get_rm(&self, i: &Insn, size: u8) -> Result<u32, String> {
        if i.rm == MEM {
            self.load(self.ea(i), size)
        } else {
            Ok(self.reg(i.rm, size))
        }
    }
    fn set_rm(&mut self, i: &Insn, v: u32, size: u8) -> Flow {
        if i.rm == MEM {
            self.store(self.ea(i), v, size)
        } else {
            self.set_reg(i.rm, v, size);
            Ok(())
        }
    }
    #[inline(always)]
    fn nz(&mut self, v: u32) {
        self.regs.zr = v;
        self.regs.sr = v;
        self.regs.pr = v as u8;
    }
    #[inline(always)]
    fn alu32(&mut self, op: u8, a: u32, b: u32) -> u32 {
        let g = &mut self.regs;
        let v = match op {
            0 => {
                let v = a.wrapping_add(b);
                g.cf = v < a;
                g.of = ((a ^ v) & (b ^ v)) >> 31 != 0;
                v
            }
            1 => {
                g.cf = false;
                g.of = false;
                a | b
            }
            2 => {
                let w = a as u64 + b as u64 + g.cf as u64;
                let v = w as u32;
                g.cf = w >> 32 != 0;
                g.of = ((a ^ v) & (b ^ v)) >> 31 != 0;
                v
            }
            3 => {
                let w = (a as u64).wrapping_sub(b as u64).wrapping_sub(g.cf as u64);
                let v = w as u32;
                g.cf = w >> 32 != 0;
                g.of = ((a ^ b) & (a ^ v)) >> 31 != 0;
                v
            }
            4 => {
                g.cf = false;
                g.of = false;
                a & b
            }
            6 => {
                g.cf = false;
                g.of = false;
                a ^ b
            }
            _ => {
                let v = a.wrapping_sub(b);
                g.cf = a < b;
                g.of = ((a ^ b) & (a ^ v)) >> 31 != 0;
                v
            }
        };
        self.nz(v);
        v
    }
    /// Of one or two bytes: as of four, on the high ones.
    fn alu(&mut self, op: u8, a: u32, b: u32, size: u8) -> u32 {
        if size == 4 {
            return self.alu32(op, a, b);
        }
        let sh = 32 - 8 * size as u32;
        let carry = self.regs.cf as u32;
        let (a, b) = (a << sh, b << sh);
        let v = match op {
            2 => {
                let w = a as u64 + b as u64 + ((carry as u64) << sh);
                let v = w as u32;
                self.regs.cf = w >> 32 != 0;
                self.regs.of = ((a ^ v) & (b ^ v)) >> 31 != 0;
                v
            }
            3 => {
                let w = (a as u64)
                    .wrapping_sub(b as u64)
                    .wrapping_sub((carry as u64) << sh);
                let v = w as u32;
                self.regs.cf = w >> 32 != 0;
                self.regs.of = ((a ^ b) & (a ^ v)) >> 31 != 0;
                v
            }
            _ => self.alu32(op, a, b),
        };
        let v = ((v as i32) >> sh) as u32;
        self.nz(v);
        mask(v, size)
    }
    /// The jump done with the comparison before it.
    #[inline(always)]
    fn jump(&mut self, i: &Insn) -> Go {
        self.regs.count += 1;
        if self.cond(i.size) {
            Go::To(i.next)
        } else {
            Go::Skip
        }
    }
    #[inline(always)]
    fn cond(&self, c: u8) -> bool {
        let g = &self.regs;
        let v = match c >> 1 {
            0 => g.of,
            1 => g.cf,
            2 => g.zr == 0,
            3 => g.cf || g.zr == 0,
            4 => g.sr >> 31 != 0,
            5 => g.pr.count_ones() & 1 == 0,
            6 => (g.sr >> 31 != 0) != g.of,
            _ => g.zr == 0 || (g.sr >> 31 != 0) != g.of,
        };
        v ^ (c & 1 != 0)
    }
    pub fn flags(&self) -> u32 {
        let g = &self.regs;
        g.cf as u32
            | 2
            | ((g.pr.count_ones() & 1 == 0) as u32) << 2
            | ((g.zr == 0) as u32) << 6
            | (g.sr >> 31) << 7
            | 1 << 9
            | (g.df as u32) << 10
            | (g.of as u32) << 11
    }
    pub fn set_low_flags(&mut self, v: u32) {
        let g = &mut self.regs;
        g.cf = v & 1 != 0;
        g.pr = (v & 4 == 0) as u8;
        g.zr = (v & 0x40 == 0) as u32;
        g.sr = (v & 0x80) << 24;
    }
    #[inline(always)]
    pub fn push(&mut self, v: u32) -> Flow {
        let sp = self.regs.r[ESP].wrapping_sub(4);
        self.s32(sp, v)?;
        self.regs.r[ESP] = sp;
        Ok(())
    }
    #[inline(always)]
    pub fn pop(&mut self) -> Result<u32, String> {
        let v = self.l32(self.regs.r[ESP])?;
        self.regs.r[ESP] = self.regs.r[ESP].wrapping_add(4);
        Ok(v)
    }
    fn shift(&mut self, op: u8, a: u32, n: u32, size: u8) -> u32 {
        let bits = 8 * size as u32;
        if n == 0 {
            return a;
        }
        let g = &mut self.regs;
        let v = match op {
            0 | 1 => {
                let k = n % bits;
                let v = if k == 0 {
                    a
                } else if op == 0 {
                    mask(a << k | a >> (bits - k), size)
                } else {
                    mask(a >> k | a << (bits - k), size)
                };
                let high = v >> (bits - 1) & 1;
                if op == 0 {
                    g.cf = v & 1 != 0;
                    g.of = high != v & 1;
                } else {
                    g.cf = high != 0;
                    g.of = high != v >> (bits - 2) & 1;
                }
                return v;
            }
            2 | 3 => {
                let mut v = a;
                for _ in 0..n % (bits + 1) {
                    let c = g.cf as u32;
                    if op == 2 {
                        g.cf = v >> (bits - 1) & 1 != 0;
                        v = mask(v << 1 | c, size);
                    } else {
                        g.cf = v & 1 != 0;
                        v = v >> 1 | c << (bits - 1);
                    }
                }
                let high = v >> (bits - 1) & 1 != 0;
                g.of = high
                    != if op == 2 {
                        g.cf
                    } else {
                        v >> (bits - 2) & 1 != 0
                    };
                return v;
            }
            5 => {
                g.cf = (a as u64) >> (n - 1) & 1 != 0;
                g.of = a >> (bits - 1) & 1 != 0;
                (a as u64 >> n) as u32
            }
            7 => {
                let s = sign(a, size) as i32 as i64;
                g.cf = s >> (n - 1) & 1 != 0;
                g.of = false;
                (s >> n) as u32
            }
            _ => {
                let w = (a as u64) << n;
                g.cf = w >> bits & 1 != 0;
                g.of = (w >> (bits - 1) & 1 != 0) != g.cf;
                w as u32
            }
        };
        self.nz(sign(v, size));
        mask(v, size)
    }

    /// Run up to `steps` instructions, from `eip`.
    pub fn run(&mut self, steps: u64) -> Stop {
        let mut at = match self.locate(self.regs.eip) {
            Ok(at) => at,
            Err(s) => return s,
        };
        // It waits here because the host was told already.
        if self.code[at].op == Op::Watch {
            at += 1;
        }
        let end = self.regs.count + steps;
        loop {
            let i = self.code[at];
            self.regs.count += 1;
            match self.exec(&i) {
                Ok(Go::Next) => at += 1,
                Ok(Go::Skip) => at += 2,
                Ok(Go::To(to)) => {
                    if self.regs.count >= end {
                        self.regs.eip = to;
                        return Stop::Spent;
                    }
                    match self.locate(to) {
                        Ok(n) => at = n,
                        Err(s) => return s,
                    }
                }
                Ok(Go::Watch) => {
                    self.regs.eip = i.imm;
                    return Stop::Watched(i.imm);
                }
                Err(why) => {
                    let eip = self.address(at);
                    self.regs.eip = eip;
                    return Stop::Fault(format!("{why}, at {eip:#x}"));
                }
            }
        }
    }
    fn address(&self, at: usize) -> u32 {
        // Rare: a search in the table.
        let n = at as u32 + 1;
        (self.known.iter().position(|k| *k == n)).map_or(0, |p| p as u32 + self.text.start)
    }

    #[inline(always)]
    fn exec(&mut self, i: &Insn) -> Result<Go, String> {
        let (reg, rm) = (i.reg as usize & 7, i.rm as usize & 7);
        match i.op {
            Op::Alu32RR => {
                let v = self.alu32(i.sub, self.regs.r[rm], self.regs.r[reg]);
                if i.sub != 7 {
                    self.regs.r[rm] = v;
                }
            }
            Op::Alu32RM => {
                let b = self.l32(self.ea(i))?;
                let v = self.alu32(i.sub, self.regs.r[reg], b);
                if i.sub != 7 {
                    self.regs.r[reg] = v;
                }
            }
            Op::Alu32MR => {
                let a = self.ea(i);
                let m = self.l32(a)?;
                let v = self.alu32(i.sub, m, self.regs.r[reg]);
                if i.sub != 7 {
                    self.s32(a, v)?;
                }
            }
            Op::Alu32RI => {
                let v = self.alu32(i.sub, self.regs.r[rm], i.imm);
                if i.sub != 7 {
                    self.regs.r[rm] = v;
                }
            }
            Op::Alu32MI => {
                let a = self.ea(i);
                let m = self.l32(a)?;
                let v = self.alu32(i.sub, m, i.imm);
                if i.sub != 7 {
                    self.s32(a, v)?;
                }
            }
            Op::AddRR => self.regs.r[rm] = self.alu32(0, self.regs.r[rm], self.regs.r[reg]),
            Op::OrRR => self.regs.r[rm] = self.alu32(1, self.regs.r[rm], self.regs.r[reg]),
            Op::AndRR => self.regs.r[rm] = self.alu32(4, self.regs.r[rm], self.regs.r[reg]),
            Op::SubRR => self.regs.r[rm] = self.alu32(5, self.regs.r[rm], self.regs.r[reg]),
            Op::XorRR => self.regs.r[rm] = self.alu32(6, self.regs.r[rm], self.regs.r[reg]),
            Op::CmpRR => {
                self.alu32(7, self.regs.r[rm], self.regs.r[reg]);
            }
            Op::AddRI => self.regs.r[rm] = self.alu32(0, self.regs.r[rm], i.imm),
            Op::OrRI => self.regs.r[rm] = self.alu32(1, self.regs.r[rm], i.imm),
            Op::AndRI => self.regs.r[rm] = self.alu32(4, self.regs.r[rm], i.imm),
            Op::SubRI => self.regs.r[rm] = self.alu32(5, self.regs.r[rm], i.imm),
            Op::CmpRI => {
                self.alu32(7, self.regs.r[rm], i.imm);
            }
            Op::AddRM => {
                let b = self.l32(self.ea(i))?;
                self.regs.r[reg] = self.alu32(0, self.regs.r[reg], b);
            }
            Op::SubRM => {
                let b = self.l32(self.ea(i))?;
                self.regs.r[reg] = self.alu32(5, self.regs.r[reg], b);
            }
            Op::CmpRM => {
                let b = self.l32(self.ea(i))?;
                self.alu32(7, self.regs.r[reg], b);
            }
            Op::CmpMI => {
                let m = self.l32(self.ea(i))?;
                self.alu32(7, m, i.imm);
            }
            Op::CmpMR => {
                let m = self.l32(self.ea(i))?;
                self.alu32(7, m, self.regs.r[reg]);
            }
            Op::CmpRRJcc => {
                self.alu32(7, self.regs.r[rm], self.regs.r[reg]);
                return Ok(self.jump(i));
            }
            Op::CmpRIJcc => {
                self.alu32(7, self.regs.r[rm], i.imm);
                return Ok(self.jump(i));
            }
            Op::CmpMIJcc => {
                let m = self.l32(self.ea(i))?;
                self.alu32(7, m, i.imm);
                return Ok(self.jump(i));
            }
            Op::CmpRMJcc => {
                let b = self.l32(self.ea(i))?;
                self.alu32(7, self.regs.r[reg], b);
                return Ok(self.jump(i));
            }
            Op::TestRRJcc => {
                self.alu32(4, self.regs.r[rm], self.regs.r[reg]);
                return Ok(self.jump(i));
            }
            Op::AluMr => {
                let a = self.get_rm(i, i.size)?;
                let v = self.alu(i.sub, a, self.reg(i.reg, i.size), i.size);
                if i.sub != 7 {
                    self.set_rm(i, v, i.size)?;
                }
            }
            Op::AluRm => {
                let b = self.get_rm(i, i.size)?;
                let v = self.alu(i.sub, self.reg(i.reg, i.size), b, i.size);
                if i.sub != 7 {
                    self.set_reg(i.reg, v, i.size);
                }
            }
            Op::AluMi => {
                let a = self.get_rm(i, i.size)?;
                let v = self.alu(i.sub, a, i.imm, i.size);
                if i.sub != 7 {
                    self.set_rm(i, v, i.size)?;
                }
            }
            Op::Test32RR => {
                self.alu32(4, self.regs.r[rm], self.regs.r[reg]);
            }
            Op::TestMr => {
                let a = self.get_rm(i, i.size)?;
                self.alu(4, a, self.reg(i.reg, i.size), i.size);
            }
            Op::TestMi => {
                let a = self.get_rm(i, i.size)?;
                self.alu(4, a, i.imm, i.size);
            }
            Op::Mov32RR => self.regs.r[rm] = self.regs.r[reg],
            Op::Mov32RM => self.regs.r[reg] = self.l32(self.ea(i))?,
            Op::Mov32MR => self.s32(self.ea(i), self.regs.r[reg])?,
            Op::Mov32RI => self.regs.r[rm] = i.imm,
            Op::MovMr => self.set_rm(i, self.reg(i.reg, i.size), i.size)?,
            Op::MovRm => {
                let v = self.get_rm(i, i.size)?;
                self.set_reg(i.reg, v, i.size);
            }
            Op::MovMi => self.set_rm(i, i.imm, i.size)?,
            Op::Lea => {
                let v = self.ea(i);
                self.set_reg(i.reg, v, i.size);
            }
            Op::Inc32 => {
                let a = self.regs.r[rm];
                let v = a.wrapping_add(1);
                self.regs.of = v == 0x8000_0000;
                self.nz(v);
                self.regs.r[rm] = v;
            }
            Op::Dec32 => {
                let a = self.regs.r[rm];
                let v = a.wrapping_sub(1);
                self.regs.of = a == 0x8000_0000;
                self.nz(v);
                self.regs.r[rm] = v;
            }
            Op::IncRm | Op::DecRm => {
                let a = self.get_rm(i, i.size)?;
                let cf = self.regs.cf;
                let v = self.alu(if i.op == Op::IncRm { 0 } else { 5 }, a, 1, i.size);
                self.regs.cf = cf;
                self.set_rm(i, v, i.size)?;
            }
            Op::Push32 => self.push(self.regs.r[rm])?,
            Op::PushI if i.size == 4 => self.push(i.imm)?,
            Op::PushI => {
                let sp = self.regs.r[ESP].wrapping_sub(2);
                self.store(sp, i.imm, 2)?;
                self.regs.r[ESP] = sp;
            }
            Op::PushRm => {
                let v = self.get_rm(i, i.size)?;
                let sp = self.regs.r[ESP].wrapping_sub(i.size as u32);
                self.store(sp, v, i.size)?;
                self.regs.r[ESP] = sp;
            }
            Op::Pop32 => {
                let v = self.pop()?;
                self.regs.r[rm] = v;
            }
            Op::PopRm => {
                let v = self.load(self.regs.r[ESP], i.size)?;
                self.regs.r[ESP] = self.regs.r[ESP].wrapping_add(i.size as u32);
                self.set_rm(i, v, i.size)?;
            }
            Op::PushA => {
                let r = self.regs.r;
                for v in &r[..8] {
                    self.push(*v)?;
                }
            }
            Op::PopA => {
                for n in (0..8).rev() {
                    let v = self.pop()?;
                    if n != ESP {
                        self.regs.r[n] = v;
                    }
                }
            }
            Op::PushF => self.push(self.flags())?,
            Op::PopF => {
                let v = self.pop()?;
                self.set_low_flags(v);
                self.regs.df = v & 0x400 != 0;
                self.regs.of = v & 0x800 != 0;
            }
            Op::Sahf => self.set_low_flags(self.regs.r[EAX] >> 8),
            Op::Lahf => self.set_reg(4, self.flags() & 0xd7, 1),
            Op::Jcc => {
                if self.cond(i.sub) {
                    return Ok(Go::To(i.imm));
                }
            }
            Op::Jmp => return Ok(Go::To(i.imm)),
            // Neither is an instruction.
            Op::Goto => {
                self.regs.count -= 1;
                return Ok(Go::To(i.imm));
            }
            Op::Watch => {
                self.regs.count -= 1;
                return Ok(Go::Watch);
            }
            Op::JmpRm => return self.get_rm(i, 4).map(Go::To),
            Op::Call => {
                self.push(i.next)?;
                return Ok(Go::To(i.imm));
            }
            Op::CallRm => {
                let to = self.get_rm(i, 4)?;
                self.push(i.next)?;
                return Ok(Go::To(to));
            }
            Op::Ret => {
                let to = self.pop()?;
                self.regs.r[ESP] = self.regs.r[ESP].wrapping_add(i.imm);
                return Ok(Go::To(to));
            }
            Op::Jcxz => {
                if self.regs.r[ECX] == 0 {
                    return Ok(Go::To(i.imm));
                }
            }
            Op::Loop => {
                self.regs.r[ECX] = self.regs.r[ECX].wrapping_sub(1);
                let zero = self.regs.zr == 0;
                if self.regs.r[ECX] != 0 && (i.sub == 2 || zero == (i.sub == 1)) {
                    return Ok(Go::To(i.imm));
                }
            }
            Op::Leave => {
                self.regs.r[ESP] = self.regs.r[EBP];
                self.regs.r[EBP] = self.pop()?;
            }
            Op::Shift | Op::ShiftCl => {
                let n = if i.op == Op::Shift {
                    i.imm
                } else {
                    self.regs.r[ECX] & 31
                };
                let a = self.get_rm(i, i.size)?;
                let v = self.shift(i.sub, a, n, i.size);
                self.set_rm(i, v, i.size)?;
            }
            Op::Shld | Op::Shrd => {
                let n = if i.sub == 0 {
                    i.imm
                } else {
                    self.regs.r[ECX] & 31
                };
                if n != 0 && i.size == 4 {
                    let (a, b) = (self.get_rm(i, 4)?, self.regs.r[reg]);
                    let v = if i.op == Op::Shld {
                        self.regs.cf = a >> (32 - n) & 1 != 0;
                        a << n | b >> (32 - n)
                    } else {
                        self.regs.cf = a >> (n - 1) & 1 != 0;
                        a >> n | b << (32 - n)
                    };
                    self.regs.of = (a ^ v) >> 31 != 0;
                    self.nz(v);
                    self.set_rm(i, v, 4)?;
                } else if n != 0 {
                    return Err("shld of 16 bits".into());
                }
            }
            Op::ImulRm | Op::ImulRmI => {
                let a = sign(self.get_rm(i, i.size)?, i.size) as i32 as i64;
                let b = if i.op == Op::ImulRm {
                    self.reg(i.reg, i.size)
                } else {
                    i.imm
                };
                let w = a * sign(b, i.size) as i32 as i64;
                let v = sign(w as u32, i.size);
                self.regs.cf = v as i32 as i64 != w;
                self.regs.of = self.regs.cf;
                self.set_reg(i.reg, v, i.size);
            }
            Op::Movzx8 => self.regs.r[reg] = self.get_rm(i, 1)?,
            Op::Movzx16 => self.regs.r[reg] = self.get_rm(i, 2)?,
            Op::Movsx8 => self.regs.r[reg] = sign(self.get_rm(i, 1)?, 1),
            Op::Movsx16 => self.regs.r[reg] = sign(self.get_rm(i, 2)?, 2),
            Op::Movsx8To16 => {
                let v = sign(self.get_rm(i, 1)?, 1);
                self.set_reg(i.reg, v, 2);
            }
            Op::Movzx8To16 => {
                let v = self.get_rm(i, 1)?;
                self.set_reg(i.reg, v, 2);
            }
            Op::Setcc => self.set_rm(i, self.cond(i.sub) as u32, 1)?,
            Op::Cmovcc => {
                let v = self.get_rm(i, i.size)?;
                if self.cond(i.sub) {
                    self.set_reg(i.reg, v, i.size);
                }
            }
            Op::Bt | Op::Bts | Op::Btr | Op::Btc => {
                let bits = 8 * i.size as u32;
                let n = if i.sub == 1 {
                    self.reg(i.reg, i.size)
                } else {
                    i.imm
                };
                let mut j = *i;
                if i.rm == MEM && i.sub == 1 {
                    let step = (sign(n, i.size) as i32).div_euclid(bits as i32);
                    j.disp = j.disp.wrapping_add((step * i.size as i32) as u32);
                }
                let a = self.get_rm(&j, i.size)?;
                let bit = 1 << (n % bits);
                self.regs.cf = a & bit != 0;
                match i.op {
                    Op::Bts => self.set_rm(&j, a | bit, i.size)?,
                    Op::Btr => self.set_rm(&j, a & !bit, i.size)?,
                    Op::Btc => self.set_rm(&j, a ^ bit, i.size)?,
                    _ => {}
                }
            }
            Op::Bsf | Op::Bsr => {
                let a = self.get_rm(i, i.size)?;
                self.regs.zr = a;
                if a != 0 {
                    let v = if i.op == Op::Bsf {
                        a.trailing_zeros()
                    } else {
                        31 - a.leading_zeros()
                    };
                    self.set_reg(i.reg, v, i.size);
                }
            }
            Op::Bswap => self.regs.r[rm] = self.regs.r[rm].swap_bytes(),
            Op::Xchg | Op::XchgReg16 => {
                let (a, b) = (self.get_rm(i, i.size)?, self.reg(i.reg, i.size));
                self.set_rm(i, b, i.size)?;
                self.set_reg(i.reg, a, i.size);
            }
            Op::Cbw => {
                let v = sign(self.regs.r[EAX], 1);
                self.set_reg(0, v, 2);
            }
            Op::Cwde => self.regs.r[EAX] = sign(self.regs.r[EAX], 2),
            Op::Cwd => {
                let v = sign(self.regs.r[EAX], 2) >> 16;
                self.set_reg(2, v, 2);
            }
            Op::Cdq => self.regs.r[EDX] = ((self.regs.r[EAX] as i32) >> 31) as u32,
            Op::Group3 => self.group3(i)?,
            Op::Str => self.string(i)?,
            Op::Clc => self.regs.cf = false,
            Op::Stc => self.regs.cf = true,
            Op::Cmc => self.regs.cf = !self.regs.cf,
            Op::Cld => self.regs.df = false,
            Op::Std => self.regs.df = true,
            Op::Nop => {}
            Op::Cpuid => {
                // A Pentium without MMX: the plain routines, one path for all.
                let r = &mut self.regs.r;
                let (a, b, c, d) = match r[EAX] {
                    0 => (1, 0x756e_6547, 0x6c65_746e, 0x4965_6e69),
                    _ => (0x52c, 0, 0, 0x11),
                };
                (r[EAX], r[EBX], r[ECX], r[EDX]) = (a, b, c, d);
            }
            Op::Rdtsc => {
                self.regs.r[EAX] = self.regs.count as u32;
                self.regs.r[EDX] = (self.regs.count >> 32) as u32;
            }
            Op::Fpu => self.fpu(i)?,
            Op::Bad => return Err("instruction not known".into()),
        }
        Ok(Go::Next)
    }
    #[inline(never)]
    fn group3(&mut self, i: &Insn) -> Flow {
        let a = self.get_rm(i, i.size)?;
        let bits = 8 * i.size as u32;
        match i.sub {
            2 => self.set_rm(i, !a, i.size)?,
            3 => {
                let v = self.alu(5, 0, a, i.size);
                self.set_rm(i, v, i.size)?;
            }
            4 | 5 => {
                let x = self.reg(0, i.size);
                let w = if i.sub == 4 {
                    x as u64 * a as u64
                } else {
                    (sign(x, i.size) as i32 as i64 * sign(a, i.size) as i32 as i64) as u64
                };
                let (lo, hi) = (w as u32, (w >> bits) as u32);
                if i.size == 1 {
                    self.set_reg(0, lo, 2);
                } else {
                    self.set_reg(0, lo, i.size);
                    self.set_reg(2, hi, i.size);
                }
                let over = if i.sub == 4 {
                    mask(hi, i.size) != 0
                } else {
                    sign(lo, i.size) as i32 as i64 != w as i64
                };
                self.regs.cf = over;
                self.regs.of = over;
            }
            _ => {
                if a == 0 {
                    return Err("division by zero".into());
                }
                let x = match i.size {
                    1 => self.reg(0, 2) as u64,
                    2 => self.reg(0, 2) as u64 | (self.reg(2, 2) as u64) << 16,
                    _ => self.regs.r[EAX] as u64 | (self.regs.r[EDX] as u64) << 32,
                };
                let (q, r) = if i.sub == 6 {
                    let (q, r) = (x / a as u64, x % a as u64);
                    if q >> bits != 0 {
                        return Err("division overflow".into());
                    }
                    (q as u32, r as u32)
                } else {
                    let s = 64 - 2 * bits;
                    let x = (x << s) as i64 >> s;
                    let a = sign(a, i.size) as i32 as i64;
                    let (q, r) = (x.wrapping_div(a), x.wrapping_rem(a));
                    if sign(q as u32, i.size) as i32 as i64 != q {
                        return Err("division overflow".into());
                    }
                    (q as u32, r as u32)
                };
                if i.size == 1 {
                    self.set_reg(0, q, 1);
                    self.set_reg(4, r, 1);
                } else {
                    self.set_reg(0, q, i.size);
                    self.set_reg(2, r, i.size);
                }
            }
        }
        Ok(())
    }
    #[inline(never)]
    fn string(&mut self, i: &Insn) -> Flow {
        let size = i.size as u32;
        let step = if self.regs.df {
            size.wrapping_neg()
        } else {
            size
        };
        let rep = i.imm;
        let mut n = if rep == 0 { 1 } else { self.regs.r[ECX] };
        // The common ones at once.
        if rep != 0 && !self.regs.df && n > 0 {
            let len = n.checked_mul(size).ok_or("string too long")?;
            let (s, d) = (self.regs.r[ESI], self.regs.r[EDI]);
            match i.sub {
                0xaa => {
                    let v = self.regs.r[EAX].to_le_bytes();
                    let out = self.mem.slice_mut(d, len).ok_or_else(|| gone(d))?;
                    if size == 1 {
                        out.fill(v[0]);
                    } else {
                        for c in out.chunks_exact_mut(size as usize) {
                            c.copy_from_slice(&v[..size as usize]);
                        }
                    }
                    self.regs.r[EDI] = d.wrapping_add(len);
                    self.regs.r[ECX] = 0;
                    return Ok(());
                }
                0xa4 if d <= s || d >= s.saturating_add(len) => {
                    self.mem.slice(s, len).ok_or_else(|| gone(s))?;
                    self.mem.slice(d, len).ok_or_else(|| gone(d))?;
                    let from = s as usize..(s + len) as usize;
                    // Forwards onto an earlier place: as `memmove` does,
                    // unless closer than one item, which the program never is.
                    self.mem.bytes_mut().copy_within(from, d as usize);
                    self.regs.r[ESI] = s.wrapping_add(len);
                    self.regs.r[EDI] = d.wrapping_add(len);
                    self.regs.r[ECX] = 0;
                    return Ok(());
                }
                _ => {}
            }
        }
        while n > 0 {
            let (s, d) = (self.regs.r[ESI], self.regs.r[EDI]);
            match i.sub {
                0xa4 => {
                    let v = self.load(s, i.size)?;
                    self.store(d, v, i.size)?;
                }
                0xa6 => {
                    let (a, b) = (self.load(s, i.size)?, self.load(d, i.size)?);
                    self.alu(7, a, b, i.size);
                }
                0xaa => self.store(d, self.regs.r[EAX], i.size)?,
                0xac => {
                    let v = self.load(s, i.size)?;
                    self.set_reg(0, v, i.size);
                }
                _ => {
                    let b = self.load(d, i.size)?;
                    self.alu(7, self.reg(0, i.size), b, i.size);
                }
            }
            if matches!(i.sub, 0xa4 | 0xa6 | 0xac) {
                self.regs.r[ESI] = s.wrapping_add(step);
            }
            if i.sub != 0xac {
                self.regs.r[EDI] = d.wrapping_add(step);
            }
            if rep == 0 {
                return Ok(());
            }
            n -= 1;
            self.regs.r[ECX] = n;
            if matches!(i.sub, 0xa6 | 0xae) && (self.regs.zr == 0) != (rep == 1) {
                break;
            }
        }
        Ok(())
    }

    fn st(&self, n: u8) -> f64 {
        self.regs.st[(self.regs.top + n) as usize & 7]
    }
    fn set_st(&mut self, n: u8, v: f64) {
        self.regs.st[(self.regs.top + n) as usize & 7] = v;
    }
    pub fn fpush(&mut self, v: f64) {
        self.regs.top = self.regs.top.wrapping_sub(1) & 7;
        self.set_st(0, v);
    }
    fn fpop(&mut self) -> f64 {
        let v = self.st(0);
        self.regs.top = (self.regs.top + 1) & 7;
        v
    }
    fn fcom(&mut self, a: f64, b: f64) {
        let c = match a.partial_cmp(&b) {
            None => 0x4500,
            Some(std::cmp::Ordering::Less) => 0x100,
            Some(std::cmp::Ordering::Equal) => 0x4000,
            Some(std::cmp::Ordering::Greater) => 0,
        };
        self.regs.sw = self.regs.sw & !0x4700 | c;
    }
    /// The precision the control word asks for.
    fn fit(&self, v: f64) -> f64 {
        if self.regs.cw & 0x300 == 0 {
            v as f32 as f64
        } else {
            v
        }
    }
    fn round(&self, v: f64) -> f64 {
        match self.regs.cw >> 10 & 3 {
            0 => v.round_ties_even(),
            1 => v.floor(),
            2 => v.ceil(),
            _ => v.trunc(),
        }
    }
    fn farith(&self, op: u8, a: f64, b: f64) -> f64 {
        self.fit(match op {
            0 => a + b,
            1 => a * b,
            4 => a - b,
            5 => b - a,
            6 => a / b,
            _ => b / a,
        })
    }
    fn status(&self) -> u32 {
        (self.regs.sw & !0x3800 | (self.regs.top as u16) << 11) as u32
    }
    #[inline(never)]
    fn fpu(&mut self, i: &Insn) -> Flow {
        let unknown = || {
            Err(format!(
                "x87 instruction not known: d{:x} /{} {}",
                8 + i.sub,
                i.reg,
                i.rm
            ))
        };
        if i.rm == MEM {
            let a = self.ea(i);
            let f32at = |m: &Memory| m.r32(a).map(|v| f32::from_bits(v) as f64);
            let f64at = |m: &Memory| m.r64(a).map(f64::from_bits);
            let none = || gone(a);
            match (i.sub, i.reg) {
                (0 | 2 | 4 | 6, op) => {
                    let b = match i.sub {
                        0 => f32at(&self.mem),
                        2 => self.mem.r32(a).map(|v| v as i32 as f64),
                        4 => f64at(&self.mem),
                        _ => self.mem.r16(a).map(|v| v as i16 as f64),
                    }
                    .ok_or_else(none)?;
                    let x = self.st(0);
                    if op == 2 || op == 3 {
                        self.fcom(x, b);
                        if op == 3 {
                            self.fpop();
                        }
                    } else {
                        self.set_st(0, self.farith(op, x, b));
                    }
                }
                (1, 0) => {
                    let v = f32at(&self.mem).ok_or_else(none)?;
                    self.fpush(v);
                }
                (5, 0) => {
                    let v = f64at(&self.mem).ok_or_else(none)?;
                    self.fpush(v);
                }
                (1, 2 | 3) => {
                    self.s32(a, (self.st(0) as f32).to_bits())?;
                    if i.reg == 3 {
                        self.fpop();
                    }
                }
                (5, 2 | 3) => {
                    self.mem.w64(a, self.st(0).to_bits()).ok_or_else(none)?;
                    if i.reg == 3 {
                        self.fpop();
                    }
                }
                (1, 5) => self.regs.cw = self.mem.r16(a).ok_or_else(none)?,
                (1, 7) => self.store(a, self.regs.cw as u32, 2)?,
                (5, 7) => self.store(a, self.status(), 2)?,
                (3, 0) => {
                    let v = self.l32(a)? as i32;
                    self.fpush(v as f64);
                }
                (7, 0) => {
                    let v = self.mem.r16(a).ok_or_else(none)? as i16;
                    self.fpush(v as f64);
                }
                (7, 5) => {
                    let v = self.mem.r64(a).ok_or_else(none)? as i64;
                    self.fpush(v as f64);
                }
                (3 | 7, 1..=3) => {
                    let v = self.st(0);
                    let v = if i.reg == 1 { v.trunc() } else { self.round(v) };
                    if i.sub == 3 {
                        let ok = (-2147483648.0..2147483648.0).contains(&v);
                        self.s32(a, if ok { v as i32 as u32 } else { 0x8000_0000 })?;
                    } else {
                        let ok = (-32768.0..32768.0).contains(&v);
                        self.store(a, if ok { v as i32 as u32 } else { 0x8000 }, 2)?;
                    }
                    if i.reg != 2 {
                        self.fpop();
                    }
                }
                (7, 7) | (5, 1) => {
                    let v = self.st(0);
                    let v = if i.sub == 5 { v.trunc() } else { self.round(v) };
                    let ok = (-9.223372036854775808e18..9.223372036854775808e18).contains(&v);
                    let v = if ok { v as i64 } else { i64::MIN };
                    self.mem.w64(a, v as u64).ok_or_else(none)?;
                    self.fpop();
                }
                (3, 5) => {
                    let m = self.mem.r64(a).ok_or_else(none)?;
                    let e = self.mem.r16(a + 8).ok_or_else(none)?;
                    self.fpush(from_ext(m, e));
                }
                (3, 7) => {
                    let (m, e) = to_ext(self.st(0));
                    self.mem.w64(a, m).ok_or_else(none)?;
                    self.store(a + 8, e as u32, 2)?;
                    self.fpop();
                }
                _ => return unknown(),
            }
            return Ok(());
        }
        let n = i.rm;
        let (x, y) = (self.st(0), self.st(n));
        match (i.sub, i.reg) {
            (0, 2) => self.fcom(x, y),
            (0, 3) => {
                self.fcom(x, y);
                self.fpop();
            }
            (0, op) => self.set_st(0, self.farith(op, x, y)),
            // The reversed ones are encoded the other way round here.
            (4 | 6, op) if op < 2 || op > 3 => {
                let v = match op {
                    4 => self.fit(x - y),
                    5 => self.fit(y - x),
                    6 => self.fit(x / y),
                    7 => self.fit(y / x),
                    _ => self.farith(op, y, x),
                };
                self.set_st(n, v);
                if i.sub == 6 {
                    self.fpop();
                }
            }
            (6, 3) if n == 1 => {
                self.fcom(x, y);
                self.fpop();
                self.fpop();
            }
            (2, 5) if n == 1 => {
                self.fcom(x, y);
                self.fpop();
                self.fpop();
            }
            (1, 0) => self.fpush(y),
            (1, 1) => {
                self.set_st(0, y);
                self.set_st(n, x);
            }
            (1, 2) => {}
            (1, 4) => match n {
                0 => self.set_st(0, -x),
                1 => self.set_st(0, x.abs()),
                4 => self.fcom(x, 0.0),
                5 => {
                    let c = if x.is_nan() {
                        0x100
                    } else if x.is_infinite() {
                        0x500
                    } else if x == 0.0 {
                        0x4000
                    } else {
                        0x400
                    };
                    let s = if x.is_sign_negative() { 0x200 } else { 0 };
                    self.regs.sw = self.regs.sw & !0x4700 | c | s;
                }
                _ => return unknown(),
            },
            (1, 5) => {
                use std::f64::consts::*;
                self.fpush(match n {
                    0 => 1.0,
                    1 => LOG2_10,
                    2 => LOG2_E,
                    3 => PI,
                    4 => LOG10_2,
                    5 => LN_2,
                    6 => 0.0,
                    _ => return unknown(),
                });
            }
            (1, 6) => match n {
                0 => self.set_st(0, x.exp2() - 1.0),
                1 => {
                    self.fpop();
                    let y = self.st(0);
                    self.set_st(0, y * x.log2());
                }
                2 => {
                    self.set_st(0, x.tan());
                    self.regs.sw &= !0x400;
                    self.fpush(1.0);
                }
                3 => {
                    self.fpop();
                    let y = self.st(0);
                    self.set_st(0, y.atan2(x));
                }
                5 => {
                    let y = self.st(1);
                    self.set_st(0, x - (x / y).round_ties_even() * y);
                    self.regs.sw &= !0x4700;
                }
                _ => return unknown(),
            },
            (1, 7) => match n {
                0 => {
                    // The quotient's low bits go to C0, C3 and C1.
                    let y = self.st(1);
                    let q = (x / y).trunc().abs() as u64;
                    self.set_st(0, x % y);
                    let c =
                        (q as u16 >> 2 & 1) << 8 | (q as u16 >> 1 & 1) << 14 | (q as u16 & 1) << 9;
                    self.regs.sw = self.regs.sw & !0x4700 | c;
                }
                1 => {
                    self.fpop();
                    let y = self.st(0);
                    self.set_st(0, y * (x + 1.0).log2());
                }
                2 => self.set_st(0, self.fit(x.sqrt())),
                3 => {
                    self.set_st(0, x.sin());
                    self.fpush(x.cos());
                    self.regs.sw &= !0x400;
                }
                4 => self.set_st(0, self.round(x)),
                5 => {
                    let k = self.st(1).trunc().clamp(-4000.0, 4000.0) as i32;
                    self.set_st(0, x * 2f64.powi(k / 2) * 2f64.powi(k - k / 2));
                }
                6 | 7 => {
                    self.set_st(0, if n == 6 { x.sin() } else { x.cos() });
                    self.regs.sw &= !0x400;
                }
                _ => return unknown(),
            },
            (3, 4) if n == 2 => self.regs.sw &= 0x7f00,
            (3, 4) if n == 3 => {
                self.regs.cw = 0x37f;
                self.regs.sw = 0;
                self.regs.top = 0;
            }
            (5, 0) => {}
            (5, 2) => self.set_st(n, x),
            (5, 3) => {
                self.set_st(n, x);
                self.fpop();
            }
            (5, 4) => self.fcom(x, y),
            (5, 5) => {
                self.fcom(x, y);
                self.fpop();
            }
            (7, 4) if n == 0 => {
                let v = self.status();
                self.set_reg(0, v, 2);
            }
            _ => return unknown(),
        }
        Ok(())
    }
}
