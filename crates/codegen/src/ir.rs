use std::collections::{BTreeMap, HashMap};

use rustc_middle::mir::interpret::{AllocId, Allocation, GlobalAlloc, Scalar};
use rustc_middle::mir::{
    AggregateKind, BasicBlock, BinOp, Body, Const, ConstValue, Local, NonDivergingIntrinsic,
    Operand, Place, ProjectionElem, Rvalue, StatementKind, TerminatorKind, UnOp,
};
use rustc_middle::ty::layout::LayoutCx;
use rustc_middle::ty::{
    EarlyBinder, FloatTy, Instance, IntTy, PolyExistentialTraitRef, Ty, TyCtxt, TyKind,
    TypeFoldable, TypingEnv, UintTy,
};
use rustc_span::Span;

use crate::emit::StaticItem;
use crate::error::{CodegenError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VReg(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntKind {
    pub bits: u8,
    pub signed: bool,
    pub is_bool: bool,
}

impl IntKind {
    pub const BOOL: Self = Self {
        bits: 8,
        signed: false,
        is_bool: true,
    };
    pub const U8: Self = Self {
        bits: 8,
        signed: false,
        is_bool: false,
    };
    pub const I8: Self = Self {
        bits: 8,
        signed: true,
        is_bool: false,
    };
    pub const U16: Self = Self {
        bits: 16,
        signed: false,
        is_bool: false,
    };
    pub const I16: Self = Self {
        bits: 16,
        signed: true,
        is_bool: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmpCond {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug)]
pub enum Op {
    Arg {
        index: usize,
    },
    Const(u16),
    Copy(VReg),
    Neg(VReg),
    Not(VReg),
    ZExt(VReg),
    SExt(VReg),
    Add(VReg, VReg),
    Sub(VReg, VReg),
    And(VReg, VReg),
    Or(VReg, VReg),
    Xor(VReg, VReg),
    Shl {
        lhs: VReg,
        rhs: VReg,
    },
    Shr {
        lhs: VReg,
        rhs: VReg,
        signed: bool,
    },
    Cmp {
        cond: CmpCond,
        signed: bool,
        lhs: VReg,
        rhs: VReg,
    },
    Load {
        addr: VReg,
        offset: i16,
    },
    Store {
        addr: VReg,
        offset: i16,
        val: VReg,
        bits: u8,
    },
    StackAddr {
        offset: u16,
    },
    SymAddr {
        sym_idx: usize,
    },
    MemCopy {
        dst: VReg,
        src: VReg,
        size: u16,
    },
    Call {
        sym_idx: usize,
        args: Vec<(VReg, IntKind)>,
        has_ret: bool,
    },
    CallIndirect {
        fn_ptr: VReg,
        args: Vec<(VReg, IntKind)>,
        has_ret: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Inst {
    pub dst: Option<VReg>,
    pub kind: IntKind,
    pub op: Op,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct BlockId(pub u32);

#[derive(Clone, Debug)]
pub enum Terminator {
    Goto {
        target: BlockId,
        args: Vec<VReg>,
    },
    Branch {
        cond: VReg,
        then_bb: BlockId,
        then_args: Vec<VReg>,
        else_bb: BlockId,
        else_args: Vec<VReg>,
    },
    Return {
        ret: Option<VReg>,
    },
}

#[derive(Clone, Debug)]
pub struct Block {
    pub id: BlockId,
    pub params: Vec<(VReg, IntKind)>,
    pub insts: Vec<Inst>,
    pub term: Terminator,
}

#[derive(Clone, Debug)]
pub struct FuncIr {
    pub symbol: String,
    pub mir_text: String,
    pub blocks: Vec<Block>,
    pub next_vreg: u32,
    pub call_syms: Vec<String>,
    pub ret_kind: Option<IntKind>,
    pub local_stack_bytes: u16,
}

impl FuncIr {
    pub fn is_single_block(&self) -> bool {
        self.blocks.len() == 1
    }
}

#[derive(Clone, Copy, Debug)]
enum LocalKind {
    Zst,
    Scalar(IntKind),
    Stack(u16),
}

fn wide_type_tag(ty: Ty<'_>) -> Option<(&'static str, u16)> {
    match ty.kind() {
        TyKind::Int(IntTy::I32) => Some(("i32", 4)),
        TyKind::Uint(UintTy::U32) | TyKind::Char => Some(("u32", 4)),
        TyKind::Int(IntTy::I64) => Some(("i64", 8)),
        TyKind::Uint(UintTy::U64) => Some(("u64", 8)),
        TyKind::Int(IntTy::I128) => Some(("i128", 16)),
        TyKind::Uint(UintTy::U128) => Some(("u128", 16)),
        TyKind::Float(FloatTy::F16) => Some(("f16", 2)),
        TyKind::Float(FloatTy::F32) => Some(("f32", 4)),
        TyKind::Float(FloatTy::F64) => Some(("f64", 8)),
        TyKind::Float(FloatTy::F128) => Some(("f128", 16)),
        _ => None,
    }
}

fn try_int_kind_of<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>) -> Option<IntKind> {
    match ty.kind() {
        TyKind::Bool => Some(IntKind::BOOL),
        TyKind::Int(IntTy::I8) => Some(IntKind::I8),
        TyKind::Int(IntTy::I16) | TyKind::Int(IntTy::Isize) => Some(IntKind::I16),
        TyKind::Uint(UintTy::U8) => Some(IntKind::U8),
        TyKind::Uint(UintTy::U16) | TyKind::Uint(UintTy::Usize) | TyKind::FnPtr(..) => {
            Some(IntKind::U16)
        }
        TyKind::RawPtr(pointee, _) | TyKind::Ref(_, pointee, _) => {
            let layout = tcx
                .layout_of(
                    rustc_middle::ty::TypingEnv::fully_monomorphized().as_query_input(*pointee),
                )
                .ok()?;
            layout.is_sized().then_some(IntKind::U16)
        }
        _ => None,
    }
}

fn classify_type<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, span: Span) -> Result<LocalKind> {
    if let Some(kind) = try_int_kind_of(tcx, ty) {
        return Ok(LocalKind::Scalar(kind));
    }
    let layout = tcx
        .layout_of(rustc_middle::ty::TypingEnv::fully_monomorphized().as_query_input(ty))
        .map_err(|_| CodegenError::UnsupportedType {
            span,
            ty: rustc_middle::ty::print::with_no_trimmed_paths!(ty.to_string()),
        })?;
    if layout.is_zst() {
        Ok(LocalKind::Zst)
    } else {
        Ok(LocalKind::Stack(layout.size.bytes() as u16))
    }
}

fn int_kind_of<'tcx>(tcx: TyCtxt<'tcx>, ty: Ty<'tcx>, span: Span) -> Result<Option<IntKind>> {
    match classify_type(tcx, ty, span)? {
        LocalKind::Zst => Ok(None),
        LocalKind::Scalar(k) => Ok(Some(k)),
        LocalKind::Stack(_) => Err(CodegenError::UnsupportedType {
            span,
            ty: rustc_middle::ty::print::with_no_trimmed_paths!(ty.to_string()),
        }),
    }
}

fn alloc_sym<'tcx>(
    tcx: TyCtxt<'tcx>,
    cgu_prefix: &str,
    const_allocs: &mut BTreeMap<AllocId, StaticItem>,
    alloc_id: AllocId,
) -> Result<String> {
    match tcx.global_alloc(alloc_id) {
        GlobalAlloc::Function { instance } => {
            Ok(format!("__rust_{}", tcx.symbol_name(instance).name))
        }
        GlobalAlloc::Static(def_id) => {
            let instance = Instance::mono(tcx, def_id);
            Ok(format!("__rust_{}", tcx.symbol_name(instance).name))
        }
        GlobalAlloc::Memory(alloc) => {
            if let Some(item) = const_allocs.get(&alloc_id) {
                return Ok(item.sym.clone());
            }
            let sym = format!("__rust_const_{}_{}", cgu_prefix, const_allocs.len());
            // Insert placeholder first so cyclic allocations don't recurse infinitely.
            const_allocs.insert(
                alloc_id,
                StaticItem {
                    sym: sym.clone(),
                    bytes: Vec::new(),
                    relocs: Vec::new(),
                },
            );
            let item = static_item(tcx, cgu_prefix, const_allocs, sym.clone(), alloc.inner())?;
            const_allocs.insert(alloc_id, item);
            Ok(sym)
        }
        GlobalAlloc::VTable(ty, dyn_ty) => {
            let principal = dyn_ty.principal().map(|p| {
                tcx.normalize_erasing_late_bound_regions(TypingEnv::fully_monomorphized(), p)
            });
            let vtable_id = tcx.vtable_allocation((ty, principal));
            alloc_sym(tcx, cgu_prefix, const_allocs, vtable_id)
        }
        GlobalAlloc::TypeId { .. } => Ok("__sm83_typeid_stub".to_string()),
    }
}

pub fn static_item<'tcx>(
    tcx: TyCtxt<'tcx>,
    cgu_prefix: &str,
    const_allocs: &mut BTreeMap<AllocId, StaticItem>,
    sym: String,
    alloc: &Allocation,
) -> Result<StaticItem> {
    let len = alloc.len();
    let bytes = alloc
        .inspect_with_uninit_and_ptr_outside_interpreter(0..len)
        .to_vec();
    let mut relocs = Vec::new();
    for &(off, prov) in alloc.provenance().ptrs().iter() {
        let byte_off = off.bytes() as usize;
        if byte_off + 2 <= len {
            let addend = u16::from_le_bytes([bytes[byte_off], bytes[byte_off + 1]]);
            let target = alloc_sym(tcx, cgu_prefix, const_allocs, prov.alloc_id())?;
            relocs.push((byte_off, target, addend));
        }
    }
    Ok(StaticItem { sym, bytes, relocs })
}

struct MirLowerer<'a, 'tcx> {
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    body: &'a Body<'tcx>,
    cgu_prefix: &'a str,
    const_allocs: &'a mut BTreeMap<AllocId, StaticItem>,
    collected_fns: &'a std::collections::HashSet<String>,
    sret: Option<(VReg, u16)>,
    next_vreg: u32,
    locals: HashMap<Local, (Option<VReg>, Option<IntKind>)>,
    local_stack_slots: HashMap<Local, u16>,
    local_stack_bytes: u16,
    call_syms: Vec<String>,
    blocks: Vec<Block>,
    bb_map: HashMap<BasicBlock, BlockId>,
}

impl<'a, 'tcx> MirLowerer<'a, 'tcx> {
    fn new(
        tcx: TyCtxt<'tcx>,
        instance: Instance<'tcx>,
        body: &'a Body<'tcx>,
        cgu_prefix: &'a str,
        const_allocs: &'a mut BTreeMap<AllocId, StaticItem>,
        collected_fns: &'a std::collections::HashSet<String>,
    ) -> Self {
        Self {
            tcx,
            instance,
            body,
            cgu_prefix,
            const_allocs,
            collected_fns,
            sret: None,
            next_vreg: 0,
            locals: HashMap::new(),
            local_stack_slots: HashMap::new(),
            local_stack_bytes: 0,
            call_syms: Vec::new(),
            blocks: Vec::new(),
            bb_map: HashMap::new(),
        }
    }

    fn mono<T: TypeFoldable<TyCtxt<'tcx>>>(&self, val: T) -> T {
        self.tcx.instantiate_and_normalize_erasing_regions(
            self.instance.args,
            TypingEnv::fully_monomorphized(),
            EarlyBinder::bind(self.tcx, val),
        )
    }

    fn fresh_vreg(&mut self) -> VReg {
        let v = VReg(self.next_vreg);
        self.next_vreg += 1;
        v
    }

    fn alloc_sym(&mut self, alloc_id: AllocId) -> Result<String> {
        alloc_sym(self.tcx, self.cgu_prefix, self.const_allocs, alloc_id)
    }

    fn lower_ptr_to_vreg(
        &mut self,
        alloc_id: AllocId,
        offset: u16,
        insts: &mut Vec<Inst>,
    ) -> Result<VReg> {
        let sym = self.alloc_sym(alloc_id)?;
        let sym_idx = self.intern_sym(sym);
        let base = self.fresh_vreg();
        insts.push(Inst {
            dst: Some(base),
            kind: IntKind::U16,
            op: Op::SymAddr { sym_idx },
        });
        if offset == 0 {
            return Ok(base);
        }
        let off_v = self.fresh_vreg();
        insts.push(Inst {
            dst: Some(off_v),
            kind: IntKind::U16,
            op: Op::Const(offset),
        });
        let dst = self.fresh_vreg();
        insts.push(Inst {
            dst: Some(dst),
            kind: IntKind::U16,
            op: Op::Add(base, off_v),
        });
        Ok(dst)
    }

    fn lower_const_scalar(
        &mut self,
        c: &Const<'tcx>,
        kind: IntKind,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<VReg> {
        let cv = c
            .eval(self.tcx, TypingEnv::fully_monomorphized(), span)
            .map_err(|_| CodegenError::ConstEval { span })?;
        match cv {
            ConstValue::Scalar(Scalar::Ptr(ptr, _)) => {
                let (prov, off) = ptr.into_raw_parts();
                self.lower_ptr_to_vreg(prov.alloc_id(), off.bytes() as u16, insts)
            }
            _ => {
                let val = eval_const(c, self.tcx, span)?;
                let dst = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(dst),
                    kind,
                    op: Op::Const(val),
                });
                Ok(dst)
            }
        }
    }

    fn lower_const_bytes(
        &mut self,
        c: &Const<'tcx>,
        dst_addr: VReg,
        dst_off: i16,
        size: u16,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<()> {
        let mc = self.mono(*c);
        let cv = mc
            .eval(self.tcx, TypingEnv::fully_monomorphized(), span)
            .map_err(|_| CodegenError::ConstEval { span })?;
        match cv {
            ConstValue::ZeroSized => Ok(()),
            ConstValue::Scalar(scalar) => match scalar {
                Scalar::Int(int) => {
                    let bytes = int.to_bits(int.size()).to_le_bytes();
                    for i in 0..usize::from(size).min(bytes.len()) {
                        let v = self.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(v),
                            kind: IntKind::U8,
                            op: Op::Const(u16::from(bytes[i])),
                        });
                        insts.push(Inst {
                            dst: None,
                            kind: IntKind::U8,
                            op: Op::Store {
                                addr: dst_addr,
                                offset: dst_off + i as i16,
                                val: v,
                                bits: 8,
                            },
                        });
                    }
                    Ok(())
                }
                Scalar::Ptr(ptr, _) => {
                    let (prov, off) = ptr.into_raw_parts();
                    let ptr_v =
                        self.lower_ptr_to_vreg(prov.alloc_id(), off.bytes() as u16, insts)?;
                    insts.push(Inst {
                        dst: None,
                        kind: IntKind::U16,
                        op: Op::Store {
                            addr: dst_addr,
                            offset: dst_off,
                            val: ptr_v,
                            bits: 16,
                        },
                    });
                    Ok(())
                }
            },
            ConstValue::Indirect { alloc_id, offset } => {
                let alloc = self.tcx.global_alloc(alloc_id).unwrap_memory();
                let start = offset.bytes() as usize;
                let end = start + usize::from(size);
                let bytes = alloc
                    .inner()
                    .inspect_with_uninit_and_ptr_outside_interpreter(start..end)
                    .to_vec();
                for (i, &b) in bytes.iter().enumerate() {
                    let v = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(v),
                        kind: IntKind::U8,
                        op: Op::Const(u16::from(b)),
                    });
                    insts.push(Inst {
                        dst: None,
                        kind: IntKind::U8,
                        op: Op::Store {
                            addr: dst_addr,
                            offset: dst_off + i as i16,
                            val: v,
                            bits: 8,
                        },
                    });
                }
                let ptrs: Vec<_> = alloc
                    .inner()
                    .provenance()
                    .ptrs()
                    .iter()
                    .map(|&(off, prov)| (off.bytes() as usize, prov.alloc_id()))
                    .collect();
                for (ptr_off, target_alloc) in ptrs {
                    if ptr_off >= start && ptr_off + 2 <= end {
                        let rel = ptr_off - start;
                        let addend = u16::from_le_bytes([bytes[rel], bytes[rel + 1]]);
                        let ptr_v = self.lower_ptr_to_vreg(target_alloc, addend, insts)?;
                        insts.push(Inst {
                            dst: None,
                            kind: IntKind::U16,
                            op: Op::Store {
                                addr: dst_addr,
                                offset: dst_off + rel as i16,
                                val: ptr_v,
                                bits: 16,
                            },
                        });
                    }
                }
                Ok(())
            }
            ConstValue::Slice { alloc_id, meta } => {
                let ptr_v = self.lower_ptr_to_vreg(alloc_id, 0, insts)?;
                insts.push(Inst {
                    dst: None,
                    kind: IntKind::U16,
                    op: Op::Store {
                        addr: dst_addr,
                        offset: dst_off,
                        val: ptr_v,
                        bits: 16,
                    },
                });
                let meta_v = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(meta_v),
                    kind: IntKind::U16,
                    op: Op::Const(meta as u16),
                });
                if size >= 4 {
                    insts.push(Inst {
                        dst: None,
                        kind: IntKind::U16,
                        op: Op::Store {
                            addr: dst_addr,
                            offset: dst_off + 2,
                            val: meta_v,
                            bits: 16,
                        },
                    });
                }
                Ok(())
            }
        }
    }

    fn block_id(&mut self, bb: BasicBlock) -> BlockId {
        if let Some(&id) = self.bb_map.get(&bb) {
            return id;
        }
        let id = BlockId(self.bb_map.len() as u32);
        self.bb_map.insert(bb, id);
        id
    }

    fn intern_sym(&mut self, sym: String) -> usize {
        if let Some(idx) = self.call_syms.iter().position(|s| s == &sym) {
            return idx;
        }
        self.call_syms.push(sym);
        self.call_syms.len() - 1
    }

    fn alloc_temp_stack(&mut self, size: u16, span: Span) -> Result<u16> {
        let align = if size >= 2 { 2 } else { 1 };
        let off = (self.local_stack_bytes + align - 1) & !(align - 1);
        self.local_stack_bytes = off
            .checked_add(size.max(1))
            .ok_or(CodegenError::UnsupportedStatement { span })?;
        Ok(off)
    }

    fn lower_stack_operand_ptr(
        &mut self,
        op: &Operand<'tcx>,
        size: u16,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<VReg> {
        match op {
            Operand::Copy(place) | Operand::Move(place) => {
                let (addr, off) = self.lower_place_addr(place, insts, span)?;
                if off == 0 {
                    Ok(addr)
                } else {
                    let o = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(o),
                        kind: IntKind::U16,
                        op: Op::Const(off as u16),
                    });
                    let p = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(p),
                        kind: IntKind::U16,
                        op: Op::Add(addr, o),
                    });
                    Ok(p)
                }
            }
            Operand::Constant(c) => {
                let slot = self.alloc_temp_stack(size, span)?;
                let addr = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(addr),
                    kind: IntKind::U16,
                    op: Op::StackAddr { offset: slot },
                });
                self.lower_const_bytes(&c.const_, addr, 0, size, insts, span)?;
                Ok(addr)
            }
            Operand::RuntimeChecks(_) => {
                let slot = self.alloc_temp_stack(size, span)?;
                let addr = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(addr),
                    kind: IntKind::U16,
                    op: Op::StackAddr { offset: slot },
                });
                Ok(addr)
            }
        }
    }

    fn target_vreg_for_local(&mut self, local: Local, kind: IntKind) -> VReg {
        if self.local_stack_slots.contains_key(&local) {
            return self.fresh_vreg();
        }
        if let Some(&(Some(canon), _)) = self.locals.get(&local) {
            canon
        } else {
            let d = self.fresh_vreg();
            self.locals.insert(local, (Some(d), Some(kind)));
            d
        }
    }

    fn finish_store_local(
        &mut self,
        local: Local,
        val: VReg,
        kind: IntKind,
        insts: &mut Vec<Inst>,
    ) {
        if let Some(&slot_off) = self.local_stack_slots.get(&local) {
            let addr = self.fresh_vreg();
            insts.push(Inst {
                dst: Some(addr),
                kind: IntKind::U16,
                op: Op::StackAddr { offset: slot_off },
            });
            insts.push(Inst {
                dst: None,
                kind,
                op: Op::Store {
                    addr,
                    offset: 0,
                    val,
                    bits: kind.bits,
                },
            });
        }
    }

    fn store_count_u32(
        &mut self,
        place: &Place<'tcx>,
        count: VReg,
        kind: IntKind,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<()> {
        let (addr, offset) = self.lower_place_addr(place, insts, span)?;
        let low = if kind.bits <= 8 {
            let wide = self.fresh_vreg();
            insts.push(Inst {
                dst: Some(wide),
                kind: IntKind::U16,
                op: Op::ZExt(count),
            });
            wide
        } else {
            count
        };
        let zero = self.fresh_vreg();
        insts.push(Inst {
            dst: Some(zero),
            kind: IntKind::U16,
            op: Op::Const(0),
        });
        for (offset, val) in [(offset, low), (offset + 2, zero)] {
            insts.push(Inst {
                dst: None,
                kind: IntKind::U16,
                op: Op::Store {
                    addr,
                    offset,
                    val,
                    bits: 16,
                },
            });
        }
        Ok(())
    }

    fn alloc_local_stack(&mut self, local: Local, span: Span) -> Result<u16> {
        if let Some(&off) = self.local_stack_slots.get(&local) {
            return Ok(off);
        }
        let ty = self.mono(self.body.local_decls[local].ty);
        let layout = self
            .tcx
            .layout_of(rustc_middle::ty::TypingEnv::fully_monomorphized().as_query_input(ty))
            .map_err(|_| CodegenError::UnsupportedType {
                span,
                ty: rustc_middle::ty::print::with_no_trimmed_paths!(ty.to_string()),
            })?;
        let size = layout.size.bytes().max(1) as u16;
        let align = (layout.align.bytes() as u16).max(1);
        let off = (self.local_stack_bytes + align - 1) & !(align - 1);
        self.local_stack_bytes = off
            .checked_add(size)
            .ok_or(CodegenError::UnsupportedStatement { span })?;
        self.local_stack_slots.insert(local, off);
        Ok(off)
    }

    fn lower_place_addr(
        &mut self,
        place: &Place<'tcx>,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<(VReg, i16)> {
        let mut proj_iter = place.projection.iter().peekable();
        let (mut base, mut offset, mut cur_ty) = match proj_iter.peek() {
            Some(ProjectionElem::Deref) => {
                proj_iter.next();
                let ptr = if let Some(&(Some(vreg), _)) = self.locals.get(&place.local) {
                    vreg
                } else {
                    let slot_off = self.alloc_local_stack(place.local, span)?;
                    let slot_addr = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(slot_addr),
                        kind: IntKind::U16,
                        op: Op::StackAddr { offset: slot_off },
                    });
                    let loaded_ptr = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(loaded_ptr),
                        kind: IntKind::U16,
                        op: Op::Load {
                            addr: slot_addr,
                            offset: 0,
                        },
                    });
                    loaded_ptr
                };
                let deref_ty = self
                    .mono(self.body.local_decls[place.local].ty)
                    .builtin_deref(true)
                    .ok_or_else(|| CodegenError::UnsupportedPlaceProjection {
                        span,
                        detail: "Deref0".to_string(),
                    })?;
                (ptr, 0i16, deref_ty)
            }
            _ => {
                let slot_off = self.alloc_local_stack(place.local, span)?;
                let addr = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(addr),
                    kind: IntKind::U16,
                    op: Op::StackAddr { offset: slot_off },
                });
                let base_ty = self.mono(self.body.local_decls[place.local].ty);
                (addr, 0i16, base_ty)
            }
        };

        let mut cur_variant = None;
        for elem in proj_iter {
            match elem {
                ProjectionElem::Field(field, field_ty) => {
                    let layout = self
                        .tcx
                        .layout_of(TypingEnv::fully_monomorphized().as_query_input(cur_ty))
                        .map_err(|_| CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("Field layout {cur_ty}"),
                        })?;
                    let active = if let Some(v) = cur_variant.take() {
                        let cx = LayoutCx::new(self.tcx, TypingEnv::fully_monomorphized());
                        layout.for_variant(&cx, v)
                    } else {
                        layout
                    };
                    offset += active.fields.offset(field.as_usize()).bytes() as i16;
                    cur_ty = self.mono(field_ty);
                }
                ProjectionElem::Downcast(_, variant_idx) => {
                    cur_variant = Some(variant_idx);
                }
                ProjectionElem::OpaqueCast(cast_ty) => {
                    cur_ty = self.mono(cast_ty);
                }
                ProjectionElem::ConstantIndex {
                    offset: idx,
                    min_length,
                    from_end,
                } => {
                    let elem_ty = cur_ty.builtin_index().ok_or_else(|| {
                        CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("ConstIdx elem {cur_ty}"),
                        }
                    })?;
                    let elem_layout = self
                        .tcx
                        .layout_of(TypingEnv::fully_monomorphized().as_query_input(elem_ty))
                        .map_err(|_| CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("ConstIdx layout {elem_ty}"),
                        })?;
                    let real_idx = if from_end {
                        min_length.saturating_sub(idx)
                    } else {
                        idx
                    };
                    offset += (real_idx as u16 * elem_layout.size.bytes() as u16) as i16;
                    cur_ty = elem_ty;
                }
                ProjectionElem::Subslice { from, .. } => {
                    let elem_ty = cur_ty.builtin_index().ok_or_else(|| {
                        CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("Subslice elem {cur_ty}"),
                        }
                    })?;
                    let elem_layout = self
                        .tcx
                        .layout_of(TypingEnv::fully_monomorphized().as_query_input(elem_ty))
                        .map_err(|_| CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("Subslice layout {elem_ty}"),
                        })?;
                    offset += (from as u16 * elem_layout.size.bytes() as u16) as i16;
                }
                ProjectionElem::Index(idx_local) => {
                    let elem_ty = cur_ty.builtin_index().ok_or_else(|| {
                        CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("Index elem {cur_ty}"),
                        }
                    })?;
                    let elem_layout = self
                        .tcx
                        .layout_of(TypingEnv::fully_monomorphized().as_query_input(elem_ty))
                        .map_err(|_| CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("Index layout {elem_ty}"),
                        })?;
                    let idx_vreg = if let Some(&(Some(v), _)) = self.locals.get(&idx_local) {
                        v
                    } else if let Some(&slot_off) = self.local_stack_slots.get(&idx_local) {
                        let slot_addr = self.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(slot_addr),
                            kind: IntKind::U16,
                            op: Op::StackAddr { offset: slot_off },
                        });
                        let loaded_idx = self.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(loaded_idx),
                            kind: IntKind::U16,
                            op: Op::Load {
                                addr: slot_addr,
                                offset: 0,
                            },
                        });
                        loaded_idx
                    } else {
                        return Err(CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("Index local {idx_local:?} missing"),
                        });
                    };
                    let elem_sz = elem_layout.size.bytes() as u16;
                    let byte_off = if elem_sz == 1 {
                        idx_vreg
                    } else {
                        let sz = self.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(sz),
                            kind: IntKind::U16,
                            op: Op::Const(elem_sz),
                        });
                        let sym_idx = self.intern_sym("__gbc_mul16".to_string());
                        let prod = self.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(prod),
                            kind: IntKind::U16,
                            op: Op::Call {
                                sym_idx,
                                args: vec![(idx_vreg, IntKind::U16), (sz, IntKind::U16)],
                                has_ret: true,
                            },
                        });
                        prod
                    };
                    let sum = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(sum),
                        kind: IntKind::U16,
                        op: Op::Add(base, byte_off),
                    });
                    base = sum;
                    cur_ty = elem_ty;
                }
                ProjectionElem::Deref => {
                    let next_ptr = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(next_ptr),
                        kind: IntKind::U16,
                        op: Op::Load { addr: base, offset },
                    });
                    base = next_ptr;
                    offset = 0;
                    cur_ty = cur_ty.builtin_deref(true).ok_or_else(|| {
                        CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: format!("DerefN {cur_ty}"),
                        }
                    })?;
                }
                other => {
                    return Err(CodegenError::UnsupportedPlaceProjection {
                        span,
                        detail: format!("Other({other:?})"),
                    });
                }
            }
        }

        Ok((base, offset))
    }

    fn lower_place_read(
        &mut self,
        place: &Place<'tcx>,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<(VReg, IntKind)> {
        if place.projection.is_empty()
            && !self.local_stack_slots.contains_key(&place.local)
            && let Some(&(Some(vreg), Some(kind))) = self.locals.get(&place.local)
        {
            return Ok((vreg, kind));
        }
        let place_ty = self.mono(place.ty(&self.body.local_decls, self.tcx).ty);
        let kind = int_kind_of(self.tcx, place_ty, span)?.ok_or_else(|| {
            CodegenError::UnsupportedType {
                span,
                ty: rustc_middle::ty::print::with_no_trimmed_paths!(place_ty.to_string()),
            }
        })?;
        let (addr, offset) = self.lower_place_addr(place, insts, span)?;
        let dst = self.fresh_vreg();
        insts.push(Inst {
            dst: Some(dst),
            kind,
            op: Op::Load { addr, offset },
        });
        Ok((dst, kind))
    }

    fn lower_operand(
        &mut self,
        op: &Operand<'tcx>,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<(VReg, IntKind)> {
        match op {
            Operand::Copy(place) | Operand::Move(place) => {
                self.lower_place_read(place, insts, span)
            }
            Operand::Constant(c) => {
                let c_ty = self.mono(c.const_.ty());
                let kind = int_kind_of(self.tcx, c_ty, span)?.ok_or_else(|| {
                    CodegenError::UnsupportedType {
                        span,
                        ty: rustc_middle::ty::print::with_no_trimmed_paths!(c_ty.to_string()),
                    }
                })?;
                let mc = self.mono(c.const_);
                let dst = self.lower_const_scalar(&mc, kind, insts, span)?;
                Ok((dst, kind))
            }
            Operand::RuntimeChecks(_) => {
                let dst = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(dst),
                    kind: IntKind::BOOL,
                    op: Op::Const(0),
                });
                Ok((dst, IntKind::BOOL))
            }
        }
    }

    fn store_vtable(
        &mut self,
        (source, principal): (Ty<'tcx>, Option<PolyExistentialTraitRef<'tcx>>),
        (addr, offset): (VReg, i16),
        insts: &mut Vec<Inst>,
    ) -> Result<()> {
        let principal = principal.map(|p| {
            self.tcx
                .normalize_erasing_late_bound_regions(TypingEnv::fully_monomorphized(), p)
        });
        let alloc_id = self.tcx.vtable_allocation((source, principal));
        let sym = self.alloc_sym(alloc_id)?;
        let sym_idx = self.intern_sym(sym);
        let vtable = self.fresh_vreg();
        insts.push(Inst {
            dst: Some(vtable),
            kind: IntKind::U16,
            op: Op::SymAddr { sym_idx },
        });
        insts.push(Inst {
            dst: None,
            kind: IntKind::U16,
            op: Op::Store {
                addr,
                offset,
                val: vtable,
                bits: 16,
            },
        });
        Ok(())
    }

    fn lower_mul_overflow(
        &mut self,
        (res, ovf): (VReg, VReg),
        (lhs, rhs): (VReg, VReg),
        kind: IntKind,
        insts: &mut Vec<Inst>,
    ) {
        let mut push = |dst, kind, op| {
            insts.push(Inst {
                dst: Some(dst),
                kind,
                op,
            })
        };
        let call = |this: &mut Self, name: &str, args| Op::Call {
            sym_idx: this.intern_sym(name.to_string()),
            args,
            has_ret: true,
        };
        if kind.bits <= 8 {
            let (wide_kind, extend): (_, fn(VReg) -> Op) = if kind.signed {
                (IntKind::I16, Op::SExt)
            } else {
                (IntKind::U16, Op::ZExt)
            };
            let [l, r, wide, back] = std::array::from_fn(|_| self.fresh_vreg());
            push(l, wide_kind, extend(lhs));
            push(r, wide_kind, extend(rhs));
            let args = vec![(l, wide_kind), (r, wide_kind)];
            push(wide, wide_kind, call(self, "__gbc_mul16", args));
            push(res, kind, Op::Copy(wide));
            push(back, wide_kind, extend(res));
            push(
                ovf,
                IntKind::BOOL,
                Op::Cmp {
                    cond: CmpCond::Ne,
                    signed: false,
                    lhs: wide,
                    rhs: back,
                },
            );
        } else {
            let args = vec![(lhs, kind), (rhs, kind)];
            push(res, kind, call(self, "__gbc_mul16", args.clone()));
            let check = if kind.signed {
                "__gbc_smul16_overflows"
            } else {
                "__gbc_umul16_overflows"
            };
            push(ovf, IntKind::BOOL, call(self, check, args));
        }
    }

    fn lower_discriminant(
        &mut self,
        place: &Place<'tcx>,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<(Option<VReg>, Option<IntKind>)> {
        let place_ty = self.mono(place.ty(&self.body.local_decls, self.tcx).ty);
        let discr_ty = place_ty.discriminant_ty(self.tcx);
        let discr_kind = try_int_kind_of(self.tcx, discr_ty).unwrap_or(IntKind::U8);
        match classify_type(self.tcx, place_ty, span)? {
            LocalKind::Zst => {
                let dst = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(dst),
                    kind: discr_kind,
                    op: Op::Const(0),
                });
                Ok((Some(dst), Some(discr_kind)))
            }
            LocalKind::Scalar(_) => {
                let (v, _) = self.lower_place_read(place, insts, span)?;
                Ok((Some(v), Some(discr_kind)))
            }
            LocalKind::Stack(_) => {
                let layout = self
                    .tcx
                    .layout_of(TypingEnv::fully_monomorphized().as_query_input(place_ty))
                    .map_err(|_| CodegenError::UnsupportedType {
                        span,
                        ty: rustc_middle::ty::print::with_no_trimmed_paths!(place_ty.to_string()),
                    })?;
                let (addr, off) = self.lower_place_addr(place, insts, span)?;
                let dst = self.fresh_vreg();
                match &layout.variants {
                    rustc_abi::Variants::Empty | rustc_abi::Variants::Single { .. } => {
                        let idx = match layout.variants {
                            rustc_abi::Variants::Single { index } => index.as_u32() as u16,
                            _ => 0,
                        };
                        insts.push(Inst {
                            dst: Some(dst),
                            kind: discr_kind,
                            op: Op::Const(idx),
                        });
                    }
                    rustc_abi::Variants::Multiple {
                        tag_encoding,
                        tag_field,
                        tag,
                        ..
                    } => {
                        let tag_off =
                            off + layout.fields.offset(tag_field.as_usize()).bytes() as i16;
                        let tag_bytes = tag.size(&self.tcx).bytes() as usize;
                        if tag_bytes > 2
                            && let rustc_abi::TagEncoding::Niche {
                                untagged_variant,
                                niche_variants,
                                niche_start,
                            } = tag_encoding
                            && niche_variants.start == niche_variants.last
                            && ((niche_variants.start.as_u32() == 0
                                && untagged_variant.as_u32() == 1)
                                || (niche_variants.start.as_u32() == 1
                                    && untagged_variant.as_u32() == 0))
                        {
                            let mut acc: Option<VReg> = None;
                            for byte_idx in (0..tag_bytes).step_by(2) {
                                let (chunk, chunk_kind) = if byte_idx + 1 < tag_bytes {
                                    let v = self.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(v),
                                        kind: IntKind::U16,
                                        op: Op::Load {
                                            addr,
                                            offset: tag_off + byte_idx as i16,
                                        },
                                    });
                                    (v, IntKind::U16)
                                } else {
                                    let b = self.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(b),
                                        kind: IntKind::U8,
                                        op: Op::Load {
                                            addr,
                                            offset: tag_off + byte_idx as i16,
                                        },
                                    });
                                    let v = self.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(v),
                                        kind: IntKind::U16,
                                        op: Op::ZExt(b),
                                    });
                                    (v, IntKind::U16)
                                };
                                let mask = ((*niche_start >> (byte_idx * 8)) & 0xffff) as u16;
                                let diff = if mask == 0 {
                                    chunk
                                } else {
                                    let mv = self.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(mv),
                                        kind: chunk_kind,
                                        op: Op::Const(mask),
                                    });
                                    let x = self.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(x),
                                        kind: chunk_kind,
                                        op: Op::Xor(chunk, mv),
                                    });
                                    x
                                };
                                acc = Some(match acc {
                                    None => diff,
                                    Some(prev) => {
                                        let o = self.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(o),
                                            kind: IntKind::U16,
                                            op: Op::Or(prev, diff),
                                        });
                                        o
                                    }
                                });
                            }
                            let acc = acc.unwrap();
                            let zero = self.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(zero),
                                kind: IntKind::U16,
                                op: Op::Const(0),
                            });
                            let cond = if niche_variants.start.as_u32() == 0 {
                                CmpCond::Ne
                            } else {
                                CmpCond::Eq
                            };
                            let cmp_v = self.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(cmp_v),
                                kind: IntKind::BOOL,
                                op: Op::Cmp {
                                    cond,
                                    signed: false,
                                    lhs: acc,
                                    rhs: zero,
                                },
                            });
                            insts.push(Inst {
                                dst: Some(dst),
                                kind: discr_kind,
                                op: if discr_kind.bits > 8 {
                                    Op::ZExt(cmp_v)
                                } else {
                                    Op::Copy(cmp_v)
                                },
                            });
                        } else {
                            let tag_bits = (tag_bytes * 8).clamp(8, 16) as u8;
                            let tag_kind = if tag_bits <= 8 {
                                IntKind::U8
                            } else {
                                IntKind::U16
                            };
                            let raw_tag = self.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(raw_tag),
                                kind: tag_kind,
                                op: Op::Load {
                                    addr,
                                    offset: tag_off,
                                },
                            });
                            let read_tag = || match tag.primitive() {
                                _ if discr_kind.bits <= tag_kind.bits => Op::Copy(raw_tag),
                                rustc_abi::Primitive::Int(_, true) => Op::SExt(raw_tag),
                                _ => Op::ZExt(raw_tag),
                            };
                            match tag_encoding {
                                rustc_abi::TagEncoding::Direct => {
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind: discr_kind,
                                        op: read_tag(),
                                    });
                                }
                                rustc_abi::TagEncoding::Niche {
                                    untagged_variant,
                                    niche_variants,
                                    niche_start,
                                } => {
                                    if niche_variants.start == niche_variants.last {
                                        let nv = niche_variants.start.as_u32() as u16;
                                        let uv = untagged_variant.as_u32() as u16;
                                        let ns = *niche_start as u16;
                                        let nsv = self.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(nsv),
                                            kind: tag_kind,
                                            op: Op::Const(ns),
                                        });
                                        let cond = if nv == 0 && uv == 1 {
                                            CmpCond::Ne
                                        } else {
                                            CmpCond::Eq
                                        };
                                        let cmp_v = self.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(cmp_v),
                                            kind: IntKind::BOOL,
                                            op: Op::Cmp {
                                                cond,
                                                signed: false,
                                                lhs: raw_tag,
                                                rhs: nsv,
                                            },
                                        });
                                        if (nv == 0 && uv == 1) || (nv == 1 && uv == 0) {
                                            insts.push(Inst {
                                                dst: Some(dst),
                                                kind: discr_kind,
                                                op: if discr_kind.bits > 8 {
                                                    Op::ZExt(cmp_v)
                                                } else {
                                                    Op::Copy(cmp_v)
                                                },
                                            });
                                        } else {
                                            insts.push(Inst {
                                                dst: Some(dst),
                                                kind: discr_kind,
                                                op: read_tag(),
                                            });
                                        }
                                    } else {
                                        insts.push(Inst {
                                            dst: Some(dst),
                                            kind: discr_kind,
                                            op: read_tag(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                Ok((Some(dst), Some(discr_kind)))
            }
        }
    }

    fn lower_rvalue(
        &mut self,
        rvalue: &Rvalue<'tcx>,
        insts: &mut Vec<Inst>,
        span: Span,
    ) -> Result<(Option<VReg>, Option<IntKind>)> {
        match rvalue {
            Rvalue::Use(op, _) => {
                let (src, kind) = self.lower_operand(op, insts, span)?;
                let dst = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(dst),
                    kind,
                    op: Op::Copy(src),
                });
                Ok((Some(dst), Some(kind)))
            }
            Rvalue::UnaryOp(unop, op) => match unop {
                UnOp::Neg | UnOp::Not => {
                    let op_ty = self.mono(op.ty(&self.body.local_decls, self.tcx));
                    let (src, kind) = self.lower_operand(op, insts, span)?;
                    let dst = self.fresh_vreg();
                    let op = if matches!(unop, UnOp::Neg) {
                        Op::Neg(src)
                    } else if op_ty.is_bool() {
                        let one = self.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(one),
                            kind,
                            op: Op::Const(1),
                        });
                        Op::Xor(src, one)
                    } else {
                        Op::Not(src)
                    };
                    insts.push(Inst {
                        dst: Some(dst),
                        kind,
                        op,
                    });
                    Ok((Some(dst), Some(kind)))
                }
                UnOp::PtrMetadata => {
                    let (Operand::Copy(place) | Operand::Move(place)) = op else {
                        return Err(CodegenError::UnsupportedRvalue {
                            span,
                            kind: "PtrMetadataConst",
                        });
                    };
                    let (addr, offset) = self.lower_place_addr(place, insts, span)?;
                    let dst = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(dst),
                        kind: IntKind::U16,
                        op: Op::Load {
                            addr,
                            offset: offset + 2,
                        },
                    });
                    Ok((Some(dst), Some(IntKind::U16)))
                }
            },
            Rvalue::CopyForDeref(place) => {
                let (src, kind) = self.lower_place_read(place, insts, span)?;
                let dst = self.fresh_vreg();
                insts.push(Inst {
                    dst: Some(dst),
                    kind,
                    op: Op::Copy(src),
                });
                Ok((Some(dst), Some(kind)))
            }
            Rvalue::BinaryOp(binop, pair) => {
                let (lhs, rhs) = &**pair;
                let lty = self.mono(lhs.ty(&self.body.local_decls, self.tcx));
                if let Some((tag, lsize)) = wide_type_tag(lty) {
                    let rty = self.mono(rhs.ty(&self.body.local_decls, self.tcx));
                    let rsize = wide_type_tag(rty).map(|(_, s)| s).unwrap_or(2);
                    let lp = self.lower_stack_operand_ptr(lhs, lsize, insts, span)?;
                    let rp = self.lower_stack_operand_ptr(rhs, rsize, insts, span)?;
                    let op_name = match binop {
                        BinOp::Eq => "eq",
                        BinOp::Ne => "ne",
                        BinOp::Lt => "lt",
                        BinOp::Le => "le",
                        BinOp::Gt => "gt",
                        BinOp::Ge => "ge",
                        BinOp::Cmp => "cmp",
                        _ => {
                            return Err(CodegenError::UnsupportedRvalue {
                                span,
                                kind: "WideBinaryOpToScalar",
                            });
                        }
                    };
                    let sym_idx = self.intern_sym(format!("__sm83_{op_name}_{tag}"));
                    let dst = self.fresh_vreg();
                    let kind = if matches!(binop, BinOp::Cmp) {
                        IntKind::I8
                    } else {
                        IntKind::BOOL
                    };
                    insts.push(Inst {
                        dst: Some(dst),
                        kind,
                        op: Op::Call {
                            sym_idx,
                            args: vec![(lp, IntKind::U16), (rp, IntKind::U16)],
                            has_ret: true,
                        },
                    });
                    return Ok((Some(dst), Some(kind)));
                }
                let (l, lkind) = self.lower_operand(lhs, insts, span)?;
                let rty = self.mono(rhs.ty(&self.body.local_decls, self.tcx));
                let r = if let Some((_, rsize)) = wide_type_tag(rty) {
                    let rp = self.lower_stack_operand_ptr(rhs, rsize, insts, span)?;
                    let rv = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(rv),
                        kind: IntKind::U8,
                        op: Op::Load {
                            addr: rp,
                            offset: 0,
                        },
                    });
                    rv
                } else {
                    self.lower_operand(rhs, insts, span)?.0
                };
                let dst = self.fresh_vreg();
                let (op, out_kind) = match binop {
                    BinOp::Add | BinOp::AddUnchecked => (Op::Add(l, r), lkind),
                    BinOp::Sub | BinOp::SubUnchecked => (Op::Sub(l, r), lkind),
                    BinOp::BitAnd => (Op::And(l, r), lkind),
                    BinOp::BitOr => (Op::Or(l, r), lkind),
                    BinOp::BitXor => (Op::Xor(l, r), lkind),
                    BinOp::Shl | BinOp::ShlUnchecked => (Op::Shl { lhs: l, rhs: r }, lkind),
                    BinOp::Shr | BinOp::ShrUnchecked => (
                        Op::Shr {
                            lhs: l,
                            rhs: r,
                            signed: lkind.signed,
                        },
                        lkind,
                    ),
                    BinOp::Eq => (
                        Op::Cmp {
                            cond: CmpCond::Eq,
                            signed: lkind.signed,
                            lhs: l,
                            rhs: r,
                        },
                        IntKind::BOOL,
                    ),
                    BinOp::Ne => (
                        Op::Cmp {
                            cond: CmpCond::Ne,
                            signed: lkind.signed,
                            lhs: l,
                            rhs: r,
                        },
                        IntKind::BOOL,
                    ),
                    BinOp::Lt => (
                        Op::Cmp {
                            cond: CmpCond::Lt,
                            signed: lkind.signed,
                            lhs: l,
                            rhs: r,
                        },
                        IntKind::BOOL,
                    ),
                    BinOp::Le => (
                        Op::Cmp {
                            cond: CmpCond::Le,
                            signed: lkind.signed,
                            lhs: l,
                            rhs: r,
                        },
                        IntKind::BOOL,
                    ),
                    BinOp::Gt => (
                        Op::Cmp {
                            cond: CmpCond::Gt,
                            signed: lkind.signed,
                            lhs: l,
                            rhs: r,
                        },
                        IntKind::BOOL,
                    ),
                    BinOp::Ge => (
                        Op::Cmp {
                            cond: CmpCond::Ge,
                            signed: lkind.signed,
                            lhs: l,
                            rhs: r,
                        },
                        IntKind::BOOL,
                    ),
                    BinOp::Mul | BinOp::MulUnchecked => {
                        let sym = if lkind.bits <= 8 {
                            "__gbc_mul8"
                        } else {
                            "__gbc_mul16"
                        };
                        let sym_idx = self.intern_sym(sym.to_string());
                        (
                            Op::Call {
                                sym_idx,
                                args: vec![(l, lkind), (r, lkind)],
                                has_ret: true,
                            },
                            lkind,
                        )
                    }
                    BinOp::Div => {
                        let sym = match (lkind.bits <= 8, lkind.signed) {
                            (true, false) => "__gbc_udiv8",
                            (true, true) => "__gbc_sdiv8",
                            (false, false) => "__gbc_udiv16",
                            (false, true) => "__gbc_sdiv16",
                        };
                        let sym_idx = self.intern_sym(sym.to_string());
                        (
                            Op::Call {
                                sym_idx,
                                args: vec![(l, lkind), (r, lkind)],
                                has_ret: true,
                            },
                            lkind,
                        )
                    }
                    BinOp::Rem => {
                        let sym = match (lkind.bits <= 8, lkind.signed) {
                            (true, false) => "__gbc_urem8",
                            (true, true) => "__gbc_srem8",
                            (false, false) => "__gbc_urem16",
                            (false, true) => "__gbc_srem16",
                        };
                        let sym_idx = self.intern_sym(sym.to_string());
                        (
                            Op::Call {
                                sym_idx,
                                args: vec![(l, lkind), (r, lkind)],
                                has_ret: true,
                            },
                            lkind,
                        )
                    }
                    BinOp::Offset => {
                        let ptr_ty = self.mono(lhs.ty(&self.body.local_decls, self.tcx));
                        let elem_size = ptr_ty
                            .builtin_deref(true)
                            .and_then(|elem| {
                                self.tcx
                                    .layout_of(
                                        TypingEnv::fully_monomorphized().as_query_input(elem),
                                    )
                                    .ok()
                            })
                            .map(|l| l.size.bytes() as u16)
                            .unwrap_or(1);
                        if elem_size == 1 {
                            (Op::Add(l, r), lkind)
                        } else {
                            let sz = self.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(sz),
                                kind: IntKind::U16,
                                op: Op::Const(elem_size),
                            });
                            let sym_idx = self.intern_sym("__gbc_mul16".to_string());
                            let scaled = self.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(scaled),
                                kind: IntKind::U16,
                                op: Op::Call {
                                    sym_idx,
                                    args: vec![(r, IntKind::U16), (sz, IntKind::U16)],
                                    has_ret: true,
                                },
                            });
                            (Op::Add(l, scaled), lkind)
                        }
                    }
                    BinOp::Cmp => {
                        let sym_idx = self.intern_sym(if lkind.bits <= 8 {
                            "__sm83_cmp8".to_string()
                        } else {
                            "__sm83_cmp16".to_string()
                        });
                        (
                            Op::Call {
                                sym_idx,
                                args: vec![(l, lkind), (r, lkind)],
                                has_ret: true,
                            },
                            IntKind::I8,
                        )
                    }
                    _ => {
                        return Err(CodegenError::UnsupportedRvalue {
                            span,
                            kind: "BinaryOp",
                        });
                    }
                };
                insts.push(Inst {
                    dst: Some(dst),
                    kind: out_kind,
                    op,
                });
                Ok((Some(dst), Some(out_kind)))
            }
            Rvalue::Ref(_, _, place) | Rvalue::RawPtr(_, place) => {
                let (addr, offset) = self.lower_place_addr(place, insts, span)?;
                if offset == 0 {
                    Ok((Some(addr), Some(IntKind::U16)))
                } else {
                    let off_v = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(off_v),
                        kind: IntKind::U16,
                        op: Op::Const(offset as u16),
                    });
                    let dst = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(dst),
                        kind: IntKind::U16,
                        op: Op::Add(addr, off_v),
                    });
                    Ok((Some(dst), Some(IntKind::U16)))
                }
            }
            Rvalue::Discriminant(place) => self.lower_discriminant(place, insts, span),
            Rvalue::Cast(_, op, target_ty) => {
                let op_ty = self.mono(op.ty(&self.body.local_decls, self.tcx));
                if let TyKind::FnDef(def_id, substs) = op_ty.kind() {
                    let sym = Instance::try_resolve(
                        self.tcx,
                        TypingEnv::fully_monomorphized(),
                        *def_id,
                        substs.skip_binder(),
                    )
                    .ok()
                    .flatten()
                    .map(|inst| format!("__rust_{}", self.tcx.symbol_name(inst).name))
                    .unwrap_or_else(|| "__sm83_fn_stub".to_string());
                    let sym_idx = self.intern_sym(sym);
                    let dst = self.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(dst),
                        kind: IntKind::U16,
                        op: Op::SymAddr { sym_idx },
                    });
                    return Ok((Some(dst), Some(IntKind::U16)));
                }
                let (src, src_bits, src_signed) = match classify_type(self.tcx, op_ty, span)? {
                    LocalKind::Stack(_) => {
                        let v = match op {
                            Operand::Copy(p) | Operand::Move(p) => {
                                let (addr, off) = self.lower_place_addr(p, insts, span)?;
                                let v = self.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(v),
                                    kind: IntKind::U16,
                                    op: Op::Load { addr, offset: off },
                                });
                                v
                            }
                            Operand::Constant(c) => {
                                let mc = self.mono(c.const_);
                                self.lower_const_scalar(&mc, IntKind::U16, insts, span)?
                            }
                            Operand::RuntimeChecks(_) => {
                                let v = self.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(v),
                                    kind: IntKind::U16,
                                    op: Op::Const(0),
                                });
                                v
                            }
                        };
                        (v, 16u8, false)
                    }
                    _ => {
                        let (v, sk) = self.lower_operand(op, insts, span)?;
                        (v, sk.bits, sk.signed)
                    }
                };
                let target_ty = self.mono(*target_ty);
                let target_kind = int_kind_of(self.tcx, target_ty, span)?;
                let dst = self.fresh_vreg();
                let kind = target_kind.unwrap_or(IntKind::U8);
                let op = if src_bits <= 8 && kind.bits > 8 {
                    if src_signed {
                        Op::SExt(src)
                    } else {
                        Op::ZExt(src)
                    }
                } else {
                    Op::Copy(src)
                };
                insts.push(Inst {
                    dst: Some(dst),
                    kind,
                    op,
                });
                Ok((Some(dst), target_kind))
            }
            Rvalue::Aggregate(_, fields) if fields.is_empty() => Ok((None, None)),
            other => {
                let kind = match other {
                    Rvalue::Use(..) => "Use",
                    Rvalue::Repeat(_, _) => "Repeat",
                    Rvalue::Ref(_, _, _) => "Ref",
                    Rvalue::RawPtr(_, _) => "RawPtr",
                    Rvalue::ThreadLocalRef(_) => "ThreadLocalRef",
                    Rvalue::Cast(_, _, _) => "Cast",
                    Rvalue::BinaryOp(_, _) => "BinaryOp",
                    Rvalue::UnaryOp(_, _) => "UnaryOp",
                    Rvalue::Discriminant(_) => "Discriminant",
                    Rvalue::Aggregate(_, _) => "Aggregate",
                    Rvalue::CopyForDeref(_) => "CopyForDeref",
                    Rvalue::WrapUnsafeBinder(_, _) => "WrapUnsafeBinder",
                    _ => "Other",
                };
                Err(CodegenError::UnsupportedRvalue { span, kind })
            }
        }
    }
}

fn eval_const<'tcx>(c: &Const<'tcx>, tcx: TyCtxt<'tcx>, span: Span) -> Result<u16> {
    let cv = c
        .eval(tcx, TypingEnv::fully_monomorphized(), span)
        .map_err(|_| CodegenError::ConstEval { span })?;
    match cv {
        ConstValue::ZeroSized => Ok(0),
        ConstValue::Scalar(scalar) => match scalar {
            rustc_middle::mir::interpret::Scalar::Int(int) => Ok(int.to_bits(int.size()) as u16),
            rustc_middle::mir::interpret::Scalar::Ptr(ptr, _) => {
                Ok(ptr.into_raw_parts().1.bytes() as u16)
            }
        },
        ConstValue::Slice { meta, .. } => Ok(meta as u16),
        ConstValue::Indirect { alloc_id, offset } => {
            let alloc = tcx.global_alloc(alloc_id).unwrap_memory();
            let start = offset.bytes() as usize;
            let len = alloc.inner().len().saturating_sub(start).min(2);
            let bytes = alloc
                .inner()
                .inspect_with_uninit_and_ptr_outside_interpreter(start..start + len);
            let mut val = 0u16;
            for (i, &b) in bytes.iter().enumerate() {
                val |= u16::from(b) << (i * 8);
            }
            Ok(val)
        }
    }
}

pub fn lower_mir<'tcx>(
    tcx: TyCtxt<'tcx>,
    instance: Instance<'tcx>,
    cgu_prefix: &str,
    const_allocs: &mut BTreeMap<AllocId, StaticItem>,
    collected_fns: &std::collections::HashSet<String>,
) -> Result<FuncIr> {
    let body = tcx.instance_mir(instance.def);
    let symbol = format!("__rust_{}", tcx.symbol_name(instance).name);
    let mir_text = String::new();

    let mut lowerer = MirLowerer::new(tcx, instance, body, cgu_prefix, const_allocs, collected_fns);
    let mut addr_taken = std::collections::HashSet::new();
    for data in body.basic_blocks.iter() {
        for stmt in &data.statements {
            if let StatementKind::Assign(assign) = &stmt.kind
                && let (_, Rvalue::Ref(_, _, p) | Rvalue::RawPtr(_, p)) = &**assign
                && !matches!(p.projection.first(), Some(ProjectionElem::Deref))
            {
                addr_taken.insert(p.local);
            }
        }
        if let Some(term) = &data.terminator
            && let TerminatorKind::Drop { place, .. } = &term.kind
            && !matches!(place.projection.first(), Some(ProjectionElem::Deref))
        {
            addr_taken.insert(place.local);
        }
    }

    let mut entry_params = Vec::new();
    let mut entry_insts = Vec::new();
    let ret_ty = lowerer.mono(body.return_ty());
    let ret_kind = match classify_type(tcx, ret_ty, body.span)? {
        LocalKind::Zst => None,
        LocalKind::Scalar(k) => Some(k),
        LocalKind::Stack(size) => {
            let sret_ptr = lowerer.fresh_vreg();
            entry_params.push((sret_ptr, IntKind::U16));
            lowerer.sret = Some((sret_ptr, size));
            lowerer.alloc_local_stack(rustc_middle::mir::RETURN_PLACE, body.span)?;
            None
        }
    };
    for (idx, arg) in body.args_iter().enumerate() {
        let ty = lowerer.mono(body.local_decls[arg].ty);
        let span = body.local_decls[arg].source_info.span;
        if body.spread_arg == Some(arg)
            && let TyKind::Tuple(fields) = ty.kind()
        {
            match classify_type(tcx, ty, span)? {
                LocalKind::Zst => {
                    lowerer.locals.insert(arg, (None, None));
                }
                LocalKind::Scalar(_) => {
                    unreachable!("tuples are never classified as scalar")
                }
                LocalKind::Stack(_) => {
                    let layout = tcx
                        .layout_of(
                            rustc_middle::ty::TypingEnv::fully_monomorphized().as_query_input(ty),
                        )
                        .map_err(|_| CodegenError::UnsupportedType {
                            span,
                            ty: rustc_middle::ty::print::with_no_trimmed_paths!(ty.to_string()),
                        })?;
                    let slot_off = lowerer.alloc_local_stack(arg, span)?;
                    let dst_addr = lowerer.fresh_vreg();
                    entry_insts.push(Inst {
                        dst: Some(dst_addr),
                        kind: IntKind::U16,
                        op: Op::StackAddr { offset: slot_off },
                    });
                    for (field_idx, field_ty) in fields.iter().enumerate() {
                        let field_ty = lowerer.mono(field_ty);
                        let field_off = layout.fields.offset(field_idx).bytes() as u16;
                        match classify_type(tcx, field_ty, span)? {
                            LocalKind::Zst => {}
                            LocalKind::Scalar(kind) => {
                                let vreg = lowerer.fresh_vreg();
                                entry_params.push((vreg, kind));
                                entry_insts.push(Inst {
                                    dst: None,
                                    kind,
                                    op: Op::Store {
                                        addr: dst_addr,
                                        offset: field_off as i16,
                                        val: vreg,
                                        bits: kind.bits,
                                    },
                                });
                            }
                            LocalKind::Stack(fsize) => {
                                let arg_ptr = lowerer.fresh_vreg();
                                entry_params.push((arg_ptr, IntKind::U16));
                                let field_dst = if field_off == 0 {
                                    dst_addr
                                } else {
                                    let off_v = lowerer.fresh_vreg();
                                    entry_insts.push(Inst {
                                        dst: Some(off_v),
                                        kind: IntKind::U16,
                                        op: Op::Const(field_off),
                                    });
                                    let p = lowerer.fresh_vreg();
                                    entry_insts.push(Inst {
                                        dst: Some(p),
                                        kind: IntKind::U16,
                                        op: Op::Add(dst_addr, off_v),
                                    });
                                    p
                                };
                                entry_insts.push(Inst {
                                    dst: None,
                                    kind: IntKind::U16,
                                    op: Op::MemCopy {
                                        dst: field_dst,
                                        src: arg_ptr,
                                        size: fsize,
                                    },
                                });
                            }
                        }
                    }
                }
            }
            let _ = idx;
            continue;
        }
        match classify_type(tcx, ty, span)? {
            LocalKind::Zst => {
                lowerer.locals.insert(arg, (None, None));
            }
            LocalKind::Scalar(kind) => {
                let vreg = lowerer.fresh_vreg();
                entry_params.push((vreg, kind));
                if addr_taken.contains(&arg) {
                    let slot_off = lowerer.alloc_local_stack(arg, span)?;
                    let dst_addr = lowerer.fresh_vreg();
                    entry_insts.push(Inst {
                        dst: Some(dst_addr),
                        kind: IntKind::U16,
                        op: Op::StackAddr { offset: slot_off },
                    });
                    entry_insts.push(Inst {
                        dst: None,
                        kind,
                        op: Op::Store {
                            addr: dst_addr,
                            offset: 0,
                            val: vreg,
                            bits: kind.bits,
                        },
                    });
                } else {
                    lowerer.locals.insert(arg, (Some(vreg), Some(kind)));
                }
            }
            LocalKind::Stack(size) => {
                let arg_ptr = lowerer.fresh_vreg();
                entry_params.push((arg_ptr, IntKind::U16));
                let slot_off = lowerer.alloc_local_stack(arg, span)?;
                let dst_addr = lowerer.fresh_vreg();
                entry_insts.push(Inst {
                    dst: Some(dst_addr),
                    kind: IntKind::U16,
                    op: Op::StackAddr { offset: slot_off },
                });
                entry_insts.push(Inst {
                    dst: None,
                    kind: IntKind::U16,
                    op: Op::MemCopy {
                        dst: dst_addr,
                        src: arg_ptr,
                        size,
                    },
                });
            }
        }
        let _ = idx;
    }

    // Pre-allocate StackSlots for address-taken Scalar locals, and VRegs for the rest.
    for (local, decl) in body.local_decls.iter_enumerated() {
        if lowerer.locals.contains_key(&local) || lowerer.local_stack_slots.contains_key(&local) {
            continue;
        }
        let ty = lowerer.mono(decl.ty);
        if let LocalKind::Scalar(kind) = classify_type(tcx, ty, decl.source_info.span)? {
            if addr_taken.contains(&local) {
                lowerer.alloc_local_stack(local, decl.source_info.span)?;
            } else {
                let vreg = lowerer.fresh_vreg();
                lowerer.locals.insert(local, (Some(vreg), Some(kind)));
            }
        }
    }

    // Pre-assign BlockIds in traversal order.
    for (bb, _) in body.basic_blocks.iter_enumerated() {
        lowerer.block_id(bb);
    }

    for (bb, data) in body.basic_blocks.iter_enumerated() {
        let id = lowerer.block_id(bb);
        let mut insts = if id.0 == 0 {
            std::mem::take(&mut entry_insts)
        } else {
            Vec::new()
        };

        for stmt in &data.statements {
            let span = stmt.source_info.span;
            match &stmt.kind {
                StatementKind::Assign(assign) => {
                    let (place, rvalue) = &**assign;
                    let place_ty =
                        lowerer.mono(place.ty(&lowerer.body.local_decls, lowerer.tcx).ty);
                    match classify_type(lowerer.tcx, place_ty, span)? {
                        LocalKind::Zst => {}
                        LocalKind::Scalar(kind) => {
                            let (dst_opt, _) = lowerer.lower_rvalue(rvalue, &mut insts, span)?;
                            if place.projection.is_empty()
                                && !lowerer.local_stack_slots.contains_key(&place.local)
                            {
                                if let Some(val) = dst_opt {
                                    if let Some(&(Some(canon), _)) =
                                        lowerer.locals.get(&place.local)
                                    {
                                        insts.push(Inst {
                                            dst: Some(canon),
                                            kind,
                                            op: Op::Copy(val),
                                        });
                                    } else {
                                        lowerer.locals.insert(place.local, (Some(val), Some(kind)));
                                    }
                                }
                            } else if let Some(val) = dst_opt {
                                let (addr, offset) =
                                    lowerer.lower_place_addr(place, &mut insts, span)?;
                                insts.push(Inst {
                                    dst: None,
                                    kind,
                                    op: Op::Store {
                                        addr,
                                        offset,
                                        val,
                                        bits: kind.bits,
                                    },
                                });
                            }
                        }
                        LocalKind::Stack(size) => {
                            let (dst_addr, dst_off) =
                                lowerer.lower_place_addr(place, &mut insts, span)?;
                            match rvalue {
                                Rvalue::Use(
                                    Operand::Copy(src_place) | Operand::Move(src_place),
                                    _,
                                )
                                | Rvalue::CopyForDeref(src_place) => {
                                    let (src_addr, src_off) =
                                        lowerer.lower_place_addr(src_place, &mut insts, span)?;
                                    let final_dst = if dst_off == 0 {
                                        dst_addr
                                    } else {
                                        let o = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(o),
                                            kind: IntKind::U16,
                                            op: Op::Const(dst_off as u16),
                                        });
                                        let d = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(d),
                                            kind: IntKind::U16,
                                            op: Op::Add(dst_addr, o),
                                        });
                                        d
                                    };
                                    let final_src = if src_off == 0 {
                                        src_addr
                                    } else {
                                        let o = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(o),
                                            kind: IntKind::U16,
                                            op: Op::Const(src_off as u16),
                                        });
                                        let s = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(s),
                                            kind: IntKind::U16,
                                            op: Op::Add(src_addr, o),
                                        });
                                        s
                                    };
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::MemCopy {
                                            dst: final_dst,
                                            src: final_src,
                                            size,
                                        },
                                    });
                                }
                                Rvalue::Use(Operand::Constant(c), _) => {
                                    lowerer.lower_const_bytes(
                                        &c.const_, dst_addr, dst_off, size, &mut insts, span,
                                    )?;
                                }
                                Rvalue::Aggregate(agg_kind, fields) => {
                                    let layout = lowerer
                                        .tcx
                                        .layout_of(
                                            TypingEnv::fully_monomorphized()
                                                .as_query_input(place_ty),
                                        )
                                        .map_err(|_| CodegenError::UnsupportedType {
                                            span,
                                            ty: rustc_middle::ty::print::with_no_trimmed_paths!(
                                                place_ty.to_string()
                                            ),
                                        })?;
                                    let variant_layout = match &**agg_kind {
                                        AggregateKind::Adt(_, variant_idx, _, _, _) => {
                                            if let rustc_abi::Variants::Multiple {
                                                tag_encoding,
                                                tag_field,
                                                tag,
                                                ..
                                            } = &layout.variants
                                            {
                                                let tag_bits = (tag.size(&lowerer.tcx).bytes() * 8)
                                                    .clamp(8, 16)
                                                    as u8;
                                                let tag_kind = if tag_bits <= 8 {
                                                    IntKind::U8
                                                } else {
                                                    IntKind::U16
                                                };
                                                let tag_val_opt = match tag_encoding {
                                                    rustc_abi::TagEncoding::Direct => Some(
                                                        place_ty
                                                            .discriminant_for_variant(
                                                                lowerer.tcx,
                                                                *variant_idx,
                                                            )
                                                            .map(|d| d.val as u16)
                                                            .unwrap_or(variant_idx.as_u32() as u16),
                                                    ),
                                                    rustc_abi::TagEncoding::Niche {
                                                        untagged_variant,
                                                        niche_variants,
                                                        niche_start,
                                                    } => {
                                                        if *variant_idx == *untagged_variant {
                                                            None
                                                        } else {
                                                            let rel = variant_idx.as_u32()
                                                                - niche_variants.start.as_u32();
                                                            Some(
                                                                niche_start
                                                                    .wrapping_add(u128::from(rel))
                                                                    as u16,
                                                            )
                                                        }
                                                    }
                                                };
                                                if let Some(tag_val) = tag_val_opt {
                                                    let tv = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(tv),
                                                        kind: tag_kind,
                                                        op: Op::Const(tag_val),
                                                    });
                                                    let tag_off = dst_off
                                                        + layout
                                                            .fields
                                                            .offset(tag_field.as_usize())
                                                            .bytes()
                                                            as i16;
                                                    insts.push(Inst {
                                                        dst: None,
                                                        kind: tag_kind,
                                                        op: Op::Store {
                                                            addr: dst_addr,
                                                            offset: tag_off,
                                                            val: tv,
                                                            bits: tag_bits,
                                                        },
                                                    });
                                                }
                                            }
                                            let cx = LayoutCx::new(
                                                lowerer.tcx,
                                                TypingEnv::fully_monomorphized(),
                                            );
                                            layout.for_variant(&cx, *variant_idx)
                                        }
                                        _ => layout,
                                    };
                                    for (idx, field_op) in fields.iter_enumerated() {
                                        let field_ty = lowerer.mono(
                                            field_op.ty(&lowerer.body.local_decls, lowerer.tcx),
                                        );
                                        let field_off = dst_off
                                            + variant_layout.fields.offset(idx.as_usize()).bytes()
                                                as i16;
                                        match classify_type(lowerer.tcx, field_ty, span)? {
                                            LocalKind::Zst => {}
                                            LocalKind::Scalar(fk) => {
                                                let (val, _) = lowerer
                                                    .lower_operand(field_op, &mut insts, span)?;
                                                insts.push(Inst {
                                                    dst: None,
                                                    kind: fk,
                                                    op: Op::Store {
                                                        addr: dst_addr,
                                                        offset: field_off,
                                                        val,
                                                        bits: fk.bits,
                                                    },
                                                });
                                            }
                                            LocalKind::Stack(fsize) => match field_op {
                                                Operand::Copy(sp) | Operand::Move(sp) => {
                                                    let (sa, so) = lowerer
                                                        .lower_place_addr(sp, &mut insts, span)?;
                                                    let src_p = if so == 0 {
                                                        sa
                                                    } else {
                                                        let o = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(o),
                                                            kind: IntKind::U16,
                                                            op: Op::Const(so as u16),
                                                        });
                                                        let p = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(p),
                                                            kind: IntKind::U16,
                                                            op: Op::Add(sa, o),
                                                        });
                                                        p
                                                    };
                                                    let dst_p = if field_off == 0 {
                                                        dst_addr
                                                    } else {
                                                        let o = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(o),
                                                            kind: IntKind::U16,
                                                            op: Op::Const(field_off as u16),
                                                        });
                                                        let p = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(p),
                                                            kind: IntKind::U16,
                                                            op: Op::Add(dst_addr, o),
                                                        });
                                                        p
                                                    };
                                                    insts.push(Inst {
                                                        dst: None,
                                                        kind: IntKind::U16,
                                                        op: Op::MemCopy {
                                                            dst: dst_p,
                                                            src: src_p,
                                                            size: fsize,
                                                        },
                                                    });
                                                }
                                                Operand::Constant(c) => {
                                                    lowerer.lower_const_bytes(
                                                        &c.const_, dst_addr, field_off, fsize,
                                                        &mut insts, span,
                                                    )?;
                                                }
                                                Operand::RuntimeChecks(_) => {}
                                            },
                                        }
                                    }
                                }
                                Rvalue::Cast(_, op, _) => {
                                    let op_ty =
                                        lowerer.mono(op.ty(&lowerer.body.local_decls, lowerer.tcx));
                                    match classify_type(lowerer.tcx, op_ty, span)? {
                                        LocalKind::Zst => {}
                                        LocalKind::Scalar(sk) => {
                                            let (val, _) =
                                                lowerer.lower_operand(op, &mut insts, span)?;
                                            insts.push(Inst {
                                                dst: None,
                                                kind: sk,
                                                op: Op::Store {
                                                    addr: dst_addr,
                                                    offset: dst_off,
                                                    val,
                                                    bits: sk.bits,
                                                },
                                            });
                                            let mut is_fat_ptr_cast = false;
                                            if size >= 4
                                                && let Some(source) = op_ty.builtin_deref(true)
                                                && let Some(target) = place_ty.builtin_deref(true)
                                                && let TyKind::Dynamic(data, _) = target.kind()
                                                && !matches!(source.kind(), TyKind::Dynamic(..))
                                            {
                                                is_fat_ptr_cast = true;
                                                lowerer.store_vtable(
                                                    (source, data.principal()),
                                                    (dst_addr, dst_off + 2),
                                                    &mut insts,
                                                )?;
                                            }
                                            if size >= 4
                                                && let Some(pointee) = op_ty.builtin_deref(true)
                                                && let TyKind::Array(_, len_const) = pointee.kind()
                                                && let Some(len) =
                                                    len_const.try_to_target_usize(lowerer.tcx)
                                            {
                                                is_fat_ptr_cast = true;
                                                let lv = lowerer.fresh_vreg();
                                                insts.push(Inst {
                                                    dst: Some(lv),
                                                    kind: IntKind::U16,
                                                    op: Op::Const(len as u16),
                                                });
                                                insts.push(Inst {
                                                    dst: None,
                                                    kind: IntKind::U16,
                                                    op: Op::Store {
                                                        addr: dst_addr,
                                                        offset: dst_off + 2,
                                                        val: lv,
                                                        bits: 16,
                                                    },
                                                });
                                            }
                                            let sk_bytes = sk.bits.div_ceil(8) as u16;
                                            if !is_fat_ptr_cast && size > sk_bytes {
                                                let fill = if sk.signed {
                                                    let zero = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(zero),
                                                        kind: sk,
                                                        op: Op::Const(0),
                                                    });
                                                    let is_neg = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(is_neg),
                                                        kind: IntKind::BOOL,
                                                        op: Op::Cmp {
                                                            cond: CmpCond::Lt,
                                                            signed: true,
                                                            lhs: val,
                                                            rhs: zero,
                                                        },
                                                    });
                                                    let z8 = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(z8),
                                                        kind: IntKind::U8,
                                                        op: Op::Const(0),
                                                    });
                                                    let f = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(f),
                                                        kind: IntKind::U8,
                                                        op: Op::Sub(z8, is_neg),
                                                    });
                                                    f
                                                } else {
                                                    let z8 = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(z8),
                                                        kind: IntKind::U8,
                                                        op: Op::Const(0),
                                                    });
                                                    z8
                                                };
                                                for i in sk_bytes..size {
                                                    insts.push(Inst {
                                                        dst: None,
                                                        kind: IntKind::U8,
                                                        op: Op::Store {
                                                            addr: dst_addr,
                                                            offset: dst_off + i as i16,
                                                            val: fill,
                                                            bits: 8,
                                                        },
                                                    });
                                                }
                                            }
                                        }
                                        LocalKind::Stack(ssize) => {
                                            if let Operand::Copy(sp) | Operand::Move(sp) = op {
                                                let (sa, so) = lowerer
                                                    .lower_place_addr(sp, &mut insts, span)?;
                                                let src_p = if so == 0 {
                                                    sa
                                                } else {
                                                    let o = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(o),
                                                        kind: IntKind::U16,
                                                        op: Op::Const(so as u16),
                                                    });
                                                    let p = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(p),
                                                        kind: IntKind::U16,
                                                        op: Op::Add(sa, o),
                                                    });
                                                    p
                                                };
                                                let dst_p = if dst_off == 0 {
                                                    dst_addr
                                                } else {
                                                    let o = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(o),
                                                        kind: IntKind::U16,
                                                        op: Op::Const(dst_off as u16),
                                                    });
                                                    let p = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(p),
                                                        kind: IntKind::U16,
                                                        op: Op::Add(dst_addr, o),
                                                    });
                                                    p
                                                };
                                                insts.push(Inst {
                                                    dst: None,
                                                    kind: IntKind::U16,
                                                    op: Op::MemCopy {
                                                        dst: dst_p,
                                                        src: src_p,
                                                        size: size.min(ssize),
                                                    },
                                                });
                                                if size > ssize && ssize > 0 {
                                                    let fill = if op_ty.is_signed() {
                                                        let top = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(top),
                                                            kind: IntKind::I8,
                                                            op: Op::Load {
                                                                addr: src_p,
                                                                offset: (ssize - 1) as i16,
                                                            },
                                                        });
                                                        let zero = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(zero),
                                                            kind: IntKind::I8,
                                                            op: Op::Const(0),
                                                        });
                                                        let is_neg = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(is_neg),
                                                            kind: IntKind::BOOL,
                                                            op: Op::Cmp {
                                                                cond: CmpCond::Lt,
                                                                signed: true,
                                                                lhs: top,
                                                                rhs: zero,
                                                            },
                                                        });
                                                        let z8 = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(z8),
                                                            kind: IntKind::U8,
                                                            op: Op::Const(0),
                                                        });
                                                        let f = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(f),
                                                            kind: IntKind::U8,
                                                            op: Op::Sub(z8, is_neg),
                                                        });
                                                        f
                                                    } else {
                                                        let z8 = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(z8),
                                                            kind: IntKind::U8,
                                                            op: Op::Const(0),
                                                        });
                                                        z8
                                                    };
                                                    for i in ssize..size {
                                                        insts.push(Inst {
                                                            dst: None,
                                                            kind: IntKind::U8,
                                                            op: Op::Store {
                                                                addr: dst_addr,
                                                                offset: dst_off + i as i16,
                                                                val: fill,
                                                                bits: 8,
                                                            },
                                                        });
                                                    }
                                                }
                                            } else if let Operand::Constant(c) = op {
                                                lowerer.lower_const_bytes(
                                                    &c.const_, dst_addr, dst_off, size, &mut insts,
                                                    span,
                                                )?;
                                            }
                                        }
                                    }
                                }
                                Rvalue::Repeat(op, count) => {
                                    let n = lowerer
                                        .mono(*count)
                                        .try_to_target_usize(lowerer.tcx)
                                        .unwrap_or(0)
                                        as usize;
                                    let op_ty =
                                        lowerer.mono(op.ty(&lowerer.body.local_decls, lowerer.tcx));
                                    match classify_type(lowerer.tcx, op_ty, span)? {
                                        LocalKind::Zst => {}
                                        LocalKind::Scalar(sk) => {
                                            let (val, _) =
                                                lowerer.lower_operand(op, &mut insts, span)?;
                                            let elem_bytes = (sk.bits.div_ceil(8)) as i16;
                                            for i in 0..n.min(16) {
                                                insts.push(Inst {
                                                    dst: None,
                                                    kind: sk,
                                                    op: Op::Store {
                                                        addr: dst_addr,
                                                        offset: dst_off + (i as i16) * elem_bytes,
                                                        val,
                                                        bits: sk.bits,
                                                    },
                                                });
                                            }
                                        }
                                        LocalKind::Stack(esize) => {
                                            if n > 0 && n <= 8 {
                                                let sp = lowerer.lower_stack_operand_ptr(
                                                    op, esize, &mut insts, span,
                                                )?;
                                                for i in 0..n {
                                                    let elem_off =
                                                        dst_off + (i as u16 * esize) as i16;
                                                    let dp = if elem_off == 0 {
                                                        dst_addr
                                                    } else {
                                                        let o = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(o),
                                                            kind: IntKind::U16,
                                                            op: Op::Const(elem_off as u16),
                                                        });
                                                        let p = lowerer.fresh_vreg();
                                                        insts.push(Inst {
                                                            dst: Some(p),
                                                            kind: IntKind::U16,
                                                            op: Op::Add(dst_addr, o),
                                                        });
                                                        p
                                                    };
                                                    insts.push(Inst {
                                                        dst: None,
                                                        kind: IntKind::U16,
                                                        op: Op::MemCopy {
                                                            dst: dp,
                                                            src: sp,
                                                            size: esize,
                                                        },
                                                    });
                                                }
                                            }
                                        }
                                    }
                                }
                                Rvalue::Ref(_, _, src_place) | Rvalue::RawPtr(_, src_place) => {
                                    if src_place.projection.len() == 1
                                        && matches!(src_place.projection[0], ProjectionElem::Deref)
                                        && let Some(&src_slot) =
                                            lowerer.local_stack_slots.get(&src_place.local)
                                    {
                                        let src_p = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(src_p),
                                            kind: IntKind::U16,
                                            op: Op::StackAddr { offset: src_slot },
                                        });
                                        let dst_p = if dst_off == 0 {
                                            dst_addr
                                        } else {
                                            let o = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(o),
                                                kind: IntKind::U16,
                                                op: Op::Const(dst_off as u16),
                                            });
                                            let p = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(p),
                                                kind: IntKind::U16,
                                                op: Op::Add(dst_addr, o),
                                            });
                                            p
                                        };
                                        insts.push(Inst {
                                            dst: None,
                                            kind: IntKind::U16,
                                            op: Op::MemCopy {
                                                dst: dst_p,
                                                src: src_p,
                                                size,
                                            },
                                        });
                                    } else {
                                        let (sa, so) = lowerer
                                            .lower_place_addr(src_place, &mut insts, span)?;
                                        let ptr = if so == 0 {
                                            sa
                                        } else {
                                            let o = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(o),
                                                kind: IntKind::U16,
                                                op: Op::Const(so as u16),
                                            });
                                            let p = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(p),
                                                kind: IntKind::U16,
                                                op: Op::Add(sa, o),
                                            });
                                            p
                                        };
                                        insts.push(Inst {
                                            dst: None,
                                            kind: IntKind::U16,
                                            op: Op::Store {
                                                addr: dst_addr,
                                                offset: dst_off,
                                                val: ptr,
                                                bits: 16,
                                            },
                                        });
                                    }
                                }
                                Rvalue::BinaryOp(binop, pair) => {
                                    let (lhs, rhs) = &**pair;
                                    let lty = lowerer
                                        .mono(lhs.ty(&lowerer.body.local_decls, lowerer.tcx));
                                    let rty = lowerer
                                        .mono(rhs.ty(&lowerer.body.local_decls, lowerer.tcx));
                                    if matches!(binop, BinOp::Cmp) {
                                        if let Some(op_kind) = try_int_kind_of(lowerer.tcx, lty) {
                                            let (lv, _) =
                                                lowerer.lower_operand(lhs, &mut insts, span)?;
                                            let (rv, _) =
                                                lowerer.lower_operand(rhs, &mut insts, span)?;
                                            let is_lt = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(is_lt),
                                                kind: IntKind::BOOL,
                                                op: Op::Cmp {
                                                    cond: CmpCond::Lt,
                                                    signed: op_kind.signed,
                                                    lhs: lv,
                                                    rhs: rv,
                                                },
                                            });
                                            let is_gt = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(is_gt),
                                                kind: IntKind::BOOL,
                                                op: Op::Cmp {
                                                    cond: CmpCond::Lt,
                                                    signed: op_kind.signed,
                                                    lhs: rv,
                                                    rhs: lv,
                                                },
                                            });
                                            let ord = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(ord),
                                                kind: IntKind::I8,
                                                op: Op::Sub(is_gt, is_lt),
                                            });
                                            insts.push(Inst {
                                                dst: None,
                                                kind: IntKind::I8,
                                                op: Op::Store {
                                                    addr: dst_addr,
                                                    offset: dst_off,
                                                    val: ord,
                                                    bits: 8,
                                                },
                                            });
                                        } else {
                                            let tag = wide_type_tag(lty)
                                                .map(|(t, _)| t)
                                                .unwrap_or("wide");
                                            let lsize =
                                                wide_type_tag(lty).map(|(_, s)| s).unwrap_or(2);
                                            let rsize =
                                                wide_type_tag(rty).map(|(_, s)| s).unwrap_or(2);
                                            let lp = lowerer.lower_stack_operand_ptr(
                                                lhs, lsize, &mut insts, span,
                                            )?;
                                            let rp = lowerer.lower_stack_operand_ptr(
                                                rhs, rsize, &mut insts, span,
                                            )?;
                                            let sym_idx =
                                                lowerer.intern_sym(format!("__sm83_cmp_{tag}"));
                                            let ord = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(ord),
                                                kind: IntKind::I8,
                                                op: Op::Call {
                                                    sym_idx,
                                                    args: vec![
                                                        (lp, IntKind::U16),
                                                        (rp, IntKind::U16),
                                                    ],
                                                    has_ret: true,
                                                },
                                            });
                                            insts.push(Inst {
                                                dst: None,
                                                kind: IntKind::I8,
                                                op: Op::Store {
                                                    addr: dst_addr,
                                                    offset: dst_off,
                                                    val: ord,
                                                    bits: 8,
                                                },
                                            });
                                        }
                                    } else if matches!(
                                        binop,
                                        BinOp::AddWithOverflow
                                            | BinOp::SubWithOverflow
                                            | BinOp::MulWithOverflow
                                    ) && let Some(op_kind) =
                                        try_int_kind_of(lowerer.tcx, lty)
                                    {
                                        let (lv, _) =
                                            lowerer.lower_operand(lhs, &mut insts, span)?;
                                        let (rv, _) =
                                            lowerer.lower_operand(rhs, &mut insts, span)?;
                                        let res = lowerer.fresh_vreg();
                                        let ovf = lowerer.fresh_vreg();
                                        if matches!(binop, BinOp::MulWithOverflow) {
                                            lowerer.lower_mul_overflow(
                                                (res, ovf),
                                                (lv, rv),
                                                op_kind,
                                                &mut insts,
                                            );
                                        } else {
                                            let res_op = if matches!(binop, BinOp::AddWithOverflow)
                                            {
                                                Op::Add(lv, rv)
                                            } else {
                                                Op::Sub(lv, rv)
                                            };
                                            insts.push(Inst {
                                                dst: Some(res),
                                                kind: op_kind,
                                                op: res_op,
                                            });
                                            let ovf_op = if matches!(binop, BinOp::AddWithOverflow)
                                            {
                                                Op::Cmp {
                                                    cond: CmpCond::Lt,
                                                    signed: op_kind.signed,
                                                    lhs: res,
                                                    rhs: lv,
                                                }
                                            } else {
                                                Op::Cmp {
                                                    cond: CmpCond::Lt,
                                                    signed: op_kind.signed,
                                                    lhs: lv,
                                                    rhs: rv,
                                                }
                                            };
                                            insts.push(Inst {
                                                dst: Some(ovf),
                                                kind: IntKind::BOOL,
                                                op: ovf_op,
                                            });
                                        }
                                        let (f0_off, f1_off) = lowerer
                                            .tcx
                                            .layout_of(
                                                TypingEnv::fully_monomorphized()
                                                    .as_query_input(place_ty),
                                            )
                                            .map(|l| {
                                                (
                                                    l.fields.offset(0).bytes() as i16,
                                                    l.fields.offset(1).bytes() as i16,
                                                )
                                            })
                                            .unwrap_or((0, i16::from(op_kind.bits / 8)));
                                        insts.push(Inst {
                                            dst: None,
                                            kind: op_kind,
                                            op: Op::Store {
                                                addr: dst_addr,
                                                offset: dst_off + f0_off,
                                                val: res,
                                                bits: op_kind.bits,
                                            },
                                        });
                                        insts.push(Inst {
                                            dst: None,
                                            kind: IntKind::BOOL,
                                            op: Op::Store {
                                                addr: dst_addr,
                                                offset: dst_off + f1_off,
                                                val: ovf,
                                                bits: 8,
                                            },
                                        });
                                    } else {
                                        let tag = wide_type_tag(place_ty)
                                            .or_else(|| wide_type_tag(lty))
                                            .map(|(t, _)| t)
                                            .unwrap_or("wide");
                                        let lsize = wide_type_tag(lty).map(|(_, s)| s).unwrap_or(2);
                                        let rsize = wide_type_tag(rty).map(|(_, s)| s).unwrap_or(2);
                                        let lp = lowerer.lower_stack_operand_ptr(
                                            lhs, lsize, &mut insts, span,
                                        )?;
                                        let rp = lowerer.lower_stack_operand_ptr(
                                            rhs, rsize, &mut insts, span,
                                        )?;
                                        let dst_p = if dst_off == 0 {
                                            dst_addr
                                        } else {
                                            let o = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(o),
                                                kind: IntKind::U16,
                                                op: Op::Const(dst_off as u16),
                                            });
                                            let p = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(p),
                                                kind: IntKind::U16,
                                                op: Op::Add(dst_addr, o),
                                            });
                                            p
                                        };
                                        let op_name = match binop {
                                            BinOp::Add | BinOp::AddUnchecked => "add",
                                            BinOp::Sub | BinOp::SubUnchecked => "sub",
                                            BinOp::Mul | BinOp::MulUnchecked => "mul",
                                            BinOp::Div => "div",
                                            BinOp::Rem => "rem",
                                            BinOp::BitAnd => "and",
                                            BinOp::BitOr => "or",
                                            BinOp::BitXor => "xor",
                                            BinOp::Shl | BinOp::ShlUnchecked => "shl",
                                            BinOp::Shr | BinOp::ShrUnchecked => "shr",
                                            BinOp::AddWithOverflow => "add_ovf",
                                            BinOp::SubWithOverflow => "sub_ovf",
                                            BinOp::MulWithOverflow => "mul_ovf",
                                            _ => "binop",
                                        };
                                        let sym_idx =
                                            lowerer.intern_sym(format!("__sm83_{op_name}_{tag}"));
                                        insts.push(Inst {
                                            dst: None,
                                            kind: IntKind::U16,
                                            op: Op::Call {
                                                sym_idx,
                                                args: vec![
                                                    (dst_p, IntKind::U16),
                                                    (lp, IntKind::U16),
                                                    (rp, IntKind::U16),
                                                ],
                                                has_ret: false,
                                            },
                                        });
                                    }
                                }
                                Rvalue::UnaryOp(unop, op) => {
                                    let op_ty =
                                        lowerer.mono(op.ty(&lowerer.body.local_decls, lowerer.tcx));
                                    let tag = wide_type_tag(place_ty)
                                        .or_else(|| wide_type_tag(op_ty))
                                        .map(|(t, _)| t)
                                        .unwrap_or("wide");
                                    let osize =
                                        wide_type_tag(op_ty).map(|(_, s)| s).unwrap_or(size);
                                    let sp = lowerer
                                        .lower_stack_operand_ptr(op, osize, &mut insts, span)?;
                                    let dst_p = if dst_off == 0 {
                                        dst_addr
                                    } else {
                                        let o = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(o),
                                            kind: IntKind::U16,
                                            op: Op::Const(dst_off as u16),
                                        });
                                        let p = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(p),
                                            kind: IntKind::U16,
                                            op: Op::Add(dst_addr, o),
                                        });
                                        p
                                    };
                                    let op_name = match unop {
                                        UnOp::Neg => "neg",
                                        UnOp::Not => "not",
                                        _ => "unop",
                                    };
                                    let sym_idx =
                                        lowerer.intern_sym(format!("__sm83_{op_name}_{tag}"));
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::Call {
                                            sym_idx,
                                            args: vec![(dst_p, IntKind::U16), (sp, IntKind::U16)],
                                            has_ret: false,
                                        },
                                    });
                                }
                                other => {
                                    let kind = match other {
                                        Rvalue::Use(..) => "StackUse",
                                        Rvalue::Repeat(_, _) => "StackRepeat",
                                        Rvalue::Ref(_, _, _) => "StackRef",
                                        Rvalue::RawPtr(_, _) => "StackRawPtr",
                                        Rvalue::BinaryOp(_, _) => "StackBinaryOp",
                                        Rvalue::UnaryOp(_, _) => "StackUnaryOp",
                                        Rvalue::Discriminant(_) => "StackDiscriminant",
                                        Rvalue::ThreadLocalRef(_) => "StackThreadLocalRef",
                                        Rvalue::WrapUnsafeBinder(_, _) => "StackWrapUnsafeBinder",
                                        _ => "StackOther",
                                    };
                                    return Err(CodegenError::UnsupportedRvalue { span, kind });
                                }
                            }
                        }
                    }
                }
                StatementKind::SetDiscriminant {
                    place,
                    variant_index,
                } => {
                    let place_ty = lowerer.mono(place.ty(body, tcx).ty);
                    if let Ok(LocalKind::Stack(_)) = classify_type(tcx, place_ty, span)
                        && let Ok(layout) =
                            tcx.layout_of(TypingEnv::fully_monomorphized().as_query_input(place_ty))
                        && let rustc_abi::Variants::Multiple {
                            tag_encoding,
                            tag_field,
                            tag,
                            ..
                        } = &layout.variants
                    {
                        let tag_bytes = tag.size(&tcx).bytes() as usize;
                        let tag_val_opt = match tag_encoding {
                            rustc_abi::TagEncoding::Direct => Some(
                                place_ty
                                    .discriminant_for_variant(tcx, *variant_index)
                                    .map(|d| d.val)
                                    .unwrap_or(u128::from(variant_index.as_u32())),
                            ),
                            rustc_abi::TagEncoding::Niche {
                                untagged_variant,
                                niche_variants,
                                niche_start,
                            } => {
                                if *variant_index == *untagged_variant {
                                    None
                                } else {
                                    let rel =
                                        variant_index.as_u32() - niche_variants.start.as_u32();
                                    Some(niche_start.wrapping_add(u128::from(rel)))
                                }
                            }
                        };
                        if let Some(tag_val) = tag_val_opt {
                            let (addr, off) = lowerer.lower_place_addr(place, &mut insts, span)?;
                            let tag_off =
                                off + layout.fields.offset(tag_field.as_usize()).bytes() as i16;
                            if tag_bytes <= 2 {
                                let tag_bits = (tag_bytes * 8).clamp(8, 16) as u8;
                                let tag_kind = if tag_bits <= 8 {
                                    IntKind::U8
                                } else {
                                    IntKind::U16
                                };
                                let tv = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(tv),
                                    kind: tag_kind,
                                    op: Op::Const(tag_val as u16),
                                });
                                insts.push(Inst {
                                    dst: None,
                                    kind: tag_kind,
                                    op: Op::Store {
                                        addr,
                                        offset: tag_off,
                                        val: tv,
                                        bits: tag_bits,
                                    },
                                });
                            } else {
                                for byte_idx in (0..tag_bytes).step_by(2) {
                                    let (kind, bits, imm) = if byte_idx + 1 < tag_bytes {
                                        (
                                            IntKind::U16,
                                            16u8,
                                            ((tag_val >> (byte_idx * 8)) & 0xffff) as u16,
                                        )
                                    } else {
                                        (
                                            IntKind::U8,
                                            8u8,
                                            ((tag_val >> (byte_idx * 8)) & 0xff) as u16,
                                        )
                                    };
                                    let tv = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(tv),
                                        kind,
                                        op: Op::Const(imm),
                                    });
                                    insts.push(Inst {
                                        dst: None,
                                        kind,
                                        op: Op::Store {
                                            addr,
                                            offset: tag_off + byte_idx as i16,
                                            val: tv,
                                            bits,
                                        },
                                    });
                                }
                            }
                        }
                    }
                }
                StatementKind::StorageLive(_)
                | StatementKind::StorageDead(_)
                | StatementKind::FakeRead(_)
                | StatementKind::AscribeUserType(_, _)
                | StatementKind::Coverage(_)
                | StatementKind::ConstEvalCounter
                | StatementKind::PlaceMention(_)
                | StatementKind::BackwardIncompatibleDropHint { .. }
                | StatementKind::Nop => {}
                StatementKind::Intrinsic(intr) => match &**intr {
                    NonDivergingIntrinsic::Assume(_) => {}
                    NonDivergingIntrinsic::CopyNonOverlapping(cno) => {
                        let (src, _) = lowerer.lower_operand(&cno.src, &mut insts, span)?;
                        let (dst, _) = lowerer.lower_operand(&cno.dst, &mut insts, span)?;
                        let (count, _) = lowerer.lower_operand(&cno.count, &mut insts, span)?;
                        let src_ty = lowerer.mono(cno.src.ty(body, tcx));
                        let elem_sz = match src_ty.kind() {
                            TyKind::RawPtr(pointee, _) => tcx
                                .layout_of(
                                    TypingEnv::fully_monomorphized().as_query_input(*pointee),
                                )
                                .map(|l| l.size.bytes() as u16)
                                .unwrap_or(1),
                            _ => 1,
                        };
                        let byte_len = if elem_sz == 1 {
                            count
                        } else {
                            let sz = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(sz),
                                kind: IntKind::U16,
                                op: Op::Const(elem_sz),
                            });
                            let mul_sym = lowerer.intern_sym("__gbc_mul16".to_string());
                            let prod = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(prod),
                                kind: IntKind::U16,
                                op: Op::Call {
                                    sym_idx: mul_sym,
                                    args: vec![(count, IntKind::U16), (sz, IntKind::U16)],
                                    has_ret: true,
                                },
                            });
                            prod
                        };
                        let sym_idx = lowerer.intern_sym("memcpy".to_string());
                        insts.push(Inst {
                            dst: None,
                            kind: IntKind::U16,
                            op: Op::Call {
                                sym_idx,
                                args: vec![
                                    (dst, IntKind::U16),
                                    (src, IntKind::U16),
                                    (byte_len, IntKind::U16),
                                ],
                                has_ret: false,
                            },
                        });
                    }
                },
            }
        }

        let term_data = data.terminator();
        let span = term_data.source_info.span;
        let term = match &term_data.kind {
            TerminatorKind::Return => {
                let ret = if let Some((sret_ptr, size)) = lowerer.sret {
                    if let Some(&slot_off) = lowerer
                        .local_stack_slots
                        .get(&rustc_middle::mir::RETURN_PLACE)
                    {
                        let src_addr = lowerer.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(src_addr),
                            kind: IntKind::U16,
                            op: Op::StackAddr { offset: slot_off },
                        });
                        insts.push(Inst {
                            dst: None,
                            kind: IntKind::U16,
                            op: Op::MemCopy {
                                dst: sret_ptr,
                                src: src_addr,
                                size,
                            },
                        });
                    }
                    None
                } else if let Some(&slot_off) = lowerer
                    .local_stack_slots
                    .get(&rustc_middle::mir::RETURN_PLACE)
                {
                    let src_addr = lowerer.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(src_addr),
                        kind: IntKind::U16,
                        op: Op::StackAddr { offset: slot_off },
                    });
                    let val = lowerer.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(val),
                        kind: ret_kind.unwrap_or(IntKind::U8),
                        op: Op::Load {
                            addr: src_addr,
                            offset: 0,
                        },
                    });
                    Some(val)
                } else {
                    match lowerer.locals.get(&rustc_middle::mir::RETURN_PLACE) {
                        Some(&(Some(v), _)) => Some(v),
                        _ => None,
                    }
                };
                Terminator::Return { ret }
            }
            TerminatorKind::Goto { target, .. } => Terminator::Goto {
                target: lowerer.block_id(*target),
                args: Vec::new(),
            },
            TerminatorKind::SwitchInt { discr, targets } => {
                let discr_ty = lowerer.mono(discr.ty(&lowerer.body.local_decls, lowerer.tcx));
                let (cond, cond_kind) = match classify_type(lowerer.tcx, discr_ty, span)? {
                    LocalKind::Stack(size) => {
                        let ptr = lowerer.lower_stack_operand_ptr(discr, size, &mut insts, span)?;
                        let v = lowerer.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(v),
                            kind: IntKind::U16,
                            op: Op::Load {
                                addr: ptr,
                                offset: 0,
                            },
                        });
                        (v, IntKind::U16)
                    }
                    _ => lowerer.lower_operand(discr, &mut insts, span)?,
                };
                let mut iter = targets.iter().collect::<Vec<_>>();
                let otherwise = lowerer.block_id(targets.otherwise());
                if iter.is_empty() {
                    Terminator::Goto {
                        target: otherwise,
                        args: Vec::new(),
                    }
                } else if iter.len() == 1 {
                    let (val, branch_target) = iter[0];
                    if val == 0 {
                        Terminator::Branch {
                            cond,
                            then_bb: otherwise,
                            then_args: Vec::new(),
                            else_bb: lowerer.block_id(branch_target),
                            else_args: Vec::new(),
                        }
                    } else if val == 1 && discr_ty.is_bool() {
                        Terminator::Branch {
                            cond,
                            then_bb: lowerer.block_id(branch_target),
                            then_args: Vec::new(),
                            else_bb: otherwise,
                            else_args: Vec::new(),
                        }
                    } else {
                        let cmp_c = lowerer.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(cmp_c),
                            kind: cond_kind,
                            op: Op::Const(val as u16),
                        });
                        let eq = lowerer.fresh_vreg();
                        insts.push(Inst {
                            dst: Some(eq),
                            kind: IntKind::BOOL,
                            op: Op::Cmp {
                                cond: CmpCond::Eq,
                                signed: false,
                                lhs: cond,
                                rhs: cmp_c,
                            },
                        });
                        Terminator::Branch {
                            cond: eq,
                            then_bb: lowerer.block_id(branch_target),
                            then_args: Vec::new(),
                            else_bb: otherwise,
                            else_args: Vec::new(),
                        }
                    }
                } else {
                    // Multi-way SwitchInt: chain synthetic compare-and-branch blocks.
                    let (first_val, first_target) = iter.remove(0);
                    let first_bb = lowerer.block_id(first_target);
                    let mut next_fallthrough =
                        BlockId(lowerer.bb_map.len() as u32 + lowerer.blocks.len() as u32 + 1000);
                    let mut extra_blocks = Vec::new();
                    let first_cmp_c = lowerer.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(first_cmp_c),
                        kind: cond_kind,
                        op: Op::Const(first_val as u16),
                    });
                    let first_eq = lowerer.fresh_vreg();
                    insts.push(Inst {
                        dst: Some(first_eq),
                        kind: IntKind::BOOL,
                        op: Op::Cmp {
                            cond: CmpCond::Eq,
                            signed: false,
                            lhs: cond,
                            rhs: first_cmp_c,
                        },
                    });
                    let root_term = Terminator::Branch {
                        cond: first_eq,
                        then_bb: first_bb,
                        then_args: Vec::new(),
                        else_bb: next_fallthrough,
                        else_args: Vec::new(),
                    };
                    for (idx, (val, tgt)) in iter.iter().enumerate() {
                        let cur_id = next_fallthrough;
                        let is_last = idx + 1 == iter.len();
                        let else_bb = if is_last {
                            otherwise
                        } else {
                            next_fallthrough = BlockId(cur_id.0 + 1);
                            next_fallthrough
                        };
                        let mut b_insts = Vec::new();
                        let c = lowerer.fresh_vreg();
                        b_insts.push(Inst {
                            dst: Some(c),
                            kind: cond_kind,
                            op: Op::Const(*val as u16),
                        });
                        let eq = lowerer.fresh_vreg();
                        b_insts.push(Inst {
                            dst: Some(eq),
                            kind: IntKind::BOOL,
                            op: Op::Cmp {
                                cond: CmpCond::Eq,
                                signed: false,
                                lhs: cond,
                                rhs: c,
                            },
                        });
                        extra_blocks.push(Block {
                            id: cur_id,
                            params: Vec::new(),
                            insts: b_insts,
                            term: Terminator::Branch {
                                cond: eq,
                                then_bb: lowerer.block_id(*tgt),
                                then_args: Vec::new(),
                                else_bb,
                                else_args: Vec::new(),
                            },
                        });
                    }
                    lowerer.blocks.extend(extra_blocks);
                    root_term
                }
            }
            TerminatorKind::Call {
                func,
                args,
                destination,
                target,
                ..
            } => {
                let callee_ty = lowerer.mono(func.ty(body, tcx));
                let mut fn_ptr_vreg = None;
                let mut intrinsic_name = None;
                let mut virtual_receiver_data = None;
                let mut handled_intrinsic = false;
                let sym_opt = match callee_ty.kind() {
                    TyKind::FnDef(def_id, substs) => {
                        let inst = Instance::try_resolve(
                            tcx,
                            rustc_middle::ty::TypingEnv::fully_monomorphized(),
                            *def_id,
                            substs.skip_binder(),
                        )
                        .ok()
                        .flatten()
                        .ok_or(CodegenError::UnsupportedTerminator { span, kind: "Call" })?;
                        match inst.def {
                            rustc_middle::ty::InstanceKind::Intrinsic(intr_id) => {
                                intrinsic_name = Some(tcx.item_name(intr_id).as_str().to_string());
                                Some(format!("__rust_{}", tcx.symbol_name(inst).name))
                            }
                            rustc_middle::ty::InstanceKind::Virtual(_, vtable_idx)
                                if !args.is_empty() =>
                            {
                                let recv_ty = lowerer.mono(args[0].node.ty(body, tcx));
                                let recv_size = match classify_type(tcx, recv_ty, span)? {
                                    LocalKind::Stack(s) => s,
                                    _ => 4,
                                };
                                let fat_ptr = lowerer.lower_stack_operand_ptr(
                                    &args[0].node,
                                    recv_size,
                                    &mut insts,
                                    span,
                                )?;
                                let data_ptr = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(data_ptr),
                                    kind: IntKind::U16,
                                    op: Op::Load {
                                        addr: fat_ptr,
                                        offset: 0,
                                    },
                                });
                                let vtable_ptr = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(vtable_ptr),
                                    kind: IntKind::U16,
                                    op: Op::Load {
                                        addr: fat_ptr,
                                        offset: 2,
                                    },
                                });
                                let fp = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(fp),
                                    kind: IntKind::U16,
                                    op: Op::Load {
                                        addr: vtable_ptr,
                                        offset: (vtable_idx * 2) as i16,
                                    },
                                });
                                fn_ptr_vreg = Some(fp);
                                virtual_receiver_data = Some(data_ptr);
                                None
                            }
                            _ => Some(format!("__rust_{}", tcx.symbol_name(inst).name)),
                        }
                    }
                    _ => {
                        let (fp, _) = lowerer.lower_operand(func, &mut insts, span)?;
                        fn_ptr_vreg = Some(fp);
                        None
                    }
                };
                if let Some(ref iname) = intrinsic_name {
                    match iname.as_str() {
                        "volatile_load" if args.len() == 1 => {
                            let (addr, _) =
                                lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                            let dest_ty = lowerer.mono(destination.ty(body, tcx).ty);
                            match classify_type(tcx, dest_ty, span)? {
                                LocalKind::Zst => {}
                                LocalKind::Scalar(dest_kind) => {
                                    let dst =
                                        lowerer.target_vreg_for_local(destination.local, dest_kind);
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind: dest_kind,
                                        op: Op::Load { addr, offset: 0 },
                                    });
                                    lowerer.finish_store_local(
                                        destination.local,
                                        dst,
                                        dest_kind,
                                        &mut insts,
                                    );
                                }
                                LocalKind::Stack(size) => {
                                    let slot =
                                        lowerer.alloc_local_stack(destination.local, span)?;
                                    let dst_ptr = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(dst_ptr),
                                        kind: IntKind::U16,
                                        op: Op::StackAddr { offset: slot },
                                    });
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::MemCopy {
                                            dst: dst_ptr,
                                            src: addr,
                                            size,
                                        },
                                    });
                                }
                            }
                            handled_intrinsic = true;
                        }
                        "volatile_store" if args.len() == 2 => {
                            let (addr, _) =
                                lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                            let val_ty = lowerer.mono(args[1].node.ty(body, tcx));
                            match classify_type(tcx, val_ty, span)? {
                                LocalKind::Zst => {}
                                LocalKind::Scalar(val_kind) => {
                                    let (val, _) =
                                        lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                                    insts.push(Inst {
                                        dst: None,
                                        kind: val_kind,
                                        op: Op::Store {
                                            addr,
                                            offset: 0,
                                            val,
                                            bits: val_kind.bits,
                                        },
                                    });
                                }
                                LocalKind::Stack(size) => {
                                    let src_ptr = lowerer.lower_stack_operand_ptr(
                                        &args[1].node,
                                        size,
                                        &mut insts,
                                        span,
                                    )?;
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::MemCopy {
                                            dst: addr,
                                            src: src_ptr,
                                            size,
                                        },
                                    });
                                }
                            }
                            handled_intrinsic = true;
                        }
                        "abort_immediate" => {
                            let sym_idx = lowerer.intern_sym("__sm83_abort".to_string());
                            insts.push(Inst {
                                dst: None,
                                kind: IntKind::U8,
                                op: Op::Call {
                                    sym_idx,
                                    args: Vec::new(),
                                    has_ret: false,
                                },
                            });
                            handled_intrinsic = true;
                        }
                        "assert_inhabited"
                        | "assert_zero_valid"
                        | "assert_mem_uninitialized_valid" => {
                            handled_intrinsic = true;
                        }
                        "is_val_statically_known" => {
                            let dst =
                                lowerer.target_vreg_for_local(destination.local, IntKind::BOOL);
                            insts.push(Inst {
                                dst: Some(dst),
                                kind: IntKind::BOOL,
                                op: Op::Const(0),
                            });
                            lowerer.finish_store_local(
                                destination.local,
                                dst,
                                IntKind::BOOL,
                                &mut insts,
                            );
                            handled_intrinsic = true;
                        }
                        "black_box" if args.len() == 1 => {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            match classify_type(tcx, arg_ty, span)? {
                                LocalKind::Zst => {}
                                LocalKind::Scalar(kind) => {
                                    let (val, _) =
                                        lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                    let dst =
                                        lowerer.target_vreg_for_local(destination.local, kind);
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind,
                                        op: Op::Copy(val),
                                    });
                                    lowerer.finish_store_local(
                                        destination.local,
                                        dst,
                                        kind,
                                        &mut insts,
                                    );
                                }
                                LocalKind::Stack(size) => {
                                    let src_ptr = lowerer.lower_stack_operand_ptr(
                                        &args[0].node,
                                        size,
                                        &mut insts,
                                        span,
                                    )?;
                                    let slot =
                                        lowerer.alloc_local_stack(destination.local, span)?;
                                    let dst_ptr = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(dst_ptr),
                                        kind: IntKind::U16,
                                        op: Op::StackAddr { offset: slot },
                                    });
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::MemCopy {
                                            dst: dst_ptr,
                                            src: src_ptr,
                                            size,
                                        },
                                    });
                                }
                            }
                            handled_intrinsic = true;
                        }
                        "exact_div" if args.len() == 2 => {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            if let Some(kind) = try_int_kind_of(tcx, arg_ty) {
                                let (lhs, _) =
                                    lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                let (rhs, _) =
                                    lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                                let dst = lowerer.target_vreg_for_local(destination.local, kind);
                                let sym = match (kind.bits <= 8, kind.signed) {
                                    (true, false) => "__gbc_udiv8",
                                    (true, true) => "__gbc_sdiv8",
                                    (false, false) => "__gbc_udiv16",
                                    (false, true) => "__gbc_sdiv16",
                                };
                                let sym_idx = lowerer.intern_sym(sym.to_string());
                                insts.push(Inst {
                                    dst: Some(dst),
                                    kind,
                                    op: Op::Call {
                                        sym_idx,
                                        args: vec![(lhs, kind), (rhs, kind)],
                                        has_ret: true,
                                    },
                                });
                                lowerer.finish_store_local(
                                    destination.local,
                                    dst,
                                    kind,
                                    &mut insts,
                                );
                                handled_intrinsic = true;
                            }
                        }
                        "cttz" | "cttz_nonzero" | "ctlz" | "ctlz_nonzero" | "ctpop"
                        | "bitreverse"
                            if args.len() == 1 =>
                        {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            if let Some(kind) = try_int_kind_of(tcx, arg_ty) {
                                let (val, _) =
                                    lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                let op = match iname.as_str() {
                                    "cttz" | "cttz_nonzero" => "ctz",
                                    "ctlz" | "ctlz_nonzero" => "clz",
                                    "ctpop" => "popcnt",
                                    _ => "bitrev",
                                };
                                let sym_idx =
                                    lowerer.intern_sym(format!("__gbc_{op}{}", kind.bits));
                                let result = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(result),
                                    kind,
                                    op: Op::Call {
                                        sym_idx,
                                        args: vec![(val, kind)],
                                        has_ret: true,
                                    },
                                });
                                let dest_ty = lowerer.mono(destination.ty(body, tcx).ty);
                                if let Some(dest_kind) = try_int_kind_of(tcx, dest_ty) {
                                    let dst =
                                        lowerer.target_vreg_for_local(destination.local, dest_kind);
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind: dest_kind,
                                        op: Op::Copy(result),
                                    });
                                    lowerer.finish_store_local(
                                        destination.local,
                                        dst,
                                        dest_kind,
                                        &mut insts,
                                    );
                                } else {
                                    lowerer.store_count_u32(
                                        destination,
                                        result,
                                        kind,
                                        &mut insts,
                                        span,
                                    )?;
                                }
                                handled_intrinsic = true;
                            } else if let Some((_, 4)) = wide_type_tag(arg_ty) {
                                let src_ptr = lowerer.lower_stack_operand_ptr(
                                    &args[0].node,
                                    4,
                                    &mut insts,
                                    span,
                                )?;
                                if iname == "bitreverse" {
                                    let (dst_ptr, dst_off) =
                                        lowerer.lower_place_addr(destination, &mut insts, span)?;
                                    let dst_addr = if dst_off == 0 {
                                        dst_ptr
                                    } else {
                                        let o = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(o),
                                            kind: IntKind::U16,
                                            op: Op::Const(dst_off as u16),
                                        });
                                        let p = lowerer.fresh_vreg();
                                        insts.push(Inst {
                                            dst: Some(p),
                                            kind: IntKind::U16,
                                            op: Op::Add(dst_ptr, o),
                                        });
                                        p
                                    };
                                    let sym_idx =
                                        lowerer.intern_sym("__sm83_bitrev_u32".to_string());
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::Call {
                                            sym_idx,
                                            args: vec![
                                                (dst_addr, IntKind::U16),
                                                (src_ptr, IntKind::U16),
                                            ],
                                            has_ret: false,
                                        },
                                    });
                                } else {
                                    let low = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(low),
                                        kind: IntKind::U16,
                                        op: Op::Load {
                                            addr: src_ptr,
                                            offset: 0,
                                        },
                                    });
                                    let high = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(high),
                                        kind: IntKind::U16,
                                        op: Op::Load {
                                            addr: src_ptr,
                                            offset: 2,
                                        },
                                    });
                                    let op = match iname.as_str() {
                                        "cttz" | "cttz_nonzero" => "ctz",
                                        "ctlz" | "ctlz_nonzero" => "clz",
                                        _ => "popcnt",
                                    };
                                    let sym_idx = lowerer.intern_sym(format!("__gbc_{op}32"));
                                    let result = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(result),
                                        kind: IntKind::U16,
                                        op: Op::Call {
                                            sym_idx,
                                            args: vec![(low, IntKind::U16), (high, IntKind::U16)],
                                            has_ret: true,
                                        },
                                    });
                                    let dest_ty = lowerer.mono(destination.ty(body, tcx).ty);
                                    if let Some(dest_kind) = try_int_kind_of(tcx, dest_ty) {
                                        let dst = lowerer
                                            .target_vreg_for_local(destination.local, dest_kind);
                                        insts.push(Inst {
                                            dst: Some(dst),
                                            kind: dest_kind,
                                            op: Op::Copy(result),
                                        });
                                        lowerer.finish_store_local(
                                            destination.local,
                                            dst,
                                            dest_kind,
                                            &mut insts,
                                        );
                                    } else {
                                        lowerer.store_count_u32(
                                            destination,
                                            result,
                                            IntKind::U16,
                                            &mut insts,
                                            span,
                                        )?;
                                    }
                                }
                                handled_intrinsic = true;
                            }
                        }
                        "write_bytes" if args.len() == 3 => {
                            let (dst, _) =
                                lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                            let (val, _) =
                                lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                            let (count, _) =
                                lowerer.lower_operand(&args[2].node, &mut insts, span)?;
                            let ptr_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            let elem_size = match ptr_ty.kind() {
                                TyKind::RawPtr(pointee, _) => tcx
                                    .layout_of(
                                        TypingEnv::fully_monomorphized().as_query_input(*pointee),
                                    )
                                    .map(|l| l.size.bytes() as u16)
                                    .unwrap_or(1),
                                _ => 1,
                            };
                            let byte_count = if elem_size == 0 {
                                let z = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(z),
                                    kind: IntKind::U16,
                                    op: Op::Const(0),
                                });
                                z
                            } else if elem_size > 1 {
                                let sz = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(sz),
                                    kind: IntKind::U16,
                                    op: Op::Const(elem_size),
                                });
                                let mul_sym = lowerer.intern_sym("__gbc_mul16".to_string());
                                let bytes = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(bytes),
                                    kind: IntKind::U16,
                                    op: Op::Call {
                                        sym_idx: mul_sym,
                                        args: vec![(count, IntKind::U16), (sz, IntKind::U16)],
                                        has_ret: true,
                                    },
                                });
                                bytes
                            } else {
                                count
                            };
                            let sym_idx = lowerer.intern_sym("__gbc_memset".to_string());
                            let fill = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(fill),
                                kind: IntKind::U16,
                                op: Op::ZExt(val),
                            });
                            insts.push(Inst {
                                dst: None,
                                kind: IntKind::U16,
                                op: Op::Call {
                                    sym_idx,
                                    args: vec![
                                        (dst, IntKind::U16),
                                        (fill, IntKind::U16),
                                        (byte_count, IntKind::U16),
                                    ],
                                    has_ret: false,
                                },
                            });
                            handled_intrinsic = true;
                        }
                        "ptr_offset_from_unsigned" if args.len() == 2 => {
                            let (lhs, _) =
                                lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                            let (rhs, _) =
                                lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                            let ptr_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            let elem_size = match ptr_ty.kind() {
                                TyKind::RawPtr(pointee, _) => tcx
                                    .layout_of(
                                        TypingEnv::fully_monomorphized().as_query_input(*pointee),
                                    )
                                    .map(|l| (l.size.bytes() as u16).max(1))
                                    .unwrap_or(1),
                                _ => 1,
                            };
                            let diff = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(diff),
                                kind: IntKind::U16,
                                op: Op::Sub(lhs, rhs),
                            });
                            let res = if elem_size > 1 {
                                let sz = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(sz),
                                    kind: IntKind::U16,
                                    op: Op::Const(elem_size),
                                });
                                let sym_idx = lowerer.intern_sym("__gbc_udiv16".to_string());
                                let q = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(q),
                                    kind: IntKind::U16,
                                    op: Op::Call {
                                        sym_idx,
                                        args: vec![(diff, IntKind::U16), (sz, IntKind::U16)],
                                        has_ret: true,
                                    },
                                });
                                q
                            } else {
                                diff
                            };
                            let dst =
                                lowerer.target_vreg_for_local(destination.local, IntKind::U16);
                            insts.push(Inst {
                                dst: Some(dst),
                                kind: IntKind::U16,
                                op: Op::Copy(res),
                            });
                            lowerer.finish_store_local(
                                destination.local,
                                dst,
                                IntKind::U16,
                                &mut insts,
                            );
                            handled_intrinsic = true;
                        }
                        "saturating_add" | "saturating_sub" if args.len() == 2 => {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            if let Some(kind) = try_int_kind_of(tcx, arg_ty)
                                && !kind.signed
                            {
                                let (lhs, _) =
                                    lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                let (rhs, _) =
                                    lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                                let helper = match (iname.as_str(), kind.bits <= 8) {
                                    ("saturating_add", true) => "__sm83_usat_add8",
                                    ("saturating_add", false) => "__sm83_usat_add16",
                                    (_, true) => "__sm83_usat_sub8",
                                    (_, false) => "__sm83_usat_sub16",
                                };
                                let sym_idx = lowerer.intern_sym(helper.to_string());
                                let dst = lowerer.target_vreg_for_local(destination.local, kind);
                                insts.push(Inst {
                                    dst: Some(dst),
                                    kind,
                                    op: Op::Call {
                                        sym_idx,
                                        args: vec![(lhs, kind), (rhs, kind)],
                                        has_ret: true,
                                    },
                                });
                                lowerer.finish_store_local(
                                    destination.local,
                                    dst,
                                    kind,
                                    &mut insts,
                                );
                                handled_intrinsic = true;
                            }
                        }
                        "compare_bytes" if args.len() == 3 => {
                            let (lhs, _) =
                                lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                            let (rhs, _) =
                                lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                            let (len, _) =
                                lowerer.lower_operand(&args[2].node, &mut insts, span)?;
                            let sym_idx = lowerer.intern_sym("__rust_memcmp".to_string());
                            let res16 = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(res16),
                                kind: IntKind::I16,
                                op: Op::Call {
                                    sym_idx,
                                    args: vec![
                                        (lhs, IntKind::U16),
                                        (rhs, IntKind::U16),
                                        (len, IntKind::U16),
                                    ],
                                    has_ret: true,
                                },
                            });
                            let dest_ty = lowerer.mono(destination.ty(body, tcx).ty);
                            if let Some(dest_kind) = try_int_kind_of(tcx, dest_ty) {
                                let dst =
                                    lowerer.target_vreg_for_local(destination.local, dest_kind);
                                insts.push(Inst {
                                    dst: Some(dst),
                                    kind: dest_kind,
                                    op: Op::Copy(res16),
                                });
                                lowerer.finish_store_local(
                                    destination.local,
                                    dst,
                                    dest_kind,
                                    &mut insts,
                                );
                            } else {
                                let (addr, offset) =
                                    lowerer.lower_place_addr(destination, &mut insts, span)?;
                                let zero = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(zero),
                                    kind: IntKind::I16,
                                    op: Op::Const(0),
                                });
                                let is_neg = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(is_neg),
                                    kind: IntKind::BOOL,
                                    op: Op::Cmp {
                                        cond: CmpCond::Lt,
                                        signed: true,
                                        lhs: res16,
                                        rhs: zero,
                                    },
                                });
                                let neg_ext = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(neg_ext),
                                    kind: IntKind::I16,
                                    op: Op::ZExt(is_neg),
                                });
                                let hi = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(hi),
                                    kind: IntKind::I16,
                                    op: Op::Neg(neg_ext),
                                });
                                for (off, val) in [(offset, res16), (offset + 2, hi)] {
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U16,
                                        op: Op::Store {
                                            addr,
                                            offset: off,
                                            val,
                                            bits: 16,
                                        },
                                    });
                                }
                            }
                            handled_intrinsic = true;
                        }
                        "raw_eq" if args.len() == 2 => {
                            let ptr_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            let elem_size = match ptr_ty.kind() {
                                TyKind::RawPtr(pointee, _) | TyKind::Ref(_, pointee, _) => tcx
                                    .layout_of(
                                        TypingEnv::fully_monomorphized().as_query_input(*pointee),
                                    )
                                    .ok()
                                    .map(|l| l.size.bytes() as u16),
                                _ => None,
                            };
                            if let Some(size) = elem_size {
                                let dst =
                                    lowerer.target_vreg_for_local(destination.local, IntKind::BOOL);
                                if size == 0 {
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind: IntKind::BOOL,
                                        op: Op::Const(1),
                                    });
                                } else {
                                    let (lhs, _) =
                                        lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                    let (rhs, _) =
                                        lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                                    let len = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(len),
                                        kind: IntKind::U16,
                                        op: Op::Const(size),
                                    });
                                    let sym_idx = lowerer.intern_sym("__rust_memcmp".to_string());
                                    let cmp_res = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(cmp_res),
                                        kind: IntKind::U16,
                                        op: Op::Call {
                                            sym_idx,
                                            args: vec![
                                                (lhs, IntKind::U16),
                                                (rhs, IntKind::U16),
                                                (len, IntKind::U16),
                                            ],
                                            has_ret: true,
                                        },
                                    });
                                    let zero = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(zero),
                                        kind: IntKind::U16,
                                        op: Op::Const(0),
                                    });
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind: IntKind::BOOL,
                                        op: Op::Cmp {
                                            cond: CmpCond::Eq,
                                            signed: false,
                                            lhs: cmp_res,
                                            rhs: zero,
                                        },
                                    });
                                }
                                lowerer.finish_store_local(
                                    destination.local,
                                    dst,
                                    IntKind::BOOL,
                                    &mut insts,
                                );
                                handled_intrinsic = true;
                            }
                        }
                        "bswap" if args.len() == 1 => {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            if let Some(kind) = try_int_kind_of(tcx, arg_ty) {
                                let (val, _) =
                                    lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                let dst = lowerer.target_vreg_for_local(destination.local, kind);
                                if kind.bits <= 8 {
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind,
                                        op: Op::Copy(val),
                                    });
                                } else {
                                    let shift = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(shift),
                                        kind: IntKind::U8,
                                        op: Op::Const(8),
                                    });
                                    let hi = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(hi),
                                        kind,
                                        op: Op::Shl {
                                            lhs: val,
                                            rhs: shift,
                                        },
                                    });
                                    let lo = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(lo),
                                        kind,
                                        op: Op::Shr {
                                            lhs: val,
                                            rhs: shift,
                                            signed: false,
                                        },
                                    });
                                    insts.push(Inst {
                                        dst: Some(dst),
                                        kind,
                                        op: Op::Or(hi, lo),
                                    });
                                }
                                lowerer.finish_store_local(
                                    destination.local,
                                    dst,
                                    kind,
                                    &mut insts,
                                );
                                handled_intrinsic = true;
                            } else if let Some((_, size)) = wide_type_tag(arg_ty) {
                                let src_ptr = lowerer.lower_stack_operand_ptr(
                                    &args[0].node,
                                    size,
                                    &mut insts,
                                    span,
                                )?;
                                let (dst_ptr, dst_off) =
                                    lowerer.lower_place_addr(destination, &mut insts, span)?;
                                for i in 0..(size as i16) {
                                    let b = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(b),
                                        kind: IntKind::U8,
                                        op: Op::Load {
                                            addr: src_ptr,
                                            offset: i,
                                        },
                                    });
                                    insts.push(Inst {
                                        dst: None,
                                        kind: IntKind::U8,
                                        op: Op::Store {
                                            addr: dst_ptr,
                                            offset: dst_off + (size as i16) - 1 - i,
                                            val: b,
                                            bits: 8,
                                        },
                                    });
                                }
                                handled_intrinsic = true;
                            }
                        }
                        "size_of_val" if args.len() == 1 => {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            let val_v = match arg_ty.kind() {
                                TyKind::RawPtr(pointee, _) | TyKind::Ref(_, pointee, _) => {
                                    match pointee.kind() {
                                        TyKind::Slice(elem) => {
                                            let elem_sz = tcx
                                                .layout_of(
                                                    TypingEnv::fully_monomorphized()
                                                        .as_query_input(*elem),
                                                )
                                                .map(|l| l.size.bytes() as u16)
                                                .unwrap_or(1);
                                            let ptr = lowerer.lower_stack_operand_ptr(
                                                &args[0].node,
                                                4,
                                                &mut insts,
                                                span,
                                            )?;
                                            let len = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(len),
                                                kind: IntKind::U16,
                                                op: Op::Load {
                                                    addr: ptr,
                                                    offset: 2,
                                                },
                                            });
                                            if elem_sz == 1 {
                                                len
                                            } else {
                                                let sz = lowerer.fresh_vreg();
                                                insts.push(Inst {
                                                    dst: Some(sz),
                                                    kind: IntKind::U16,
                                                    op: Op::Const(elem_sz),
                                                });
                                                let sym_idx =
                                                    lowerer.intern_sym("__gbc_mul16".to_string());
                                                let prod = lowerer.fresh_vreg();
                                                insts.push(Inst {
                                                    dst: Some(prod),
                                                    kind: IntKind::U16,
                                                    op: Op::Call {
                                                        sym_idx,
                                                        args: vec![
                                                            (len, IntKind::U16),
                                                            (sz, IntKind::U16),
                                                        ],
                                                        has_ret: true,
                                                    },
                                                });
                                                prod
                                            }
                                        }
                                        TyKind::Str => {
                                            let ptr = lowerer.lower_stack_operand_ptr(
                                                &args[0].node,
                                                4,
                                                &mut insts,
                                                span,
                                            )?;
                                            let len = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(len),
                                                kind: IntKind::U16,
                                                op: Op::Load {
                                                    addr: ptr,
                                                    offset: 2,
                                                },
                                            });
                                            len
                                        }
                                        _ => {
                                            let sz = tcx
                                                .layout_of(
                                                    TypingEnv::fully_monomorphized()
                                                        .as_query_input(*pointee),
                                                )
                                                .map(|l| l.size.bytes() as u16)
                                                .unwrap_or(0);
                                            let v = lowerer.fresh_vreg();
                                            insts.push(Inst {
                                                dst: Some(v),
                                                kind: IntKind::U16,
                                                op: Op::Const(sz),
                                            });
                                            v
                                        }
                                    }
                                }
                                _ => {
                                    let v = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(v),
                                        kind: IntKind::U16,
                                        op: Op::Const(0),
                                    });
                                    v
                                }
                            };
                            let dst =
                                lowerer.target_vreg_for_local(destination.local, IntKind::U16);
                            insts.push(Inst {
                                dst: Some(dst),
                                kind: IntKind::U16,
                                op: Op::Copy(val_v),
                            });
                            lowerer.finish_store_local(
                                destination.local,
                                dst,
                                IntKind::U16,
                                &mut insts,
                            );
                            handled_intrinsic = true;
                        }
                        "copy" if args.len() == 3 => {
                            let (src, _) =
                                lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                            let (dst, _) =
                                lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                            let (count, _) =
                                lowerer.lower_operand(&args[2].node, &mut insts, span)?;
                            let src_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            let elem_sz = match src_ty.kind() {
                                TyKind::RawPtr(pointee, _) => tcx
                                    .layout_of(
                                        TypingEnv::fully_monomorphized().as_query_input(*pointee),
                                    )
                                    .map(|l| l.size.bytes() as u16)
                                    .unwrap_or(1),
                                _ => 1,
                            };
                            let byte_len = if elem_sz == 1 {
                                count
                            } else {
                                let sz = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(sz),
                                    kind: IntKind::U16,
                                    op: Op::Const(elem_sz),
                                });
                                let mul_sym = lowerer.intern_sym("__gbc_mul16".to_string());
                                let prod = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(prod),
                                    kind: IntKind::U16,
                                    op: Op::Call {
                                        sym_idx: mul_sym,
                                        args: vec![(count, IntKind::U16), (sz, IntKind::U16)],
                                        has_ret: true,
                                    },
                                });
                                prod
                            };
                            let sym_idx = lowerer.intern_sym("memmove".to_string());
                            insts.push(Inst {
                                dst: None,
                                kind: IntKind::U16,
                                op: Op::Call {
                                    sym_idx,
                                    args: vec![
                                        (dst, IntKind::U16),
                                        (src, IntKind::U16),
                                        (byte_len, IntKind::U16),
                                    ],
                                    has_ret: false,
                                },
                            });
                            handled_intrinsic = true;
                        }
                        "integer_min" if args.len() == 2 => {
                            let arg_ty = lowerer.mono(args[0].node.ty(body, tcx));
                            if let Some(kind) = try_int_kind_of(tcx, arg_ty) {
                                let (lhs, _) =
                                    lowerer.lower_operand(&args[0].node, &mut insts, span)?;
                                let (rhs, _) =
                                    lowerer.lower_operand(&args[1].node, &mut insts, span)?;
                                let cmp = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(cmp),
                                    kind: IntKind::BOOL,
                                    op: Op::Cmp {
                                        cond: CmpCond::Lt,
                                        signed: kind.signed,
                                        lhs,
                                        rhs,
                                    },
                                });
                                let dst = lowerer.target_vreg_for_local(destination.local, kind);
                                // min(a, b) = (mask & (a ^ b)) ^ b where mask = 0 - cmp
                                let zero = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(zero),
                                    kind,
                                    op: Op::Const(0),
                                });
                                let ext = if kind.bits > 8 {
                                    let e = lowerer.fresh_vreg();
                                    insts.push(Inst {
                                        dst: Some(e),
                                        kind,
                                        op: Op::ZExt(cmp),
                                    });
                                    e
                                } else {
                                    cmp
                                };
                                let mask = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(mask),
                                    kind,
                                    op: Op::Sub(zero, ext),
                                });
                                let xab = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(xab),
                                    kind,
                                    op: Op::Xor(lhs, rhs),
                                });
                                let masked = lowerer.fresh_vreg();
                                insts.push(Inst {
                                    dst: Some(masked),
                                    kind,
                                    op: Op::And(mask, xab),
                                });
                                insts.push(Inst {
                                    dst: Some(dst),
                                    kind,
                                    op: Op::Xor(masked, rhs),
                                });
                                lowerer.finish_store_local(
                                    destination.local,
                                    dst,
                                    kind,
                                    &mut insts,
                                );
                                handled_intrinsic = true;
                            }
                        }
                        _ => {}
                    }
                }
                if !handled_intrinsic
                    && sym_opt
                        .as_deref()
                        .is_some_and(|s| s.contains("18precondition_check"))
                {
                    handled_intrinsic = true;
                }
                if !handled_intrinsic
                    && let Some(sym) = sym_opt.as_deref()
                    && sym.contains("9drop_glue")
                {
                    let needs = if let TyKind::FnDef(_, substs) = callee_ty.kind() {
                        lowerer
                            .mono(substs.skip_binder().type_at(0))
                            .needs_drop(tcx, TypingEnv::fully_monomorphized())
                    } else {
                        true
                    };
                    if !needs || !lowerer.collected_fns.contains(sym) {
                        handled_intrinsic = true;
                    }
                }
                if !handled_intrinsic {
                    let is_rust_call = match callee_ty.kind() {
                        TyKind::FnDef(..) | TyKind::FnPtr(..) => {
                            callee_ty.fn_sig(tcx).abi() == rustc_abi::ExternAbi::RustCall
                        }
                        _ => false,
                    };
                    let mut lowered_args = Vec::new();
                    let spread_idx = if is_rust_call && !args.is_empty() {
                        Some(args.len() - 1)
                    } else {
                        None
                    };
                    for (arg_idx, arg) in args.iter().enumerate() {
                        if arg_idx == 0
                            && let Some(data_ptr) = virtual_receiver_data
                        {
                            lowered_args.push((data_ptr, IntKind::U16));
                            continue;
                        }
                        let arg_ty = lowerer.mono(arg.node.ty(body, tcx));
                        if spread_idx == Some(arg_idx)
                            && let TyKind::Tuple(fields) = arg_ty.kind()
                        {
                            match classify_type(tcx, arg_ty, span)? {
                                LocalKind::Zst => {}
                                LocalKind::Scalar(_) => {
                                    unreachable!("tuples are never classified as scalar")
                                }
                                LocalKind::Stack(size) => {
                                    let tuple_ptr = lowerer.lower_stack_operand_ptr(
                                        &arg.node, size, &mut insts, span,
                                    )?;
                                    let layout = tcx
                                        .layout_of(
                                            rustc_middle::ty::TypingEnv::fully_monomorphized()
                                                .as_query_input(arg_ty),
                                        )
                                        .map_err(|_| CodegenError::UnsupportedType {
                                            span,
                                            ty: rustc_middle::ty::print::with_no_trimmed_paths!(
                                                arg_ty.to_string()
                                            ),
                                        })?;
                                    for (field_idx, field_ty) in fields.iter().enumerate() {
                                        let field_ty = lowerer.mono(field_ty);
                                        let field_off =
                                            layout.fields.offset(field_idx).bytes() as u16;
                                        match classify_type(tcx, field_ty, span)? {
                                            LocalKind::Zst => {}
                                            LocalKind::Scalar(kind) => {
                                                let v = lowerer.fresh_vreg();
                                                insts.push(Inst {
                                                    dst: Some(v),
                                                    kind,
                                                    op: Op::Load {
                                                        addr: tuple_ptr,
                                                        offset: field_off as i16,
                                                    },
                                                });
                                                lowered_args.push((v, kind));
                                            }
                                            LocalKind::Stack(_) => {
                                                let ptr = if field_off == 0 {
                                                    tuple_ptr
                                                } else {
                                                    let off_v = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(off_v),
                                                        kind: IntKind::U16,
                                                        op: Op::Const(field_off),
                                                    });
                                                    let p = lowerer.fresh_vreg();
                                                    insts.push(Inst {
                                                        dst: Some(p),
                                                        kind: IntKind::U16,
                                                        op: Op::Add(tuple_ptr, off_v),
                                                    });
                                                    p
                                                };
                                                lowered_args.push((ptr, IntKind::U16));
                                            }
                                        }
                                    }
                                }
                            }
                            continue;
                        }
                        match classify_type(tcx, arg_ty, span)? {
                            LocalKind::Zst => {}
                            LocalKind::Scalar(_) => {
                                lowered_args
                                    .push(lowerer.lower_operand(&arg.node, &mut insts, span)?);
                            }
                            LocalKind::Stack(size) => {
                                let ptr = lowerer
                                    .lower_stack_operand_ptr(&arg.node, size, &mut insts, span)?;
                                lowered_args.push((ptr, IntKind::U16));
                            }
                        }
                    }
                    if !destination.projection.is_empty() {
                        return Err(CodegenError::UnsupportedPlaceProjection {
                            span,
                            detail: "CallDest".to_string(),
                        });
                    }
                    let dest_ty = lowerer.mono(destination.ty(body, tcx).ty);
                    let make_call_op = |lowerer: &mut MirLowerer<'_, 'tcx>,
                                        args: Vec<(VReg, IntKind)>,
                                        has_ret: bool| {
                        if let Some(sym) = sym_opt {
                            let sym_idx = lowerer.intern_sym(sym);
                            Op::Call {
                                sym_idx,
                                args,
                                has_ret,
                            }
                        } else {
                            Op::CallIndirect {
                                fn_ptr: fn_ptr_vreg.unwrap(),
                                args,
                                has_ret,
                            }
                        }
                    };
                    match classify_type(tcx, dest_ty, span)? {
                        LocalKind::Zst => {
                            lowerer.locals.insert(destination.local, (None, None));
                            let op = make_call_op(&mut lowerer, lowered_args, false);
                            insts.push(Inst {
                                dst: None,
                                kind: IntKind::U8,
                                op,
                            });
                        }
                        LocalKind::Scalar(dest_kind) => {
                            let dst = lowerer.target_vreg_for_local(destination.local, dest_kind);
                            let op = make_call_op(&mut lowerer, lowered_args, true);
                            insts.push(Inst {
                                dst: Some(dst),
                                kind: dest_kind,
                                op,
                            });
                            lowerer.finish_store_local(
                                destination.local,
                                dst,
                                dest_kind,
                                &mut insts,
                            );
                        }
                        LocalKind::Stack(_size) => {
                            let slot_off = lowerer.alloc_local_stack(destination.local, span)?;
                            let dst_addr = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(dst_addr),
                                kind: IntKind::U16,
                                op: Op::StackAddr { offset: slot_off },
                            });
                            lowered_args.insert(0, (dst_addr, IntKind::U16));
                            let op = make_call_op(&mut lowerer, lowered_args, false);
                            insts.push(Inst {
                                dst: None,
                                kind: IntKind::U8,
                                op,
                            });
                        }
                    }
                }
                match target {
                    Some(next_bb) => Terminator::Goto {
                        target: lowerer.block_id(*next_bb),
                        args: Vec::new(),
                    },
                    None => Terminator::Return { ret: None },
                }
            }
            TerminatorKind::Assert {
                cond,
                expected,
                target,
                ..
            } => {
                let (cond, _) = lowerer.lower_operand(cond, &mut insts, span)?;
                let ok = lowerer.block_id(*target);
                let fail = BlockId(100_000 + bb.as_u32());
                let sym_idx = lowerer.intern_sym("__sm83_abort".to_string());
                lowerer.blocks.push(Block {
                    id: fail,
                    params: Vec::new(),
                    insts: vec![Inst {
                        dst: None,
                        kind: IntKind::U8,
                        op: Op::Call {
                            sym_idx,
                            args: Vec::new(),
                            has_ret: false,
                        },
                    }],
                    term: Terminator::Return { ret: None },
                });
                let (then_bb, else_bb) = if *expected { (ok, fail) } else { (fail, ok) };
                Terminator::Branch {
                    cond,
                    then_bb,
                    then_args: Vec::new(),
                    else_bb,
                    else_args: Vec::new(),
                }
            }
            TerminatorKind::Drop { place, target, .. } => {
                let place_ty = lowerer.mono(place.ty(&lowerer.body.local_decls, lowerer.tcx).ty);
                if place_ty.needs_drop(tcx, TypingEnv::fully_monomorphized()) {
                    let drop_inst = rustc_middle::ty::Instance::resolve_drop_glue(tcx, place_ty);
                    let sym = format!("__rust_{}", tcx.symbol_name(drop_inst).name);
                    if lowerer.collected_fns.contains(&sym) {
                        let (addr, off) = lowerer.lower_place_addr(place, &mut insts, span)?;
                        let ptr = if off == 0 {
                            addr
                        } else {
                            let off_v = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(off_v),
                                kind: IntKind::U16,
                                op: Op::Const(off as u16),
                            });
                            let dst = lowerer.fresh_vreg();
                            insts.push(Inst {
                                dst: Some(dst),
                                kind: IntKind::U16,
                                op: Op::Add(addr, off_v),
                            });
                            dst
                        };
                        let sym_idx = lowerer.intern_sym(sym);
                        insts.push(Inst {
                            dst: None,
                            kind: IntKind::U16,
                            op: Op::Call {
                                sym_idx,
                                args: vec![(ptr, IntKind::U16)],
                                has_ret: false,
                            },
                        });
                    }
                }
                Terminator::Goto {
                    target: lowerer.block_id(*target),
                    args: Vec::new(),
                }
            }
            TerminatorKind::FalseEdge {
                real_target: target,
                ..
            }
            | TerminatorKind::FalseUnwind {
                real_target: target,
                ..
            } => Terminator::Goto {
                target: lowerer.block_id(*target),
                args: Vec::new(),
            },
            TerminatorKind::InlineAsm { targets, .. } => {
                if let Some(target) = targets.first() {
                    Terminator::Goto {
                        target: lowerer.block_id(*target),
                        args: Vec::new(),
                    }
                } else {
                    Terminator::Return { ret: None }
                }
            }
            TerminatorKind::Unreachable => Terminator::Return { ret: None },
            other => {
                let kind = match other {
                    TerminatorKind::Yield { .. } => "Yield",
                    TerminatorKind::CoroutineDrop => "CoroutineDrop",
                    TerminatorKind::TailCall { .. } => "TailCall",
                    _ => "other",
                };
                return Err(CodegenError::UnsupportedTerminator { span, kind });
            }
        };

        lowerer.blocks.push(Block {
            id,
            params: if id.0 == 0 {
                std::mem::take(&mut entry_params)
            } else {
                Vec::new()
            },
            insts,
            term,
        });
    }
    lowerer.blocks.sort_by_key(|b| b.id.0);

    Ok(FuncIr {
        symbol,
        mir_text,
        blocks: lowerer.blocks,
        next_vreg: lowerer.next_vreg,
        call_syms: lowerer.call_syms,
        ret_kind,
        local_stack_bytes: lowerer.local_stack_bytes,
    })
}
