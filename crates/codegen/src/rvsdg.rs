use crate::ir::{Block, BlockId, FuncIr, Inst, IntKind, Op, Terminator, VReg};

#[derive(Clone, Debug)]
pub enum RegionTerm {
    Return { ret: Option<VReg> },
    Yield { outputs: Vec<VReg> },
}

#[derive(Clone, Debug)]
pub struct Region {
    pub params: Vec<(VReg, IntKind)>,
    pub nodes: Vec<RvsdgNode>,
    pub term: RegionTerm,
}

#[derive(Clone, Debug)]
pub enum RvsdgNode {
    Simple(Inst),
    Gamma {
        cond: VReg,
        then_region: Region,
        else_region: Region,
        outputs: Vec<(VReg, IntKind)>,
    },
}

#[derive(Clone, Debug)]
pub struct RvsdgFunc {
    pub root: Region,
    pub next_vreg: u32,
    pub call_syms: Vec<String>,
    pub ret_kind: Option<IntKind>,
    pub local_stack_bytes: u16,
    /// Fallback blocks when CFG has loops/branches not yet structured into RVSDG.
    pub passthrough_blocks: Option<Vec<Block>>,
}

pub fn func_ir_to_rvsdg(func: &FuncIr) -> RvsdgFunc {
    if func.is_single_block() {
        let bb = &func.blocks[0];
        let term = match bb.term {
            Terminator::Return { ret } => RegionTerm::Return { ret },
            _ => RegionTerm::Return { ret: None },
        };
        return RvsdgFunc {
            root: Region {
                params: bb.params.clone(),
                nodes: bb.insts.iter().cloned().map(RvsdgNode::Simple).collect(),
                term,
            },
            next_vreg: func.next_vreg,
            call_syms: func.call_syms.clone(),
            ret_kind: func.ret_kind,
            local_stack_bytes: func.local_stack_bytes,
            passthrough_blocks: None,
        };
    }

    // For multi-block CFGs, keep blocks intact for now while still exposing
    // each block's instructions as Simple nodes in a root region.
    let mut nodes = Vec::new();
    for bb in &func.blocks {
        for inst in &bb.insts {
            nodes.push(RvsdgNode::Simple(inst.clone()));
        }
    }
    let _ = Op::Copy(VReg(0));
    RvsdgFunc {
        root: Region {
            params: func.blocks[0].params.clone(),
            nodes,
            term: RegionTerm::Return { ret: None },
        },
        next_vreg: func.next_vreg,
        call_syms: func.call_syms.clone(),
        ret_kind: func.ret_kind,
        local_stack_bytes: func.local_stack_bytes,
        passthrough_blocks: Some(func.blocks.clone()),
    }
}

pub fn rvsdg_to_func_ir(rvsdg: &RvsdgFunc, symbol: &str, mir_text: &str) -> FuncIr {
    if let Some(blocks) = &rvsdg.passthrough_blocks {
        return FuncIr {
            symbol: symbol.to_string(),
            mir_text: mir_text.to_string(),
            blocks: blocks.clone(),
            next_vreg: rvsdg.next_vreg,
            call_syms: rvsdg.call_syms.clone(),
            ret_kind: rvsdg.ret_kind,
            local_stack_bytes: rvsdg.local_stack_bytes,
        };
    }

    let mut insts = Vec::new();
    for node in &rvsdg.root.nodes {
        if let RvsdgNode::Simple(inst) = node {
            insts.push(inst.clone());
        }
    }
    let term = match rvsdg.root.term {
        RegionTerm::Return { ret } => Terminator::Return { ret },
        RegionTerm::Yield { .. } => Terminator::Return { ret: None },
    };

    FuncIr {
        symbol: symbol.to_string(),
        mir_text: mir_text.to_string(),
        blocks: vec![Block {
            id: BlockId(0),
            params: rvsdg.root.params.clone(),
            insts,
            term,
        }],
        next_vreg: rvsdg.next_vreg,
        call_syms: rvsdg.call_syms.clone(),
        ret_kind: rvsdg.ret_kind,
        local_stack_bytes: rvsdg.local_stack_bytes,
    }
}
