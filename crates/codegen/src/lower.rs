use std::collections::HashMap;

use crate::error::Result;
use crate::ir::{BlockId, CmpCond, FuncIr, Op, Terminator, VReg};

#[derive(Clone, Debug)]
pub enum MInst {
    Arg {
        dst: VReg,
        index: usize,
        bits: u8,
    },
    LoadImm {
        dst: VReg,
        imm: u16,
        bits: u8,
    },
    Mov {
        dst: VReg,
        src: VReg,
        bits: u8,
    },
    Neg {
        dst: VReg,
        src: VReg,
        bits: u8,
    },
    Not {
        dst: VReg,
        src: VReg,
        bits: u8,
    },
    ZExt {
        dst: VReg,
        src: VReg,
    },
    SExt {
        dst: VReg,
        src: VReg,
    },
    Add {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    Sub {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    And {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    Or {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    Xor {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    Shl {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    Shr {
        dst: VReg,
        lhs: VReg,
        rhs: VReg,
        signed: bool,
        bits: u8,
    },
    Cmp {
        dst: VReg,
        cond: CmpCond,
        signed: bool,
        lhs: VReg,
        rhs: VReg,
        bits: u8,
    },
    Load {
        dst: VReg,
        addr: VReg,
        offset: i16,
        bits: u8,
    },
    Store {
        addr: VReg,
        offset: i16,
        val: VReg,
        bits: u8,
    },
    StackAddr {
        dst: VReg,
        offset: u16,
    },
    SymAddr {
        dst: VReg,
        sym: String,
    },
    MemCopy {
        dst: VReg,
        src: VReg,
        size: u16,
    },
    Call {
        sym: String,
        args: Vec<(VReg, u8)>,
        dst: Option<(VReg, u8)>,
    },
    CallIndirect {
        fn_ptr: VReg,
        args: Vec<(VReg, u8)>,
        dst: Option<(VReg, u8)>,
    },
    Jump {
        target: usize,
    },
    Branch {
        cond: VReg,
        then_bb: usize,
        else_bb: usize,
    },
    Ret {
        val: Option<(VReg, u8)>,
    },
}

#[derive(Clone, Debug)]
pub struct MBlock {
    pub insts: Vec<MInst>,
    pub preds: Vec<usize>,
    pub succs: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct LoweredFunc {
    pub symbol: String,
    pub blocks: Vec<MBlock>,
    pub vreg_bits: HashMap<VReg, u8>,
    pub local_stack_bytes: u16,
}

pub fn lower_func(func: &FuncIr) -> Result<LoweredFunc> {
    let mut next_vreg = func.next_vreg;
    let mut vreg_bits = HashMap::new();
    let mut bb_index: HashMap<BlockId, usize> = HashMap::new();
    for (idx, bb) in func.blocks.iter().enumerate() {
        bb_index.insert(bb.id, idx);
    }

    let mut blocks = Vec::with_capacity(func.blocks.len());
    for (idx, bb) in func.blocks.iter().enumerate() {
        let mut insts = Vec::new();
        if idx == 0 {
            for (arg_idx, &(param, kind)) in bb.params.iter().enumerate() {
                vreg_bits.insert(param, kind.bits);
                insts.push(MInst::Arg {
                    dst: param,
                    index: arg_idx,
                    bits: kind.bits,
                });
            }
        }

        for inst in &bb.insts {
            if let Some(d) = inst.dst {
                vreg_bits.insert(d, inst.kind.bits);
            }
            let bits = inst.kind.bits;
            match &inst.op {
                Op::Arg { index } => {
                    if let Some(dst) = inst.dst {
                        insts.push(MInst::Arg {
                            dst,
                            index: *index,
                            bits,
                        });
                    }
                }
                Op::Const(val) => {
                    if let Some(dst) = inst.dst {
                        insts.push(MInst::LoadImm {
                            dst,
                            imm: *val,
                            bits,
                        });
                    }
                }
                Op::Copy(src) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*src).or_insert(bits);
                        insts.push(MInst::Mov {
                            dst,
                            src: *src,
                            bits,
                        });
                    }
                }
                Op::Neg(src) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*src).or_insert(bits);
                        insts.push(MInst::Neg {
                            dst,
                            src: *src,
                            bits,
                        });
                    }
                }
                Op::Not(src) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*src).or_insert(bits);
                        insts.push(MInst::Not {
                            dst,
                            src: *src,
                            bits,
                        });
                    }
                }
                Op::ZExt(src) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*src).or_insert(8);
                        insts.push(MInst::ZExt { dst, src: *src });
                    }
                }
                Op::SExt(src) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*src).or_insert(8);
                        insts.push(MInst::SExt { dst, src: *src });
                    }
                }
                Op::Add(l, r) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*l).or_insert(bits);
                        vreg_bits.entry(*r).or_insert(bits);
                        insts.push(MInst::Add {
                            dst,
                            lhs: *l,
                            rhs: *r,
                            bits,
                        });
                    }
                }
                Op::Sub(l, r) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*l).or_insert(bits);
                        vreg_bits.entry(*r).or_insert(bits);
                        insts.push(MInst::Sub {
                            dst,
                            lhs: *l,
                            rhs: *r,
                            bits,
                        });
                    }
                }
                Op::And(l, r) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*l).or_insert(bits);
                        vreg_bits.entry(*r).or_insert(bits);
                        insts.push(MInst::And {
                            dst,
                            lhs: *l,
                            rhs: *r,
                            bits,
                        });
                    }
                }
                Op::Or(l, r) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*l).or_insert(bits);
                        vreg_bits.entry(*r).or_insert(bits);
                        insts.push(MInst::Or {
                            dst,
                            lhs: *l,
                            rhs: *r,
                            bits,
                        });
                    }
                }
                Op::Xor(l, r) => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*l).or_insert(bits);
                        vreg_bits.entry(*r).or_insert(bits);
                        insts.push(MInst::Xor {
                            dst,
                            lhs: *l,
                            rhs: *r,
                            bits,
                        });
                    }
                }
                Op::Shl { lhs, rhs } => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*lhs).or_insert(bits);
                        vreg_bits.entry(*rhs).or_insert(8);
                        insts.push(MInst::Shl {
                            dst,
                            lhs: *lhs,
                            rhs: *rhs,
                            bits,
                        });
                    }
                }
                Op::Shr { lhs, rhs, signed } => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*lhs).or_insert(bits);
                        vreg_bits.entry(*rhs).or_insert(8);
                        insts.push(MInst::Shr {
                            dst,
                            lhs: *lhs,
                            rhs: *rhs,
                            signed: *signed,
                            bits,
                        });
                    }
                }
                Op::Cmp {
                    cond,
                    signed,
                    lhs,
                    rhs,
                } => {
                    if let Some(dst) = inst.dst {
                        let cmp_bits = vreg_bits.get(lhs).copied().unwrap_or(8);
                        let (mut lhs, mut rhs) = (*lhs, *rhs);
                        if *signed && !matches!(cond, CmpCond::Eq | CmpCond::Ne) {
                            let mut fresh = || {
                                next_vreg += 1;
                                vreg_bits.insert(VReg(next_vreg - 1), cmp_bits);
                                VReg(next_vreg - 1)
                            };
                            let (sign, flipped_lhs, flipped_rhs) = (fresh(), fresh(), fresh());
                            insts.push(MInst::LoadImm {
                                dst: sign,
                                imm: 1 << (cmp_bits - 1),
                                bits: cmp_bits,
                            });
                            for (dst, src) in [(flipped_lhs, lhs), (flipped_rhs, rhs)] {
                                insts.push(MInst::Xor {
                                    dst,
                                    lhs: src,
                                    rhs: sign,
                                    bits: cmp_bits,
                                });
                            }
                            (lhs, rhs) = (flipped_lhs, flipped_rhs);
                        }
                        insts.push(MInst::Cmp {
                            dst,
                            cond: *cond,
                            signed: *signed,
                            lhs,
                            rhs,
                            bits: cmp_bits,
                        });
                    }
                }
                Op::Load { addr, offset } => {
                    if let Some(dst) = inst.dst {
                        vreg_bits.entry(*addr).or_insert(16);
                        insts.push(MInst::Load {
                            dst,
                            addr: *addr,
                            offset: *offset,
                            bits,
                        });
                    }
                }
                Op::Store {
                    addr,
                    offset,
                    val,
                    bits: val_bits,
                } => {
                    vreg_bits.entry(*addr).or_insert(16);
                    vreg_bits.entry(*val).or_insert(*val_bits);
                    insts.push(MInst::Store {
                        addr: *addr,
                        offset: *offset,
                        val: *val,
                        bits: *val_bits,
                    });
                }
                Op::StackAddr { offset } => {
                    if let Some(dst) = inst.dst {
                        insts.push(MInst::StackAddr {
                            dst,
                            offset: *offset,
                        });
                    }
                }
                Op::SymAddr { sym_idx } => {
                    if let Some(dst) = inst.dst {
                        insts.push(MInst::SymAddr {
                            dst,
                            sym: func.call_syms[*sym_idx].clone(),
                        });
                    }
                }
                Op::MemCopy { dst, src, size } => {
                    vreg_bits.entry(*dst).or_insert(16);
                    vreg_bits.entry(*src).or_insert(16);
                    insts.push(MInst::MemCopy {
                        dst: *dst,
                        src: *src,
                        size: *size,
                    });
                }
                Op::Call { sym_idx, args, .. } => {
                    let sym = func.call_syms[*sym_idx].clone();
                    let mapped_args = args
                        .iter()
                        .map(|(v, k)| {
                            vreg_bits.entry(*v).or_insert(k.bits);
                            (*v, k.bits)
                        })
                        .collect();
                    insts.push(MInst::Call {
                        sym,
                        args: mapped_args,
                        dst: inst.dst.map(|d| (d, bits)),
                    });
                }
                Op::CallIndirect { fn_ptr, args, .. } => {
                    vreg_bits.entry(*fn_ptr).or_insert(16);
                    let mapped_args = args
                        .iter()
                        .map(|(v, k)| {
                            vreg_bits.entry(*v).or_insert(k.bits);
                            (*v, k.bits)
                        })
                        .collect();
                    insts.push(MInst::CallIndirect {
                        fn_ptr: *fn_ptr,
                        args: mapped_args,
                        dst: inst.dst.map(|d| (d, bits)),
                    });
                }
            }
        }

        let succs = match &bb.term {
            Terminator::Goto { target, .. } => {
                let t = bb_index[target];
                insts.push(MInst::Jump { target: t });
                vec![t]
            }
            Terminator::Branch {
                cond,
                then_bb,
                else_bb,
                ..
            } => {
                let t = bb_index[then_bb];
                let e = bb_index[else_bb];
                insts.push(MInst::Branch {
                    cond: *cond,
                    then_bb: t,
                    else_bb: e,
                });
                if t == e { vec![t] } else { vec![t, e] }
            }
            Terminator::Return { ret } => {
                let val = ret.map(|r| {
                    let b = vreg_bits.get(&r).copied().unwrap_or(8);
                    (r, b)
                });
                insts.push(MInst::Ret { val });
                Vec::new()
            }
        };

        blocks.push(MBlock {
            insts,
            preds: Vec::new(),
            succs,
        });
    }

    for pred in 0..blocks.len() {
        let succs = blocks[pred].succs.clone();
        for s in succs {
            blocks[s].preds.push(pred);
        }
    }

    Ok(LoweredFunc {
        symbol: func.symbol.clone(),
        blocks,
        vreg_bits,
        local_stack_bytes: func.local_stack_bytes,
    })
}
