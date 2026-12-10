use std::collections::HashMap;

use egglog::ast::{Expr, Literal, Span as EggSpan};
use egglog::extract::{CostModel, Extractor};
use egglog::{ArcSort, EGraph, Enode, Function, Term, TermDag, TermId, Value};

use crate::error::{CodegenError, Result};
use crate::ir::{Inst, IntKind, Op, VReg};
use crate::rvsdg::{Region, RegionTerm, RvsdgFunc, RvsdgNode};

const SM83_RULES: &str = r#"
(datatype Expr
  (Var i64 i64)
  (Const i64 i64)
  (Neg Expr)
  (Not Expr)
  (ZExt Expr)
  (SExt Expr)
  (Add Expr Expr)
  (Sub Expr Expr)
  (And Expr Expr)
  (Or Expr Expr)
  (Xor Expr Expr)
  (Shl Expr Expr)
  (Shr Expr Expr i64)
)

; Algebraic identities for SM83
(rewrite (Add x (Const 0 k)) x)
(rewrite (Add (Const 0 k) x) x)
(rewrite (Sub x (Const 0 k)) x)
(rewrite (Sub x x) (Const 0 8))
(rewrite (Xor x (Const 0 k)) x)
(rewrite (Xor (Const 0 k) x) x)
(rewrite (Xor x x) (Const 0 8))
(rewrite (And x (Const 0 k)) (Const 0 k))
(rewrite (And (Const 0 k) x) (Const 0 k))
(rewrite (And x x) x)
(rewrite (Or x (Const 0 k)) x)
(rewrite (Or (Const 0 k) x) x)
(rewrite (Or x x) x)
(rewrite (Neg (Neg x)) x)
(rewrite (Not (Not x)) x)
(rewrite (Shl x (Const 0 k)) x)
(rewrite (Shr x (Const 0 k) s) x)
(rewrite (Shl (Const a k) (Const b _)) (Const (<< a b) k))
(rewrite (Shr (Const a k) (Const b _) 0) (Const (>> a b) k))

; Constant folding
(rewrite (Add (Const a k) (Const b _)) (Const (+ a b) k))
(rewrite (Sub (Const a k) (Const b _)) (Const (- a b) k))
(rewrite (And (Const a k) (Const b _)) (Const (& a b) k))
(rewrite (Or (Const a k) (Const b _)) (Const (| a b) k))
(rewrite (Xor (Const a k) (Const b _)) (Const (^ a b) k))
"#;

struct Sm83CostModel;

impl CostModel<usize> for Sm83CostModel {
    fn fold(&self, head: &str, children_cost: &[usize], head_cost: usize) -> usize {
        let op_cost = match head {
            "Var" => 0,
            "Const" => 1,
            "Add" | "Sub" | "And" | "Or" | "Xor" | "Shl" | "Shr" | "Neg" | "Not" | "ZExt"
            | "SExt" => 2,
            _ => 1,
        };
        children_cost
            .iter()
            .fold(head_cost + op_cost, |acc, c| acc.saturating_add(*c))
    }

    fn enode_cost(&self, _egraph: &EGraph, _func: &Function, _enode: &Enode<'_>) -> usize {
        1
    }

    fn base_value_cost(&self, _egraph: &EGraph, _sort: &ArcSort, _value: Value) -> usize {
        0
    }
}

fn pack_kind(k: IntKind) -> i64 {
    (k.bits as i64) | ((k.signed as i64) << 8) | ((k.is_bool as i64) << 9)
}

fn unpack_kind(v: i64) -> IntKind {
    IntKind {
        bits: (v & 0xff) as u8,
        signed: ((v >> 8) & 1) != 0,
        is_bool: ((v >> 9) & 1) != 0,
    }
}

fn e_call(head: &str, args: Vec<Expr>) -> Expr {
    Expr::Call(EggSpan::Panic, head.into(), args)
}

fn e_int(v: i64) -> Expr {
    Expr::Lit(EggSpan::Panic, Literal::Int(v))
}

fn build_expr(
    vreg: VReg,
    defs: &HashMap<VReg, &Inst>,
    memo: &mut HashMap<VReg, Expr>,
    kind_hint: IntKind,
) -> Expr {
    if let Some(e) = memo.get(&vreg) {
        return e.clone();
    }
    let expr = match defs.get(&vreg) {
        Some(inst) => match &inst.op {
            Op::Const(val) => e_call(
                "Const",
                vec![e_int(*val as i64), e_int(pack_kind(inst.kind))],
            ),
            Op::Copy(src) => build_expr(*src, defs, memo, inst.kind),
            Op::Neg(src) => {
                let s = build_expr(*src, defs, memo, inst.kind);
                e_call("Neg", vec![s])
            }
            Op::Not(src) => {
                let s = build_expr(*src, defs, memo, inst.kind);
                e_call("Not", vec![s])
            }
            Op::ZExt(src) => {
                let s = build_expr(*src, defs, memo, IntKind::U8);
                e_call("ZExt", vec![s])
            }
            Op::SExt(src) => {
                let s = build_expr(*src, defs, memo, IntKind::I8);
                e_call("SExt", vec![s])
            }
            Op::Add(l, r) => {
                let le = build_expr(*l, defs, memo, inst.kind);
                let re = build_expr(*r, defs, memo, inst.kind);
                e_call("Add", vec![le, re])
            }
            Op::Sub(l, r) => {
                let le = build_expr(*l, defs, memo, inst.kind);
                let re = build_expr(*r, defs, memo, inst.kind);
                e_call("Sub", vec![le, re])
            }
            Op::And(l, r) => {
                let le = build_expr(*l, defs, memo, inst.kind);
                let re = build_expr(*r, defs, memo, inst.kind);
                e_call("And", vec![le, re])
            }
            Op::Or(l, r) => {
                let le = build_expr(*l, defs, memo, inst.kind);
                let re = build_expr(*r, defs, memo, inst.kind);
                e_call("Or", vec![le, re])
            }
            Op::Xor(l, r) => {
                let le = build_expr(*l, defs, memo, inst.kind);
                let re = build_expr(*r, defs, memo, inst.kind);
                e_call("Xor", vec![le, re])
            }
            Op::Shl { lhs, rhs } => {
                let le = build_expr(*lhs, defs, memo, inst.kind);
                let re = build_expr(*rhs, defs, memo, inst.kind);
                e_call("Shl", vec![le, re])
            }
            Op::Shr { lhs, rhs, signed } => {
                let le = build_expr(*lhs, defs, memo, inst.kind);
                let re = build_expr(*rhs, defs, memo, inst.kind);
                e_call("Shr", vec![le, re, e_int(i64::from(*signed))])
            }
            _ => e_call(
                "Var",
                vec![e_int(vreg.0 as i64), e_int(pack_kind(inst.kind))],
            ),
        },
        None => e_call(
            "Var",
            vec![e_int(vreg.0 as i64), e_int(pack_kind(kind_hint))],
        ),
    };
    memo.insert(vreg, expr.clone());
    expr
}

fn emit_from_term(
    dag: &TermDag,
    id: TermId,
    next_vreg: &mut u32,
    insts: &mut Vec<Inst>,
    emitted: &mut HashMap<TermId, VReg>,
    default_kind: IntKind,
) -> VReg {
    if let Some(&v) = emitted.get(&id) {
        return v;
    }
    let v = match dag.get(id) {
        Term::App(head, children) => match head.as_str() {
            "Var" => {
                let Term::Lit(egglog::ast::Literal::Int(v_id)) = dag.get(children[0]) else {
                    unreachable!()
                };
                VReg(*v_id as u32)
            }
            "Const" => {
                let Term::Lit(egglog::ast::Literal::Int(val)) = dag.get(children[0]) else {
                    unreachable!()
                };
                let Term::Lit(egglog::ast::Literal::Int(k)) = dag.get(children[1]) else {
                    unreachable!()
                };
                let dst = VReg(*next_vreg);
                *next_vreg += 1;
                insts.push(Inst {
                    dst: Some(dst),
                    kind: unpack_kind(*k),
                    op: Op::Const(*val as u16),
                });
                dst
            }
            "Neg" | "Not" | "ZExt" | "SExt" => {
                let src = emit_from_term(dag, children[0], next_vreg, insts, emitted, default_kind);
                let dst = VReg(*next_vreg);
                *next_vreg += 1;
                let op = match head.as_str() {
                    "Neg" => Op::Neg(src),
                    "Not" => Op::Not(src),
                    "ZExt" => Op::ZExt(src),
                    _ => Op::SExt(src),
                };
                insts.push(Inst {
                    dst: Some(dst),
                    kind: default_kind,
                    op,
                });
                dst
            }
            "Add" | "Sub" | "And" | "Or" | "Xor" => {
                let l = emit_from_term(dag, children[0], next_vreg, insts, emitted, default_kind);
                let r = emit_from_term(dag, children[1], next_vreg, insts, emitted, default_kind);
                let dst = VReg(*next_vreg);
                *next_vreg += 1;
                let op = match head.as_str() {
                    "Add" => Op::Add(l, r),
                    "Sub" => Op::Sub(l, r),
                    "And" => Op::And(l, r),
                    "Or" => Op::Or(l, r),
                    "Xor" => Op::Xor(l, r),
                    "Shl" => Op::Shl { lhs: l, rhs: r },
                    _ => unreachable!(),
                };
                insts.push(Inst {
                    dst: Some(dst),
                    kind: default_kind,
                    op,
                });
                dst
            }
            "Shr" => {
                let l = emit_from_term(dag, children[0], next_vreg, insts, emitted, default_kind);
                let r = emit_from_term(dag, children[1], next_vreg, insts, emitted, default_kind);
                let Term::Lit(egglog::ast::Literal::Int(s)) = dag.get(children[2]) else {
                    unreachable!()
                };
                let dst = VReg(*next_vreg);
                *next_vreg += 1;
                insts.push(Inst {
                    dst: Some(dst),
                    kind: default_kind,
                    op: Op::Shr {
                        lhs: l,
                        rhs: r,
                        signed: *s != 0,
                    },
                });
                dst
            }
            _ => unreachable!("unexpected egglog term head: {head}"),
        },
        Term::Lit(_) | Term::Var(_) => unreachable!(),
    };
    emitted.insert(id, v);
    v
}

pub fn optimize(mut rvsdg: RvsdgFunc) -> Result<RvsdgFunc> {
    if rvsdg.passthrough_blocks.is_some() {
        return Ok(rvsdg);
    }

    let RegionTerm::Return {
        ret: Some(ret_vreg),
    } = rvsdg.root.term
    else {
        return Ok(rvsdg);
    };

    // Only run pure algebraic extraction when there are no side-effecting ops.
    let has_effects = rvsdg.root.nodes.iter().any(|n| {
        matches!(
            n,
            RvsdgNode::Simple(Inst {
                op: Op::Call { .. }
                    | Op::CallIndirect { .. }
                    | Op::Cmp { .. }
                    | Op::Load { .. }
                    | Op::Store { .. }
                    | Op::StackAddr { .. }
                    | Op::SymAddr { .. },
                ..
            })
        )
    });
    if has_effects {
        return Ok(rvsdg);
    }

    let mut defs = HashMap::new();
    for node in &rvsdg.root.nodes {
        if let RvsdgNode::Simple(inst) = node
            && let Some(dst) = inst.dst
        {
            defs.insert(dst, inst);
        }
    }

    let ret_kind = rvsdg.ret_kind.unwrap_or(IntKind::U8);
    let mut memo = HashMap::new();
    let root_expr = build_expr(ret_vreg, &defs, &mut memo, ret_kind);

    let mut egraph = EGraph::default();
    egraph
        .parse_and_run_program(None, SM83_RULES)
        .map_err(|e| CodegenError::Egglog {
            detail: e.to_string(),
        })?;

    let (sort, val) = egraph
        .eval_expr(&root_expr)
        .map_err(|e| CodegenError::Egglog {
            detail: e.to_string(),
        })?;

    egraph
        .parse_and_run_program(None, "(run 5)")
        .map_err(|e| CodegenError::Egglog {
            detail: e.to_string(),
        })?;

    let extractor =
        Extractor::compute_costs_from_rootsorts(Some(vec![sort]), &egraph, Sm83CostModel);
    let mut dag = TermDag::default();
    let (_, term_id) = extractor
        .extract_best(&egraph, &mut dag, val)
        .ok_or_else(|| CodegenError::Egglog {
            detail: "failed to extract best term".to_string(),
        })?;

    let mut new_insts = Vec::new();
    let mut emitted = HashMap::new();
    let new_ret = emit_from_term(
        &dag,
        term_id,
        &mut rvsdg.next_vreg,
        &mut new_insts,
        &mut emitted,
        ret_kind,
    );

    rvsdg.root = Region {
        params: rvsdg.root.params,
        nodes: new_insts.into_iter().map(RvsdgNode::Simple).collect(),
        term: RegionTerm::Return { ret: Some(new_ret) },
    };
    Ok(rvsdg)
}
