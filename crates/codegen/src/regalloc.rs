use std::collections::{HashMap, HashSet};

use crate::error::{CodegenError, Result};
use crate::ir::{CmpCond, VReg};
use crate::lower::{LoweredFunc, MInst};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Reg8 {
    A = 0,
    B = 1,
    C = 2,
    D = 3,
    E = 4,
    H = 5,
    L = 6,
}

impl Reg8 {
    pub const ALL: [Self; 7] = [
        Self::A,
        Self::B,
        Self::C,
        Self::D,
        Self::E,
        Self::H,
        Self::L,
    ];

    pub const GPRS: [Self; 6] = [Self::B, Self::C, Self::D, Self::E, Self::H, Self::L];

    pub fn name(self) -> &'static str {
        match self {
            Self::A => "a",
            Self::B => "b",
            Self::C => "c",
            Self::D => "d",
            Self::E => "e",
            Self::H => "h",
            Self::L => "l",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reg16 {
    BC,
    DE,
    HL,
}

impl Reg16 {
    pub const ALL: [Self; 3] = [Self::BC, Self::DE, Self::HL];

    pub fn name(self) -> &'static str {
        match self {
            Self::BC => "bc",
            Self::DE => "de",
            Self::HL => "hl",
        }
    }

    pub fn hi(self) -> Reg8 {
        match self {
            Self::BC => Reg8::B,
            Self::DE => Reg8::D,
            Self::HL => Reg8::H,
        }
    }

    pub fn lo(self) -> Reg8 {
        match self {
            Self::BC => Reg8::C,
            Self::DE => Reg8::E,
            Self::HL => Reg8::L,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Loc {
    R8(Reg8),
    R16(Reg16),
    Spill(u16),
}

#[derive(Clone, Debug)]
pub enum Sm83Op {
    Comment(String),
    Label(String),
    AddSp(i16),
    Push(Reg16),
    Pop(Reg16),
    LdR8Imm(Reg8, u8),
    LdR8R8(Reg8, Reg8),
    LdR16Imm(Reg16, u16),
    LdR16Sym(Reg16, String),
    AddAR8(Reg8),
    AddAImm(u8),
    AdcAR8(Reg8),
    AdcAImm(u8),
    SubR8(Reg8),
    SbcAR8(Reg8),
    AndR8(Reg8),
    OrR8(Reg8),
    XorR8(Reg8),
    Cpl,
    IncA,
    IncHl,
    AddHl(Reg16),
    LdHlSp(u16),
    LdHlFrameArg(u16),
    LdR8FromHl(Reg8),
    LdHlFromR8(Reg8),
    CmpBool {
        cond: CmpCond,
        signed: bool,
        lhs: Reg8,
        rhs: Reg8,
        dst: Reg8,
    },
    Cmp16Bool {
        cond: CmpCond,
        lhs: Reg16,
        rhs: Reg16,
        dst: Reg8,
    },
    Shift8 {
        left: bool,
        signed: bool,
        dst: Reg8,
        lhs: Reg8,
        cnt: Reg8,
    },
    Shift16 {
        left: bool,
        signed: bool,
        dst: Reg16,
        lhs: Reg16,
        cnt: Reg8,
    },
    MemCopyLoop {
        dst: Reg16,
        src: Reg16,
        size: u16,
    },
    Call(String),
    CallHl,
    Jp(String),
    JpNz(String),
    Ret,
}

#[derive(Clone, Debug)]
pub struct AllocatedFn {
    pub symbol: String,
    pub ops: Vec<Sm83Op>,
}

fn inst_uses_defs(inst: &MInst) -> (Vec<VReg>, Vec<VReg>) {
    match inst {
        MInst::Arg { dst, .. }
        | MInst::LoadImm { dst, .. }
        | MInst::StackAddr { dst, .. }
        | MInst::SymAddr { dst, .. } => (vec![], vec![*dst]),
        MInst::Mov { dst, src, .. }
        | MInst::Neg { dst, src }
        | MInst::Not { dst, src, .. }
        | MInst::ZExt { dst, src }
        | MInst::SExt { dst, src } => (vec![*src], vec![*dst]),
        MInst::Add { dst, lhs, rhs, .. }
        | MInst::Sub { dst, lhs, rhs, .. }
        | MInst::And { dst, lhs, rhs, .. }
        | MInst::Or { dst, lhs, rhs, .. }
        | MInst::Xor { dst, lhs, rhs, .. }
        | MInst::Shl { dst, lhs, rhs, .. }
        | MInst::Shr { dst, lhs, rhs, .. }
        | MInst::Cmp { dst, lhs, rhs, .. } => (vec![*lhs, *rhs], vec![*dst]),
        MInst::Load { dst, addr, .. } => (vec![*addr], vec![*dst]),
        MInst::Store { addr, val, .. } => (vec![*addr, *val], vec![]),
        MInst::MemCopy { dst, src, .. } => (vec![*dst, *src], vec![]),
        MInst::Call { args, dst, .. } => (
            args.iter().map(|(v, _)| *v).collect(),
            dst.map(|(d, _)| d).into_iter().collect(),
        ),
        MInst::CallIndirect {
            fn_ptr, args, dst, ..
        } => {
            let mut u: Vec<VReg> = args.iter().map(|(v, _)| *v).collect();
            u.push(*fn_ptr);
            (u, dst.map(|(d, _)| d).into_iter().collect())
        }
        MInst::Jump { .. } => (vec![], vec![]),
        MInst::Branch { cond, .. } => (vec![*cond], vec![]),
        MInst::Ret { val } => (val.map(|(v, _)| v).into_iter().collect(), vec![]),
    }
}

struct AllocState<'a> {
    vreg_bits: &'a HashMap<VReg, u8>,
    occupant: [Option<VReg>; 7],
    locs: HashMap<VReg, Loc>,
    spill_slots: HashMap<VReg, u16>,
    next_spill: u16,
    sp_adjust: u16,
    ops: Vec<Sm83Op>,
}

impl<'a> AllocState<'a> {
    fn new(vreg_bits: &'a HashMap<VReg, u8>, local_stack_bytes: u16) -> Self {
        Self {
            vreg_bits,
            occupant: [None; 7],
            locs: HashMap::new(),
            spill_slots: HashMap::new(),
            next_spill: local_stack_bytes,
            sp_adjust: 0,
            ops: Vec::new(),
        }
    }

    fn bits(&self, v: VReg) -> u8 {
        self.vreg_bits.get(&v).copied().unwrap_or(8)
    }

    fn ensure_spill_slot(&mut self, v: VReg) -> Result<u16> {
        if let Some(&slot) = self.spill_slots.get(&v) {
            return Ok(slot);
        }
        let bytes = if self.bits(v) <= 8 { 1u16 } else { 2u16 };
        let slot = self.next_spill;
        self.next_spill =
            self.next_spill
                .checked_add(bytes)
                .ok_or_else(|| CodegenError::Regalloc {
                    detail: "spill frame overflow".to_string(),
                })?;
        self.spill_slots.insert(v, slot);
        Ok(slot)
    }

    fn is_free8(&self, r: Reg8) -> bool {
        self.occupant[r as usize].is_none()
    }

    fn is_free16(&self, p: Reg16) -> bool {
        self.is_free8(p.hi()) && self.is_free8(p.lo())
    }

    fn set8(&mut self, r: Reg8, v: VReg) {
        self.occupant[r as usize] = Some(v);
        self.locs.insert(v, Loc::R8(r));
    }

    fn set16(&mut self, p: Reg16, v: VReg) {
        self.occupant[p.hi() as usize] = Some(v);
        self.occupant[p.lo() as usize] = Some(v);
        self.locs.insert(v, Loc::R16(p));
    }

    fn clear_vreg(&mut self, v: VReg) {
        for slot in &mut self.occupant {
            if *slot == Some(v) {
                *slot = None;
            }
        }
    }

    fn spill_reg_to_slot(&mut self, v: VReg) -> Result<u16> {
        let slot = self.ensure_spill_slot(v)?;
        let adj_slot = slot + self.sp_adjust;
        let Some(loc) = self.locs.get(&v).copied() else {
            return Ok(slot);
        };
        match loc {
            Loc::Spill(s) => return Ok(s),
            Loc::R8(r) => {
                if r == Reg8::H || r == Reg8::L {
                    // Save HL via A if needed, or push/pop HL.
                    let need_a = !self.is_free8(Reg8::A);
                    if need_a {
                        self.ops.push(Sm83Op::Push(Reg16::HL));
                    }
                    self.ops.push(Sm83Op::LdR8R8(Reg8::A, r));
                    self.ops
                        .push(Sm83Op::LdHlSp(if need_a { adj_slot + 2 } else { adj_slot }));
                    self.ops.push(Sm83Op::LdHlFromR8(Reg8::A));
                    if need_a {
                        self.ops.push(Sm83Op::Pop(Reg16::HL));
                    }
                } else {
                    let hl_live = !self.is_free16(Reg16::HL);
                    if hl_live {
                        self.ops.push(Sm83Op::Push(Reg16::HL));
                    }
                    self.ops.push(Sm83Op::LdHlSp(if hl_live {
                        adj_slot + 2
                    } else {
                        adj_slot
                    }));
                    self.ops.push(Sm83Op::LdHlFromR8(r));
                    if hl_live {
                        self.ops.push(Sm83Op::Pop(Reg16::HL));
                    }
                }
            }
            Loc::R16(p) => {
                if p == Reg16::HL {
                    let lo = p.lo();
                    let hi = p.hi();
                    // Move HL to BC/DE if free, otherwise use A + push/pop.
                    if let Some(free_p) = [Reg16::BC, Reg16::DE]
                        .into_iter()
                        .find(|&cand| self.is_free16(cand))
                    {
                        self.ops.push(Sm83Op::LdR8R8(free_p.lo(), lo));
                        self.ops.push(Sm83Op::LdR8R8(free_p.hi(), hi));
                        self.ops.push(Sm83Op::LdHlSp(adj_slot));
                        self.ops.push(Sm83Op::LdHlFromR8(free_p.lo()));
                        self.ops.push(Sm83Op::IncHl);
                        self.ops.push(Sm83Op::LdHlFromR8(free_p.hi()));
                    } else {
                        self.ops.push(Sm83Op::Push(Reg16::HL));
                        self.ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::L));
                        self.ops.push(Sm83Op::LdHlSp(adj_slot + 2));
                        self.ops.push(Sm83Op::LdHlFromR8(Reg8::A));
                        self.ops.push(Sm83Op::Pop(Reg16::HL));
                        self.ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::H));
                        self.ops.push(Sm83Op::LdHlSp(adj_slot + 1));
                        self.ops.push(Sm83Op::LdHlFromR8(Reg8::A));
                    }
                } else {
                    let hl_live = !self.is_free16(Reg16::HL);
                    if hl_live {
                        self.ops.push(Sm83Op::Push(Reg16::HL));
                    }
                    self.ops.push(Sm83Op::LdHlSp(if hl_live {
                        adj_slot + 2
                    } else {
                        adj_slot
                    }));
                    self.ops.push(Sm83Op::LdHlFromR8(p.lo()));
                    self.ops.push(Sm83Op::IncHl);
                    self.ops.push(Sm83Op::LdHlFromR8(p.hi()));
                    if hl_live {
                        self.ops.push(Sm83Op::Pop(Reg16::HL));
                    }
                }
            }
        }
        self.clear_vreg(v);
        self.locs.insert(v, Loc::Spill(slot));
        Ok(slot)
    }

    fn load_slot_into8(&mut self, slot: u16, r: Reg8) {
        let adj_slot = slot + self.sp_adjust;
        let hl_live = !self.is_free16(Reg16::HL) && r != Reg8::H && r != Reg8::L;
        if hl_live {
            self.ops.push(Sm83Op::Push(Reg16::HL));
        }
        self.ops.push(Sm83Op::LdHlSp(if hl_live {
            adj_slot + 2
        } else {
            adj_slot
        }));
        self.ops.push(Sm83Op::LdR8FromHl(r));
        if hl_live {
            self.ops.push(Sm83Op::Pop(Reg16::HL));
        }
    }

    fn load_slot_into16(&mut self, slot: u16, p: Reg16) {
        let adj_slot = slot + self.sp_adjust;
        if p == Reg16::HL {
            // Load via A into H/L? Better: ld hl, sp+slot; ld a, [hl]; inc hl; ld h, [hl]; ld l, a!
            self.ops.push(Sm83Op::LdHlSp(adj_slot));
            self.ops.push(Sm83Op::LdR8FromHl(Reg8::A));
            self.ops.push(Sm83Op::IncHl);
            self.ops.push(Sm83Op::LdR8FromHl(Reg8::H));
            self.ops.push(Sm83Op::LdR8R8(Reg8::L, Reg8::A));
        } else {
            let hl_live = !self.is_free16(Reg16::HL);
            if hl_live {
                self.ops.push(Sm83Op::Push(Reg16::HL));
            }
            self.ops.push(Sm83Op::LdHlSp(if hl_live {
                adj_slot + 2
            } else {
                adj_slot
            }));
            self.ops.push(Sm83Op::LdR8FromHl(p.lo()));
            self.ops.push(Sm83Op::IncHl);
            self.ops.push(Sm83Op::LdR8FromHl(p.hi()));
            if hl_live {
                self.ops.push(Sm83Op::Pop(Reg16::HL));
            }
        }
    }

    fn evict_farthest8(
        &mut self,
        next_use: &HashMap<VReg, usize>,
        forbid: &[Reg8],
    ) -> Result<Reg8> {
        let candidate = Reg8::ALL
            .into_iter()
            .filter(|r| !forbid.contains(r))
            .max_by_key(|&r| {
                self.occupant[r as usize]
                    .map(|v| next_use.get(&v).copied().unwrap_or(usize::MAX))
                    .unwrap_or(usize::MAX)
            })
            .expect("at least one 8-bit register available");
        if let Some(v) = self.occupant[candidate as usize] {
            self.spill_reg_to_slot(v)?;
        }
        Ok(candidate)
    }

    fn evict_farthest16(
        &mut self,
        next_use: &HashMap<VReg, usize>,
        forbid: &[Reg16],
    ) -> Result<Reg16> {
        let candidate = Reg16::ALL
            .into_iter()
            .filter(|p| !forbid.contains(p))
            .max_by_key(|&p| {
                let d_hi = self.occupant[p.hi() as usize]
                    .map(|v| next_use.get(&v).copied().unwrap_or(usize::MAX))
                    .unwrap_or(usize::MAX);
                let d_lo = self.occupant[p.lo() as usize]
                    .map(|v| next_use.get(&v).copied().unwrap_or(usize::MAX))
                    .unwrap_or(usize::MAX);
                d_hi.min(d_lo)
            })
            .expect("at least one 16-bit pair available");
        if let Some(v) = self.occupant[candidate.hi() as usize] {
            self.spill_reg_to_slot(v)?;
        }
        if let Some(v) = self.occupant[candidate.lo() as usize] {
            self.spill_reg_to_slot(v)?;
        }
        Ok(candidate)
    }

    fn alloc8(
        &mut self,
        v: VReg,
        preferred: &[Reg8],
        next_use: &HashMap<VReg, usize>,
        forbid: &[Reg8],
    ) -> Result<Reg8> {
        if let Some(Loc::R8(r)) = self.locs.get(&v).copied()
            && !forbid.contains(&r)
        {
            return Ok(r);
        }
        for &r in preferred {
            if !forbid.contains(&r) && self.is_free8(r) {
                self.set8(r, v);
                return Ok(r);
            }
        }
        for r in Reg8::ALL {
            if !forbid.contains(&r) && self.is_free8(r) {
                self.set8(r, v);
                return Ok(r);
            }
        }
        let r = self.evict_farthest8(next_use, forbid)?;
        self.set8(r, v);
        Ok(r)
    }

    fn alloc16(
        &mut self,
        v: VReg,
        preferred: &[Reg16],
        next_use: &HashMap<VReg, usize>,
        forbid: &[Reg16],
    ) -> Result<Reg16> {
        if let Some(Loc::R16(p)) = self.locs.get(&v).copied()
            && !forbid.contains(&p)
        {
            return Ok(p);
        }
        for &p in preferred {
            if !forbid.contains(&p) && self.is_free16(p) {
                self.set16(p, v);
                return Ok(p);
            }
        }
        for p in Reg16::ALL {
            if !forbid.contains(&p) && self.is_free16(p) {
                self.set16(p, v);
                return Ok(p);
            }
        }
        let p = self.evict_farthest16(next_use, forbid)?;
        self.set16(p, v);
        Ok(p)
    }

    fn ensure_in_reg8(
        &mut self,
        v: VReg,
        preferred: &[Reg8],
        next_use: &HashMap<VReg, usize>,
        forbid: &[Reg8],
    ) -> Result<Reg8> {
        match self.locs.get(&v).copied() {
            Some(Loc::R8(r)) if !forbid.contains(&r) => Ok(r),
            Some(Loc::R8(old)) => {
                let r = self.alloc8(v, preferred, next_use, forbid)?;
                self.occupant[old as usize] = None;
                self.ops.push(Sm83Op::LdR8R8(r, old));
                Ok(r)
            }
            Some(Loc::Spill(slot)) => {
                let r = self.alloc8(v, preferred, next_use, forbid)?;
                self.load_slot_into8(slot, r);
                Ok(r)
            }
            Some(Loc::R16(p)) => Ok(p.lo()),
            None => self.alloc8(v, preferred, next_use, forbid),
        }
    }

    fn ensure_in_reg16(
        &mut self,
        v: VReg,
        preferred: &[Reg16],
        next_use: &HashMap<VReg, usize>,
        forbid: &[Reg16],
    ) -> Result<Reg16> {
        match self.locs.get(&v).copied() {
            Some(Loc::R16(p)) if !forbid.contains(&p) => Ok(p),
            Some(Loc::R16(old)) => {
                let p = self.alloc16(v, preferred, next_use, forbid)?;
                self.occupant[old.hi() as usize] = None;
                self.occupant[old.lo() as usize] = None;
                self.ops.push(Sm83Op::LdR8R8(p.lo(), old.lo()));
                self.ops.push(Sm83Op::LdR8R8(p.hi(), old.hi()));
                Ok(p)
            }
            Some(Loc::Spill(slot)) => {
                let p = self.alloc16(v, preferred, next_use, forbid)?;
                self.load_slot_into16(slot, p);
                Ok(p)
            }
            _ => self.alloc16(v, preferred, next_use, forbid),
        }
    }

    fn vacate8(&mut self, r: Reg8) -> Result<()> {
        if let Some(v) = self.occupant[r as usize] {
            self.spill_reg_to_slot(v)?;
        }
        Ok(())
    }

    fn vacate16(&mut self, p: Reg16) -> Result<()> {
        if let Some(v) = self.occupant[p.hi() as usize] {
            self.spill_reg_to_slot(v)?;
        }
        if let Some(v) = self.occupant[p.lo() as usize] {
            self.spill_reg_to_slot(v)?;
        }
        Ok(())
    }

    fn flush_all_live(&mut self, live: &HashSet<VReg>) -> Result<()> {
        let mut to_flush: Vec<VReg> = live
            .iter()
            .copied()
            .filter(|v| matches!(self.locs.get(v), Some(Loc::R8(_) | Loc::R16(_))))
            .collect();
        to_flush.sort_by_key(|v| v.0);
        for v in to_flush {
            self.spill_reg_to_slot(v)?;
        }
        Ok(())
    }
}

fn emit_add_hl_offset(state: &mut AllocState, offset: i16) {
    if offset == 0 {
        return;
    }
    let off = offset as u16;
    state.ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::L));
    state.ops.push(Sm83Op::AddAImm((off & 0xff) as u8));
    state.ops.push(Sm83Op::LdR8R8(Reg8::L, Reg8::A));
    state.ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::H));
    state.ops.push(Sm83Op::AdcAImm(((off >> 8) & 0xff) as u8));
    state.ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
}

pub fn allocate(lowered: LoweredFunc) -> Result<AllocatedFn> {
    let n = lowered.blocks.len();
    let mut live_in: Vec<HashSet<VReg>> = vec![HashSet::new(); n];
    let mut live_out: Vec<HashSet<VReg>> = vec![HashSet::new(); n];

    let mut block_uses = vec![HashSet::new(); n];
    let mut block_defs = vec![HashSet::new(); n];
    for (b_idx, bb) in lowered.blocks.iter().enumerate() {
        for inst in &bb.insts {
            let (uses, defs) = inst_uses_defs(inst);
            for u in uses {
                if !block_defs[b_idx].contains(&u) {
                    block_uses[b_idx].insert(u);
                }
            }
            for d in defs {
                block_defs[b_idx].insert(d);
            }
        }
    }

    let mut changed = true;
    while changed {
        changed = false;
        for b_idx in (0..n).rev() {
            let mut out = HashSet::new();
            for &succ in &lowered.blocks[b_idx].succs {
                out.extend(&live_in[succ]);
            }
            let mut inn = block_uses[b_idx].clone();
            for &v in &out {
                if !block_defs[b_idx].contains(&v) {
                    inn.insert(v);
                }
            }
            if out != live_out[b_idx] || inn != live_in[b_idx] {
                live_out[b_idx] = out;
                live_in[b_idx] = inn;
                changed = true;
            }
        }
    }

    let mut state = AllocState::new(&lowered.vreg_bits, lowered.local_stack_bytes);
    // Pre-assign cross-block spill slots so all blocks agree on cross-block locations.
    let mut cross_block: Vec<VReg> = live_in
        .iter()
        .chain(live_out.iter())
        .flat_map(|s| s.iter().copied())
        .collect();
    cross_block.sort_by_key(|v| v.0);
    cross_block.dedup();
    for v in &cross_block {
        state.ensure_spill_slot(*v)?;
    }

    let label = |bb: usize| format!(".bb{bb}");
    let mut body_ops = Vec::new();

    for (b_idx, bb) in lowered.blocks.iter().enumerate() {
        state.occupant = [None; 7];
        state.locs.clear();
        for &v in &live_in[b_idx] {
            let slot = state.spill_slots[&v];
            state.locs.insert(v, Loc::Spill(slot));
        }
        state.ops.clear();

        // Precompute next-use distances per instruction in this block.
        let m = bb.insts.len();
        let mut next_uses: Vec<HashMap<VReg, usize>> = vec![HashMap::new(); m + 1];
        for &v in &live_out[b_idx] {
            next_uses[m].insert(v, m);
        }
        for i in (0..m).rev() {
            let mut map = next_uses[i + 1].clone();
            let (uses, defs) = inst_uses_defs(&bb.insts[i]);
            for d in defs {
                map.remove(&d);
            }
            for u in uses {
                map.insert(u, i);
            }
            next_uses[i] = map;
        }

        // Handle entry Args together at the start of bb0 (before .bb0: label if bb0 is a branch target)
        // so incoming registers don't clobber each other and loop back-edges agree on Loc::Spill.
        let mut start_idx = 0;
        if b_idx == 0 {
            let mut arg_reg_cursor = 0usize;
            let mut stack_arg_off = 0u16;
            while start_idx < m {
                if let MInst::Arg { dst, bits, .. } = &bb.insts[start_idx] {
                    if *bits <= 8 {
                        if arg_reg_cursor < 5 {
                            let reg = match arg_reg_cursor {
                                0 => Reg8::A,
                                1 => Reg8::B,
                                2 => Reg8::C,
                                3 => Reg8::D,
                                4 => Reg8::E,
                                _ => unreachable!(),
                            };
                            arg_reg_cursor += 1;
                            state.set8(reg, *dst);
                        } else {
                            let r = state.alloc8(*dst, &Reg8::GPRS, &HashMap::new(), &[])?;
                            state.ops.push(Sm83Op::LdHlFrameArg(stack_arg_off));
                            state.ops.push(Sm83Op::LdR8FromHl(r));
                            stack_arg_off += 2;
                        }
                    } else if arg_reg_cursor <= 2 {
                        let pair = match arg_reg_cursor {
                            0 | 1 => {
                                arg_reg_cursor = 2;
                                Reg16::BC
                            }
                            2 => {
                                arg_reg_cursor = 4;
                                Reg16::DE
                            }
                            _ => unreachable!(),
                        };
                        state.set16(pair, *dst);
                    } else {
                        let p = state.alloc16(
                            *dst,
                            &[Reg16::BC, Reg16::DE],
                            &HashMap::new(),
                            &[Reg16::HL],
                        )?;
                        state.ops.push(Sm83Op::LdHlFrameArg(stack_arg_off));
                        state.ops.push(Sm83Op::LdR8FromHl(p.lo()));
                        state.ops.push(Sm83Op::IncHl);
                        state.ops.push(Sm83Op::LdR8FromHl(p.hi()));
                        stack_arg_off += 2;
                    }
                    start_idx += 1;
                } else {
                    break;
                }
            }
            if !bb.preds.is_empty() && start_idx > 0 {
                let arg_vregs: HashSet<VReg> = bb.insts[..start_idx]
                    .iter()
                    .filter_map(|inst| match inst {
                        MInst::Arg { dst, .. } => Some(*dst),
                        _ => None,
                    })
                    .collect();
                state.flush_all_live(&arg_vregs)?;
            }
        }
        if b_idx > 0 || !bb.preds.is_empty() {
            state.ops.push(Sm83Op::Label(label(b_idx)));
        }

        for (i_idx, inst) in bb.insts.iter().enumerate().skip(start_idx) {
            let nu = &next_uses[i_idx + 1];
            match inst {
                MInst::Arg { .. } => {}
                MInst::LoadImm { dst, imm, bits } => {
                    if *bits <= 8 {
                        let r = state.alloc8(*dst, &Reg8::GPRS, nu, &[])?;
                        state.ops.push(Sm83Op::LdR8Imm(r, *imm as u8));
                    } else {
                        let p = state.alloc16(*dst, &[Reg16::BC, Reg16::DE, Reg16::HL], nu, &[])?;
                        state.ops.push(Sm83Op::LdR16Imm(p, *imm));
                    }
                }
                MInst::Mov { dst, src, bits } => {
                    if *bits <= 8 {
                        let s = state.ensure_in_reg8(*src, &Reg8::ALL, nu, &[])?;
                        let d = state.alloc8(*dst, &Reg8::GPRS, nu, &[s])?;
                        if d != s {
                            state.ops.push(Sm83Op::LdR8R8(d, s));
                        }
                    } else {
                        let s = state.ensure_in_reg16(*src, &Reg16::ALL, nu, &[])?;
                        let d =
                            state.alloc16(*dst, &[Reg16::BC, Reg16::DE, Reg16::HL], nu, &[s])?;
                        if d != s {
                            state.ops.push(Sm83Op::LdR8R8(d.lo(), s.lo()));
                            state.ops.push(Sm83Op::LdR8R8(d.hi(), s.hi()));
                        }
                    }
                }
                MInst::ZExt { dst, src } => {
                    let s = state.ensure_in_reg8(*src, &Reg8::ALL, nu, &[])?;
                    let d = state.alloc16(*dst, &[Reg16::BC, Reg16::DE, Reg16::HL], nu, &[])?;
                    if d.lo() != s {
                        state.ops.push(Sm83Op::LdR8R8(d.lo(), s));
                    }
                    state.ops.push(Sm83Op::LdR8Imm(d.hi(), 0));
                }
                MInst::SExt { dst, src } => {
                    let s = state.ensure_in_reg8(*src, &[Reg8::A], nu, &[])?;
                    state.vacate8(Reg8::A)?;
                    if s != Reg8::A {
                        state.ops.push(Sm83Op::LdR8R8(Reg8::A, s));
                    }
                    let d = state.alloc16(*dst, &[Reg16::BC, Reg16::DE, Reg16::HL], nu, &[])?;
                    state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                    state.ops.push(Sm83Op::AddAR8(Reg8::A));
                    state.ops.push(Sm83Op::SbcAR8(Reg8::A));
                    state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                }
                MInst::Neg { dst, src } => {
                    let s = state.ensure_in_reg8(*src, &Reg8::ALL, nu, &[])?;
                    if s != Reg8::A {
                        state.vacate8(Reg8::A)?;
                        state.ops.push(Sm83Op::LdR8R8(Reg8::A, s));
                    }
                    state.ops.push(Sm83Op::Cpl);
                    state.ops.push(Sm83Op::IncA);
                    let d = state.alloc8(*dst, &[Reg8::A, Reg8::B, Reg8::C], nu, &[])?;
                    if d != Reg8::A {
                        state.ops.push(Sm83Op::LdR8R8(d, Reg8::A));
                    }
                }
                MInst::Not { dst, src, bits } => {
                    if *bits <= 8 {
                        let s = state.ensure_in_reg8(*src, &Reg8::ALL, nu, &[])?;
                        if s != Reg8::A {
                            state.vacate8(Reg8::A)?;
                            state.ops.push(Sm83Op::LdR8R8(Reg8::A, s));
                        }
                        state.ops.push(Sm83Op::Cpl);
                        let d = state.alloc8(*dst, &[Reg8::A, Reg8::B, Reg8::C], nu, &[])?;
                        if d != Reg8::A {
                            state.ops.push(Sm83Op::LdR8R8(d, Reg8::A));
                        }
                    } else {
                        let s = state.ensure_in_reg16(*src, &Reg16::ALL, nu, &[])?;
                        let d = state.alloc16(*dst, &[Reg16::BC, Reg16::DE], nu, &[s])?;
                        state.vacate8(Reg8::A)?;
                        state.ops.push(Sm83Op::LdR8R8(Reg8::A, s.lo()));
                        state.ops.push(Sm83Op::Cpl);
                        state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                        state.ops.push(Sm83Op::LdR8R8(Reg8::A, s.hi()));
                        state.ops.push(Sm83Op::Cpl);
                        state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                    }
                }
                MInst::Add {
                    dst,
                    lhs,
                    rhs,
                    bits,
                }
                | MInst::Sub {
                    dst,
                    lhs,
                    rhs,
                    bits,
                }
                | MInst::And {
                    dst,
                    lhs,
                    rhs,
                    bits,
                }
                | MInst::Or {
                    dst,
                    lhs,
                    rhs,
                    bits,
                }
                | MInst::Xor {
                    dst,
                    lhs,
                    rhs,
                    bits,
                } => {
                    if *bits <= 8 {
                        let r = state.ensure_in_reg8(*rhs, &Reg8::GPRS, nu, &[Reg8::A])?;
                        let l = state.ensure_in_reg8(*lhs, &[Reg8::A], nu, &[r])?;
                        if l != Reg8::A {
                            state.vacate8(Reg8::A)?;
                            state.ops.push(Sm83Op::LdR8R8(Reg8::A, l));
                        }
                        match inst {
                            MInst::Add { .. } => state.ops.push(Sm83Op::AddAR8(r)),
                            MInst::Sub { .. } => state.ops.push(Sm83Op::SubR8(r)),
                            MInst::And { .. } => state.ops.push(Sm83Op::AndR8(r)),
                            MInst::Or { .. } => state.ops.push(Sm83Op::OrR8(r)),
                            MInst::Xor { .. } => state.ops.push(Sm83Op::XorR8(r)),
                            _ => unreachable!(),
                        }
                        // Free dead inputs before allocating dst so dst can reuse A!
                        if !nu.contains_key(lhs) {
                            state.clear_vreg(*lhs);
                        }
                        if !nu.contains_key(rhs) {
                            state.clear_vreg(*rhs);
                        }
                        let d = state.alloc8(*dst, &[Reg8::A, Reg8::B, Reg8::C], nu, &[])?;
                        if d != Reg8::A {
                            state.ops.push(Sm83Op::LdR8R8(d, Reg8::A));
                        }
                    } else {
                        let l = state.ensure_in_reg16(*lhs, &[Reg16::BC, Reg16::DE], nu, &[])?;
                        let r = state.ensure_in_reg16(*rhs, &[Reg16::DE, Reg16::BC], nu, &[l])?;
                        let d = state.alloc16(*dst, &[Reg16::BC, Reg16::DE], nu, &[l, r])?;
                        state.vacate8(Reg8::A)?;
                        match inst {
                            MInst::Add { .. } => {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.lo()));
                                state.ops.push(Sm83Op::AddAR8(r.lo()));
                                state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.hi()));
                                state.ops.push(Sm83Op::AdcAR8(r.hi()));
                                state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                            }
                            MInst::Sub { .. } => {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.lo()));
                                state.ops.push(Sm83Op::SubR8(r.lo()));
                                state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.hi()));
                                state.ops.push(Sm83Op::SbcAR8(r.hi()));
                                state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                            }
                            MInst::And { .. } => {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.lo()));
                                state.ops.push(Sm83Op::AndR8(r.lo()));
                                state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.hi()));
                                state.ops.push(Sm83Op::AndR8(r.hi()));
                                state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                            }
                            MInst::Or { .. } => {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.lo()));
                                state.ops.push(Sm83Op::OrR8(r.lo()));
                                state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.hi()));
                                state.ops.push(Sm83Op::OrR8(r.hi()));
                                state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                            }
                            MInst::Xor { .. } => {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.lo()));
                                state.ops.push(Sm83Op::XorR8(r.lo()));
                                state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::A));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, l.hi()));
                                state.ops.push(Sm83Op::XorR8(r.hi()));
                                state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::A));
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                MInst::Shl {
                    dst,
                    lhs,
                    rhs,
                    bits,
                } => {
                    let cnt = state.ensure_in_reg8(*rhs, &Reg8::GPRS, nu, &[Reg8::A])?;
                    if *bits <= 8 {
                        let l =
                            state.ensure_in_reg8(*lhs, &[Reg8::A, Reg8::B, Reg8::C], nu, &[cnt])?;
                        let d = state.alloc8(*dst, &[l, Reg8::A, Reg8::B], nu, &[cnt])?;
                        state.vacate8(Reg8::A)?;
                        state.ops.push(Sm83Op::Shift8 {
                            left: true,
                            signed: false,
                            dst: d,
                            lhs: l,
                            cnt,
                        });
                    } else {
                        let l = state.ensure_in_reg16(*lhs, &[Reg16::BC, Reg16::DE], nu, &[])?;
                        let d = state.alloc16(*dst, &[l, Reg16::BC, Reg16::DE], nu, &[])?;
                        state.vacate8(Reg8::A)?;
                        state.ops.push(Sm83Op::Shift16 {
                            left: true,
                            signed: false,
                            dst: d,
                            lhs: l,
                            cnt,
                        });
                    }
                }
                MInst::Shr {
                    dst,
                    lhs,
                    rhs,
                    signed,
                    bits,
                } => {
                    let cnt = state.ensure_in_reg8(*rhs, &Reg8::GPRS, nu, &[Reg8::A])?;
                    if *bits <= 8 {
                        let l =
                            state.ensure_in_reg8(*lhs, &[Reg8::A, Reg8::B, Reg8::C], nu, &[cnt])?;
                        let d = state.alloc8(*dst, &[l, Reg8::A, Reg8::B], nu, &[cnt])?;
                        state.vacate8(Reg8::A)?;
                        state.ops.push(Sm83Op::Shift8 {
                            left: false,
                            signed: *signed,
                            dst: d,
                            lhs: l,
                            cnt,
                        });
                    } else {
                        let l = state.ensure_in_reg16(*lhs, &[Reg16::BC, Reg16::DE], nu, &[])?;
                        let d = state.alloc16(*dst, &[l, Reg16::BC, Reg16::DE], nu, &[])?;
                        state.vacate8(Reg8::A)?;
                        state.ops.push(Sm83Op::Shift16 {
                            left: false,
                            signed: *signed,
                            dst: d,
                            lhs: l,
                            cnt,
                        });
                    }
                }
                MInst::Cmp {
                    dst,
                    cond,
                    signed,
                    lhs,
                    rhs,
                    bits,
                } => {
                    if *bits <= 8 {
                        let l = state.ensure_in_reg8(*lhs, &Reg8::GPRS, nu, &[Reg8::A])?;
                        let r = state.ensure_in_reg8(*rhs, &Reg8::GPRS, nu, &[Reg8::A, l])?;
                        state.vacate8(Reg8::A)?;
                        let d = state.alloc8(*dst, &Reg8::GPRS, nu, &[Reg8::A, l, r])?;
                        state.ops.push(Sm83Op::CmpBool {
                            cond: *cond,
                            signed: *signed,
                            lhs: l,
                            rhs: r,
                            dst: d,
                        });
                    } else {
                        let l = state.ensure_in_reg16(*lhs, &Reg16::ALL, nu, &[])?;
                        let r = state.ensure_in_reg16(*rhs, &Reg16::ALL, nu, &[l])?;
                        state.vacate8(Reg8::A)?;
                        let d = state.alloc8(
                            *dst,
                            &Reg8::GPRS,
                            nu,
                            &[Reg8::A, l.hi(), l.lo(), r.hi(), r.lo()],
                        )?;
                        state.ops.push(Sm83Op::Cmp16Bool {
                            cond: *cond,
                            lhs: l,
                            rhs: r,
                            dst: d,
                        });
                    }
                }
                MInst::Load {
                    dst,
                    addr,
                    offset,
                    bits,
                } => {
                    let mutate_hl = *offset != 0 || *bits > 8;
                    let a = if mutate_hl {
                        state.ensure_in_reg16(*addr, &[Reg16::BC, Reg16::DE], nu, &[Reg16::HL])?
                    } else {
                        state.ensure_in_reg16(*addr, &[Reg16::HL], nu, &[])?
                    };
                    if *bits <= 8 {
                        let d = state.alloc8(
                            *dst,
                            &[Reg8::A, Reg8::B, Reg8::C],
                            nu,
                            &[Reg8::H, Reg8::L, a.lo(), a.hi()],
                        )?;
                        if *offset != 0 && d != Reg8::A {
                            state.vacate8(Reg8::A)?;
                        }
                        if a != Reg16::HL {
                            state.vacate16(Reg16::HL)?;
                            state.ops.push(Sm83Op::LdR8R8(Reg8::L, a.lo()));
                            state.ops.push(Sm83Op::LdR8R8(Reg8::H, a.hi()));
                        }
                        emit_add_hl_offset(&mut state, *offset);
                        if !nu.contains_key(addr) {
                            state.clear_vreg(*addr);
                        }
                        state.ops.push(Sm83Op::LdR8FromHl(d));
                    } else {
                        let d = state.alloc16(
                            *dst,
                            &[Reg16::BC, Reg16::DE],
                            nu,
                            &[Reg16::HL, a],
                        )?;
                        if *offset != 0 {
                            state.vacate8(Reg8::A)?;
                        }
                        if a != Reg16::HL {
                            state.vacate16(Reg16::HL)?;
                            state.ops.push(Sm83Op::LdR8R8(Reg8::L, a.lo()));
                            state.ops.push(Sm83Op::LdR8R8(Reg8::H, a.hi()));
                        }
                        emit_add_hl_offset(&mut state, *offset);
                        if !nu.contains_key(addr) {
                            state.clear_vreg(*addr);
                        }
                        state.ops.push(Sm83Op::LdR8FromHl(d.lo()));
                        state.ops.push(Sm83Op::IncHl);
                        state.ops.push(Sm83Op::LdR8FromHl(d.hi()));
                    }
                }
                MInst::Store {
                    addr,
                    offset,
                    val,
                    bits,
                } => {
                    if *bits <= 8 {
                        let v = if *offset != 0 {
                            state.ensure_in_reg8(
                                *val,
                                &[Reg8::B, Reg8::C, Reg8::D, Reg8::E],
                                nu,
                                &[Reg8::A, Reg8::H, Reg8::L],
                            )?
                        } else {
                            state.ensure_in_reg8(*val, &Reg8::GPRS, nu, &[Reg8::H, Reg8::L])?
                        };
                        let a = if *offset != 0 {
                            let forbid: &[Reg16] = match v {
                                Reg8::B | Reg8::C => &[Reg16::HL, Reg16::BC],
                                Reg8::D | Reg8::E => &[Reg16::HL, Reg16::DE],
                                _ => &[Reg16::HL],
                            };
                            state.ensure_in_reg16(*addr, &[Reg16::BC, Reg16::DE], nu, forbid)?
                        } else {
                            let forbid: &[Reg16] = match v {
                                Reg8::B | Reg8::C => &[Reg16::BC],
                                Reg8::D | Reg8::E => &[Reg16::DE],
                                _ => &[],
                            };
                            state.ensure_in_reg16(*addr, &[Reg16::HL], nu, forbid)?
                        };
                        if *offset != 0 {
                            state.vacate8(Reg8::A)?;
                        }
                        if a != Reg16::HL {
                            state.vacate16(Reg16::HL)?;
                            state.ops.push(Sm83Op::LdR8R8(Reg8::L, a.lo()));
                            state.ops.push(Sm83Op::LdR8R8(Reg8::H, a.hi()));
                        }
                        emit_add_hl_offset(&mut state, *offset);
                        state.ops.push(Sm83Op::LdHlFromR8(v));
                    } else {
                        let v = state.ensure_in_reg16(
                            *val,
                            &[Reg16::BC, Reg16::DE],
                            nu,
                            &[Reg16::HL],
                        )?;
                        let a = state.ensure_in_reg16(
                            *addr,
                            &[Reg16::BC, Reg16::DE],
                            nu,
                            &[Reg16::HL, v],
                        )?;
                        if *offset != 0 {
                            state.vacate8(Reg8::A)?;
                        }
                        state.vacate16(Reg16::HL)?;
                        state.ops.push(Sm83Op::LdR8R8(Reg8::L, a.lo()));
                        state.ops.push(Sm83Op::LdR8R8(Reg8::H, a.hi()));
                        emit_add_hl_offset(&mut state, *offset);
                        state.ops.push(Sm83Op::LdHlFromR8(v.lo()));
                        state.ops.push(Sm83Op::IncHl);
                        state.ops.push(Sm83Op::LdHlFromR8(v.hi()));
                    }
                }
                MInst::StackAddr { dst, offset } => {
                    let d = state.alloc16(*dst, &[Reg16::HL, Reg16::BC, Reg16::DE], nu, &[])?;
                    if d != Reg16::HL {
                        state.vacate16(Reg16::HL)?;
                    }
                    // Placeholder offset patched once total spill_bytes is known:
                    // we emit StackAddr with marker? Or store local_stack_bytes + offset?
                    // Note: spill slots are at sp + 0..next_spill, locals are at sp + next_spill..
                    // Since next_spill isn't finalized until all blocks finish, use a relative marker or pass?
                    // Even simpler: put locals at sp + 0..local_stack_bytes, and spill slots at sp + local_stack_bytes.. !
                    // THEN local stack offsets are CONSTANT (just *offset)!!
                    state.ops.push(Sm83Op::LdHlSp(*offset));
                    if d != Reg16::HL {
                        state.ops.push(Sm83Op::LdR8R8(d.lo(), Reg8::L));
                        state.ops.push(Sm83Op::LdR8R8(d.hi(), Reg8::H));
                    }
                }
                MInst::SymAddr { dst, sym } => {
                    let d = state.alloc16(*dst, &[Reg16::BC, Reg16::DE, Reg16::HL], nu, &[])?;
                    state.ops.push(Sm83Op::LdR16Sym(d, sym.clone()));
                }
                MInst::MemCopy { dst, src, size } => {
                    let d =
                        state.ensure_in_reg16(*dst, &[Reg16::BC, Reg16::DE], nu, &[Reg16::HL])?;
                    let s = state.ensure_in_reg16(
                        *src,
                        &[Reg16::DE, Reg16::BC],
                        nu,
                        &[Reg16::HL, d],
                    )?;
                    state.vacate16(Reg16::HL)?;
                    state.vacate8(Reg8::A)?;
                    state.ops.push(Sm83Op::MemCopyLoop {
                        dst: d,
                        src: s,
                        size: *size,
                    });
                }
                MInst::Call { sym, args, dst } => {
                    // Spill everything live across the call.
                    let mut live_across: Vec<VReg> = nu
                        .keys()
                        .copied()
                        .filter(|v| !args.iter().any(|(a, _)| a == v))
                        .collect();
                    live_across.sort_by_key(|v| v.0);
                    for v in live_across {
                        state.spill_reg_to_slot(v)?;
                    }
                    // Partition args into register args vs stack-pushed overflow args.
                    let mut cursor = 0usize;
                    let mut reg_args = Vec::new();
                    let mut stack_args = Vec::new();
                    for &(arg, bits) in args {
                        if bits <= 8 {
                            if cursor < 5 {
                                let target = match cursor {
                                    0 => Reg8::A,
                                    1 => Reg8::B,
                                    2 => Reg8::C,
                                    3 => Reg8::D,
                                    4 => Reg8::E,
                                    _ => unreachable!(),
                                };
                                cursor += 1;
                                reg_args.push((arg, bits, Some(target), None));
                            } else {
                                stack_args.push((arg, bits));
                            }
                        } else if cursor <= 2 {
                            let target = match cursor {
                                0 | 1 => {
                                    cursor = 2;
                                    Reg16::BC
                                }
                                2 => {
                                    cursor = 4;
                                    Reg16::DE
                                }
                                _ => unreachable!(),
                            };
                            reg_args.push((arg, bits, None, Some(target)));
                        } else {
                            stack_args.push((arg, bits));
                        }
                    }
                    let mut pushed_bytes = 0i16;
                    for &(arg, bits) in stack_args.iter().rev() {
                        if bits <= 8 {
                            let r = state.ensure_in_reg8(arg, &Reg8::GPRS, nu, &[])?;
                            let pair = match r {
                                Reg8::B | Reg8::C => Reg16::BC,
                                Reg8::D | Reg8::E => Reg16::DE,
                                Reg8::H | Reg8::L => Reg16::HL,
                                Reg8::A => {
                                    state.vacate8(Reg8::B)?;
                                    state.ops.push(Sm83Op::LdR8R8(Reg8::B, Reg8::A));
                                    Reg16::BC
                                }
                            };
                            state.ops.push(Sm83Op::Push(pair));
                        } else {
                            let p = state.ensure_in_reg16(
                                arg,
                                &[Reg16::HL, Reg16::BC, Reg16::DE],
                                nu,
                                &[],
                            )?;
                            state.ops.push(Sm83Op::Push(p));
                        }
                        pushed_bytes += 2;
                        state.sp_adjust += 2;
                    }
                    let mut placed8: Vec<Reg8> = Vec::new();
                    let mut placed16: Vec<Reg16> = Vec::new();
                    for &(arg, bits, r8, r16) in &reg_args {
                        if bits <= 8 {
                            let target = r8.unwrap();
                            let cur = match state.locs.get(&arg).copied() {
                                Some(Loc::R8(r)) if r == target => target,
                                Some(Loc::R8(old)) if placed8.contains(&old) => {
                                    state.vacate8(target)?;
                                    state.ops.push(Sm83Op::LdR8R8(target, old));
                                    state.occupant[target as usize] = Some(arg);
                                    target
                                }
                                _ => {
                                    let cur = state.ensure_in_reg8(arg, &[target], nu, &placed8)?;
                                    if cur != target {
                                        state.vacate8(target)?;
                                        state.ops.push(Sm83Op::LdR8R8(target, cur));
                                        state.set8(target, arg);
                                    }
                                    target
                                }
                            };
                            let _ = cur;
                            placed8.push(target);
                            if matches!(target, Reg8::B | Reg8::C) && !placed16.contains(&Reg16::BC)
                            {
                                placed16.push(Reg16::BC);
                            } else if matches!(target, Reg8::D | Reg8::E)
                                && !placed16.contains(&Reg16::DE)
                            {
                                placed16.push(Reg16::DE);
                            }
                        } else {
                            let target = r16.unwrap();
                            match state.locs.get(&arg).copied() {
                                Some(Loc::R16(p)) if p == target => {}
                                Some(Loc::R16(old)) if placed16.contains(&old) => {
                                    state.vacate16(target)?;
                                    state.ops.push(Sm83Op::LdR8R8(target.lo(), old.lo()));
                                    state.ops.push(Sm83Op::LdR8R8(target.hi(), old.hi()));
                                    state.occupant[target.lo() as usize] = Some(arg);
                                    state.occupant[target.hi() as usize] = Some(arg);
                                }
                                _ => {
                                    let cur =
                                        state.ensure_in_reg16(arg, &[target], nu, &placed16)?;
                                    if cur != target {
                                        state.vacate16(target)?;
                                        state.ops.push(Sm83Op::LdR8R8(target.lo(), cur.lo()));
                                        state.ops.push(Sm83Op::LdR8R8(target.hi(), cur.hi()));
                                        state.set16(target, arg);
                                    }
                                }
                            }
                            placed16.push(target);
                            placed8.push(target.lo());
                            placed8.push(target.hi());
                        }
                    }
                    state.occupant = [None; 7];
                    state.ops.push(Sm83Op::Call(sym.clone()));
                    if pushed_bytes > 0 {
                        state.ops.push(Sm83Op::AddSp(pushed_bytes));
                        state.sp_adjust = 0;
                    }
                    match dst {
                        Some((d, bits)) if *bits <= 8 => {
                            state.set8(Reg8::A, *d);
                        }
                        Some((d, _)) => {
                            state.set16(Reg16::BC, *d);
                        }
                        None => {}
                    }
                }
                MInst::CallIndirect { fn_ptr, args, dst } => {
                    let mut live_across: Vec<VReg> = nu
                        .keys()
                        .copied()
                        .filter(|v| v != fn_ptr && !args.iter().any(|(a, _)| a == v))
                        .collect();
                    live_across.sort_by_key(|v| v.0);
                    for v in live_across {
                        state.spill_reg_to_slot(v)?;
                    }
                    let fp = state.ensure_in_reg16(*fn_ptr, &[Reg16::HL], nu, &[])?;
                    if fp != Reg16::HL {
                        state.vacate16(Reg16::HL)?;
                        state.ops.push(Sm83Op::LdR8R8(Reg8::L, fp.lo()));
                        state.ops.push(Sm83Op::LdR8R8(Reg8::H, fp.hi()));
                    }
                    for &(arg, bits) in args.iter().take(1) {
                        if bits <= 8 {
                            let r =
                                state.ensure_in_reg8(arg, &[Reg8::A], nu, &[Reg8::H, Reg8::L])?;
                            if r != Reg8::A {
                                state.vacate8(Reg8::A)?;
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, r));
                            }
                        } else {
                            let p = state.ensure_in_reg16(arg, &[Reg16::BC], nu, &[Reg16::HL])?;
                            if p != Reg16::BC {
                                state.vacate16(Reg16::BC)?;
                                state.ops.push(Sm83Op::LdR8R8(Reg8::C, p.lo()));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::B, p.hi()));
                            }
                        }
                    }
                    state.occupant = [None; 7];
                    state.ops.push(Sm83Op::CallHl);
                    match dst {
                        Some((d, bits)) if *bits <= 8 => {
                            state.set8(Reg8::A, *d);
                        }
                        Some((d, _)) => {
                            state.set16(Reg16::BC, *d);
                        }
                        None => {}
                    }
                }
                MInst::Jump { target } => {
                    state.flush_all_live(&live_out[b_idx])?;
                    if *target != b_idx + 1 {
                        state.ops.push(Sm83Op::Jp(label(*target)));
                    }
                }
                MInst::Branch {
                    cond,
                    then_bb,
                    else_bb,
                } => {
                    state.flush_all_live(&live_out[b_idx])?;
                    if state.bits(*cond) <= 8 {
                        let c = state.ensure_in_reg8(*cond, &[Reg8::A], nu, &[])?;
                        if c != Reg8::A {
                            state.vacate8(Reg8::A)?;
                            state.ops.push(Sm83Op::LdR8R8(Reg8::A, c));
                        }
                        state.ops.push(Sm83Op::OrR8(Reg8::A));
                    } else {
                        let p = state.ensure_in_reg16(*cond, &[Reg16::BC, Reg16::DE], nu, &[])?;
                        state.ops.push(Sm83Op::LdR8R8(Reg8::A, p.lo()));
                        state.ops.push(Sm83Op::OrR8(p.hi()));
                    }
                    state.ops.push(Sm83Op::JpNz(label(*then_bb)));
                    if *else_bb != b_idx + 1 {
                        state.ops.push(Sm83Op::Jp(label(*else_bb)));
                    }
                }
                MInst::Ret { val } => {
                    match val {
                        Some((v, bits)) if *bits <= 8 => {
                            let r = state.ensure_in_reg8(*v, &[Reg8::A], nu, &[])?;
                            if r != Reg8::A {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::A, r));
                            }
                        }
                        Some((v, _)) => {
                            let p = state.ensure_in_reg16(*v, &[Reg16::BC], nu, &[])?;
                            if p != Reg16::BC {
                                state.ops.push(Sm83Op::LdR8R8(Reg8::C, p.lo()));
                                state.ops.push(Sm83Op::LdR8R8(Reg8::B, p.hi()));
                            }
                        }
                        None => {
                            state.ops.push(Sm83Op::Comment("void return".to_string()));
                        }
                    }
                    state.ops.push(Sm83Op::Ret);
                }
            }

            // Free any dead registers after this instruction.
            let dead: Vec<VReg> = state
                .occupant
                .iter()
                .flatten()
                .copied()
                .filter(|v| !nu.contains_key(v))
                .collect();
            for v in dead {
                state.clear_vreg(v);
            }
        }

        body_ops.extend(state.ops.drain(..));
    }

    let frame_bytes = state.next_spill as i16;

    let mut ops = Vec::with_capacity(body_ops.len() + 4);
    if frame_bytes > 0 {
        ops.push(Sm83Op::AddSp(-frame_bytes));
    }
    for op in body_ops {
        match op {
            Sm83Op::LdHlFrameArg(off) => {
                ops.push(Sm83Op::LdHlSp(state.next_spill + 2 + off));
            }
            Sm83Op::Ret => {
                if frame_bytes > 0 {
                    ops.push(Sm83Op::AddSp(frame_bytes));
                }
                ops.push(Sm83Op::Ret);
            }
            other => ops.push(other),
        }
    }

    Ok(AllocatedFn {
        symbol: lowered.symbol,
        ops,
    })
}
