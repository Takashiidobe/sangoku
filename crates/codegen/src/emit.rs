use std::fmt::Write as _;
use std::path::Path;

use sangoku_object::{Binding, Definition, MemoryRegion, Object, Section, SectionId, Symbol};

use crate::error::{CodegenError, Result};
use crate::ir::CmpCond;
use crate::regalloc::{AllocatedFn, JrCond, Reg8, Reg16, Sm83Op};

pub struct StaticItem {
    pub sym: String,
    pub bytes: Vec<u8>,
    pub relocs: Vec<(usize, String, u16)>,
}

fn emit_db_bytes(out: &mut String, bytes: &[u8]) {
    for chunk in bytes.chunks(16) {
        let _ = write!(out, "    db ");
        for (i, b) in chunk.iter().enumerate() {
            if i > 0 {
                let _ = write!(out, ", ");
            }
            let _ = write!(out, "${b:02X}");
        }
        let _ = writeln!(out);
    }
}

pub fn assembly_text(funcs: &[AllocatedFn], statics: &[StaticItem]) -> String {
    let mut out = String::new();
    let mut cmp_id = 0usize;
    for item in statics {
        let sym = &item.sym;
        let bytes = &item.bytes;
        let _ = writeln!(out, "SECTION \"{sym}\", ROM0");
        let _ = writeln!(out, "{sym}::");
        if item.relocs.is_empty() {
            emit_db_bytes(&mut out, bytes);
        } else {
            let mut relocs = item.relocs.clone();
            relocs.sort_by_key(|(off, _, _)| *off);
            let mut cursor = 0usize;
            for (off, target, addend) in relocs {
                if off > cursor && off <= bytes.len() {
                    emit_db_bytes(&mut out, &bytes[cursor..off]);
                    cursor = off;
                }
                if cursor == off && off + 2 <= bytes.len() {
                    if addend == 0 {
                        let _ = writeln!(out, "    dw {target}");
                    } else {
                        let _ = writeln!(out, "    dw {target} + {addend}");
                    }
                    cursor = off + 2;
                }
            }
            if cursor < bytes.len() {
                emit_db_bytes(&mut out, &bytes[cursor..]);
            }
        }
    }
    for func in funcs {
        emit_fn(&mut out, func, &mut cmp_id);
    }
    emit_sm83_helpers(&mut out, funcs, &mut cmp_id);
    out
}

fn emit_fn(out: &mut String, func: &AllocatedFn, cmp_id: &mut usize) {
    let _ = writeln!(out, "SECTION \"{}\", ROM0", func.symbol);
    let _ = writeln!(out, "{}::", func.symbol);
    for op in &func.ops {
        emit_op(out, op, cmp_id);
    }
}

fn emit_op(out: &mut String, op: &Sm83Op, cmp_id: &mut usize) {
    match op {
        Sm83Op::Comment(msg) => {
            let _ = writeln!(out, "    ; {msg}");
        }
        Sm83Op::Label(lbl) => {
            let _ = writeln!(out, "{lbl}:");
        }
        Sm83Op::AddSp(delta) => {
            if (-128..=127).contains(delta) {
                let _ = writeln!(out, "    add sp, {delta}");
            } else {
                let _ = writeln!(out, "    ld hl, ${:04X}", *delta as u16);
                let _ = writeln!(out, "    add hl, sp");
                let _ = writeln!(out, "    ld sp, hl");
            }
        }
        Sm83Op::Push(p) => {
            let _ = writeln!(out, "    push {}", p.name());
        }
        Sm83Op::Pop(p) => {
            let _ = writeln!(out, "    pop {}", p.name());
        }
        Sm83Op::PushAf => {
            let _ = writeln!(out, "    push af");
        }
        Sm83Op::PopAf => {
            let _ = writeln!(out, "    pop af");
        }
        Sm83Op::LdR8Imm(r, imm) => {
            let _ = writeln!(out, "    ld {}, ${imm:02X}", r.name());
        }
        Sm83Op::LdR8R8(dst, src) => {
            let _ = writeln!(out, "    ld {}, {}", dst.name(), src.name());
        }
        Sm83Op::LdR16Imm(p, imm) => {
            let _ = writeln!(out, "    ld {}, ${imm:04X}", p.name());
        }
        Sm83Op::LdR16Sym(p, sym) => {
            let _ = writeln!(out, "    ld {}, {sym}", p.name());
        }
        Sm83Op::AddAR8(r) => {
            let _ = writeln!(out, "    add a, {}", r.name());
        }
        Sm83Op::AddAImm(imm) => {
            let _ = writeln!(out, "    add a, ${imm:02X}");
        }
        Sm83Op::AdcAR8(r) => {
            let _ = writeln!(out, "    adc a, {}", r.name());
        }
        Sm83Op::AdcAImm(imm) => {
            let _ = writeln!(out, "    adc a, ${imm:02X}");
        }
        Sm83Op::SubR8(r) => {
            let _ = writeln!(out, "    sub a, {}", r.name());
        }
        Sm83Op::SbcAR8(r) => {
            let _ = writeln!(out, "    sbc a, {}", r.name());
        }
        Sm83Op::AndR8(r) => {
            let _ = writeln!(out, "    and a, {}", r.name());
        }
        Sm83Op::OrR8(r) => {
            let _ = writeln!(out, "    or a, {}", r.name());
        }
        Sm83Op::XorR8(r) => {
            let _ = writeln!(out, "    xor a, {}", r.name());
        }
        Sm83Op::AndAImm(imm) => {
            let _ = writeln!(out, "    and a, ${imm:02X}");
        }
        Sm83Op::XorAImm(imm) => {
            let _ = writeln!(out, "    xor a, ${imm:02X}");
        }
        Sm83Op::CpR8(r) => {
            let _ = writeln!(out, "    cp a, {}", r.name());
        }
        Sm83Op::IncR16(p) => {
            let _ = writeln!(out, "    inc {}", p.name());
        }
        Sm83Op::DecR16(p) => {
            let _ = writeln!(out, "    dec {}", p.name());
        }
        Sm83Op::IncR8(r) => {
            let _ = writeln!(out, "    inc {}", r.name());
        }
        Sm83Op::DecR8(r) => {
            let _ = writeln!(out, "    dec {}", r.name());
        }
        Sm83Op::SrlR8(r) => {
            let _ = writeln!(out, "    srl {}", r.name());
        }
        Sm83Op::RrR8(r) => {
            let _ = writeln!(out, "    rr {}", r.name());
        }
        Sm83Op::LdAFromPtr(p) => {
            let _ = writeln!(out, "    ld a, [{}]", p.name());
        }
        Sm83Op::LdPtrFromA(p) => {
            let _ = writeln!(out, "    ld [{}], a", p.name());
        }
        Sm83Op::LdAFromHlInc => {
            let _ = writeln!(out, "    ld a, [hl+]");
        }
        Sm83Op::AddAHl => {
            let _ = writeln!(out, "    add a, [hl]");
        }
        Sm83Op::AdcAHl => {
            let _ = writeln!(out, "    adc a, [hl]");
        }
        Sm83Op::SubAHl => {
            let _ = writeln!(out, "    sub a, [hl]");
        }
        Sm83Op::SbcAHl => {
            let _ = writeln!(out, "    sbc a, [hl]");
        }
        Sm83Op::AndAHl => {
            let _ = writeln!(out, "    and a, [hl]");
        }
        Sm83Op::OrAHl => {
            let _ = writeln!(out, "    or a, [hl]");
        }
        Sm83Op::XorAHl => {
            let _ = writeln!(out, "    xor a, [hl]");
        }
        Sm83Op::Cpl => {
            let _ = writeln!(out, "    cpl");
        }
        Sm83Op::Rla => {
            let _ = writeln!(out, "    rla");
        }
        Sm83Op::Rlca => {
            let _ = writeln!(out, "    rlca");
        }
        Sm83Op::SlaHl => {
            let _ = writeln!(out, "    sla [hl]");
        }
        Sm83Op::RlHl => {
            let _ = writeln!(out, "    rl [hl]");
        }
        Sm83Op::SrlHl => {
            let _ = writeln!(out, "    srl [hl]");
        }
        Sm83Op::SraHl => {
            let _ = writeln!(out, "    sra [hl]");
        }
        Sm83Op::RrHl => {
            let _ = writeln!(out, "    rr [hl]");
        }
        Sm83Op::Jr(lbl) => {
            let _ = writeln!(out, "    jr {lbl}");
        }
        Sm83Op::JrCond(cond, lbl) => {
            let _ = writeln!(out, "    jr {}, {lbl}", cond.name());
        }
        Sm83Op::RetCond(cond) => {
            let _ = writeln!(out, "    ret {}", cond.name());
        }
        Sm83Op::IncA => {
            let _ = writeln!(out, "    inc a");
        }
        Sm83Op::IncHl => {
            let _ = writeln!(out, "    inc hl");
        }
        Sm83Op::AddHl(p) => {
            let _ = writeln!(out, "    add hl, {}", p.name());
        }
        Sm83Op::LdHlSp(off) | Sm83Op::LdHlFrameArg(off) => {
            if *off <= 127 {
                let _ = writeln!(out, "    ld hl, sp+{off}");
            } else {
                let _ = writeln!(out, "    ld hl, ${off:04X}");
                let _ = writeln!(out, "    add hl, sp");
            }
        }
        Sm83Op::LdR8FromHl(r) => {
            let _ = writeln!(out, "    ld {}, [hl]", r.name());
        }
        Sm83Op::LdHlFromR8(r) => {
            let _ = writeln!(out, "    ld [hl], {}", r.name());
        }
        Sm83Op::CmpBool {
            cond,
            signed: _,
            lhs,
            rhs,
            dst,
        } => {
            let id = *cmp_id;
            *cmp_id += 1;
            let _ = writeln!(out, "    ld a, {}", lhs.name());
            let _ = writeln!(out, "    cp a, {}", rhs.name());
            let _ = writeln!(out, "    ld {}, $01", dst.name());
            match cond {
                CmpCond::Eq => {
                    let _ = writeln!(out, "    jr z, .cmp_true_{id}");
                }
                CmpCond::Ne => {
                    let _ = writeln!(out, "    jr nz, .cmp_true_{id}");
                }
                CmpCond::Lt => {
                    let _ = writeln!(out, "    jr c, .cmp_true_{id}");
                }
                CmpCond::Ge => {
                    let _ = writeln!(out, "    jr nc, .cmp_true_{id}");
                }
                CmpCond::Le => {
                    let _ = writeln!(out, "    jr z, .cmp_true_{id}");
                    let _ = writeln!(out, "    jr c, .cmp_true_{id}");
                }
                CmpCond::Gt => {
                    let _ = writeln!(out, "    jr z, .cmp_false_{id}");
                    let _ = writeln!(out, "    jr nc, .cmp_true_{id}");
                }
            }
            let _ = writeln!(out, ".cmp_false_{id}:");
            let _ = writeln!(out, "    ld {}, $00", dst.name());
            let _ = writeln!(out, ".cmp_true_{id}:");
        }
        Sm83Op::Cmp16Bool {
            cond,
            lhs,
            rhs,
            dst,
        } => {
            let id = *cmp_id;
            *cmp_id += 1;
            let _ = writeln!(out, "    ld a, {}", lhs.hi().name());
            let _ = writeln!(out, "    cp a, {}", rhs.hi().name());
            let _ = writeln!(out, "    jr nz, .cmp16_done_{id}");
            let _ = writeln!(out, "    ld a, {}", lhs.lo().name());
            let _ = writeln!(out, "    cp a, {}", rhs.lo().name());
            let _ = writeln!(out, ".cmp16_done_{id}:");
            let _ = writeln!(out, "    ld {}, $01", dst.name());
            match cond {
                CmpCond::Eq => {
                    let _ = writeln!(out, "    jr z, .cmp16_true_{id}");
                }
                CmpCond::Ne => {
                    let _ = writeln!(out, "    jr nz, .cmp16_true_{id}");
                }
                CmpCond::Lt => {
                    let _ = writeln!(out, "    jr c, .cmp16_true_{id}");
                }
                CmpCond::Ge => {
                    let _ = writeln!(out, "    jr nc, .cmp16_true_{id}");
                }
                CmpCond::Le => {
                    let _ = writeln!(out, "    jr z, .cmp16_true_{id}");
                    let _ = writeln!(out, "    jr c, .cmp16_true_{id}");
                }
                CmpCond::Gt => {
                    let _ = writeln!(out, "    jr z, .cmp16_false_{id}");
                    let _ = writeln!(out, "    jr nc, .cmp16_true_{id}");
                }
            }
            let _ = writeln!(out, ".cmp16_false_{id}:");
            let _ = writeln!(out, "    ld {}, $00", dst.name());
            let _ = writeln!(out, ".cmp16_true_{id}:");
        }
        Sm83Op::Shift8 {
            left,
            signed,
            dst,
            lhs,
            cnt,
        } => {
            let id = *cmp_id;
            *cmp_id += 1;
            if dst != lhs {
                let _ = writeln!(out, "    ld {}, {}", dst.name(), lhs.name());
            }
            let _ = writeln!(out, "    ld a, {}", cnt.name());
            let _ = writeln!(out, "    and a, $07");
            let _ = writeln!(out, "    jr z, .sh8_done_{id}");
            let _ = writeln!(out, ".sh8_loop_{id}:");
            if *left {
                let _ = writeln!(out, "    sla {}", dst.name());
            } else if *signed {
                let _ = writeln!(out, "    sra {}", dst.name());
            } else {
                let _ = writeln!(out, "    srl {}", dst.name());
            }
            let _ = writeln!(out, "    dec a");
            let _ = writeln!(out, "    jr nz, .sh8_loop_{id}");
            let _ = writeln!(out, ".sh8_done_{id}:");
        }
        Sm83Op::Shift16 {
            left,
            signed,
            dst,
            lhs,
            cnt,
        } => {
            let id = *cmp_id;
            *cmp_id += 1;
            if dst != lhs {
                let _ = writeln!(out, "    ld {}, {}", dst.lo().name(), lhs.lo().name());
                let _ = writeln!(out, "    ld {}, {}", dst.hi().name(), lhs.hi().name());
            }
            let _ = writeln!(out, "    ld a, {}", cnt.name());
            let _ = writeln!(out, "    and a, $0F");
            let _ = writeln!(out, "    jr z, .sh16_done_{id}");
            let _ = writeln!(out, ".sh16_loop_{id}:");
            if *left {
                let _ = writeln!(out, "    sla {}", dst.lo().name());
                let _ = writeln!(out, "    rl {}", dst.hi().name());
            } else if *signed {
                let _ = writeln!(out, "    sra {}", dst.hi().name());
                let _ = writeln!(out, "    rr {}", dst.lo().name());
            } else {
                let _ = writeln!(out, "    srl {}", dst.hi().name());
                let _ = writeln!(out, "    rr {}", dst.lo().name());
            }
            let _ = writeln!(out, "    dec a");
            let _ = writeln!(out, "    jr nz, .sh16_loop_{id}");
            let _ = writeln!(out, ".sh16_done_{id}:");
        }
        Sm83Op::MemCopyLoop { dst, src, size } => {
            let _ = writeln!(out, "    ; memcpy {size} bytes");
            for i in 0..*size {
                let _ = writeln!(out, "    ld l, {}", src.lo().name());
                let _ = writeln!(out, "    ld h, {}", src.hi().name());
                if i > 0 {
                    let _ = writeln!(out, "    ld a, l");
                    let _ = writeln!(out, "    add a, ${:02X}", i & 0xff);
                    let _ = writeln!(out, "    ld l, a");
                    let _ = writeln!(out, "    ld a, h");
                    let _ = writeln!(out, "    adc a, ${:02X}", (i >> 8) & 0xff);
                    let _ = writeln!(out, "    ld h, a");
                }
                let _ = writeln!(out, "    ld a, [hl]");
                let _ = writeln!(out, "    push af");
                let _ = writeln!(out, "    ld l, {}", dst.lo().name());
                let _ = writeln!(out, "    ld h, {}", dst.hi().name());
                if i > 0 {
                    let _ = writeln!(out, "    ld a, l");
                    let _ = writeln!(out, "    add a, ${:02X}", i & 0xff);
                    let _ = writeln!(out, "    ld l, a");
                    let _ = writeln!(out, "    ld a, h");
                    let _ = writeln!(out, "    adc a, ${:02X}", (i >> 8) & 0xff);
                    let _ = writeln!(out, "    ld h, a");
                }
                let _ = writeln!(out, "    pop af");
                let _ = writeln!(out, "    ld [hl], a");
            }
        }
        Sm83Op::Call(sym) => {
            let _ = writeln!(out, "    call {sym}");
        }
        Sm83Op::CallHl => {
            let id = *cmp_id;
            *cmp_id += 1;
            let _ = writeln!(out, "    push de");
            let _ = writeln!(out, "    ld de, .call_ret_{id}");
            let _ = writeln!(out, "    push de");
            let _ = writeln!(out, "    pop de");
            let _ = writeln!(out, "    ; indirect call via hl");
            let _ = writeln!(out, "    ld de, .call_ret_{id}");
            let _ = writeln!(out, "    push de");
            let _ = writeln!(out, "    jp hl");
            let _ = writeln!(out, ".call_ret_{id}:");
            let _ = writeln!(out, "    pop de");
        }
        Sm83Op::Jp(lbl) => {
            let _ = writeln!(out, "    jp {lbl}");
        }
        Sm83Op::JpNz(lbl) => {
            let _ = writeln!(out, "    jp nz, {lbl}");
        }
        Sm83Op::Ret => {
            let _ = writeln!(out, "    ret");
        }
    }
}

fn emit_sm83_helpers(out: &mut String, funcs: &[AllocatedFn], cmp_id: &mut usize) {
    let mut need_usat_sub8 = false;
    let mut need_usat_sub16 = false;
    let mut need_abort = false;
    let mut need_memcpy = false;
    let mut need_memmove = false;
    let mut need_memset = false;
    let mut need_ctz8 = false;
    let mut need_ctz16 = false;
    let mut wide_helpers: Vec<String> = Vec::new();
    for f in funcs {
        for op in &f.ops {
            if let Sm83Op::Call(sym) = op {
                match sym.as_str() {
                    "__sm83_usat_sub8" => need_usat_sub8 = true,
                    "__sm83_usat_sub16" => need_usat_sub16 = true,
                    "__sm83_abort" => need_abort = true,
                    "__sm83_memcpy" => need_memcpy = true,
                    "__sm83_memmove" => {
                        need_memmove = true;
                        need_memcpy = true;
                    }
                    "__sm83_memset" => need_memset = true,
                    "__sm83_ctz8" => need_ctz8 = true,
                    "__sm83_ctz16" => need_ctz16 = true,
                    other if parse_wide_helper(other).is_some() => {
                        if !wide_helpers.iter().any(|s| s == other) {
                            wide_helpers.push(other.to_string());
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    if need_usat_sub8 {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_usat_sub8", ROM0
__sm83_usat_sub8::
    sub a, b
    ret nc
    xor a, a
    ret"#
        );
    }
    if need_usat_sub16 {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_usat_sub16", ROM0
__sm83_usat_sub16::
    ld a, c
    sub a, e
    ld c, a
    ld a, b
    sbc a, d
    ld b, a
    ret nc
    ld bc, $0000
    ret"#
        );
    }
    if need_abort {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_abort", ROM0
__sm83_abort::
    rst $10"#
        );
    }
    if need_memcpy {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_memcpy", ROM0
__sm83_memcpy::
    ld hl, sp+2
    ld a, [hl+]
    ld h, [hl]
    ld l, a
.loop:
    ld a, h
    or a, l
    ret z
    ld a, [de]
    ld [bc], a
    inc de
    inc bc
    dec hl
    jr .loop"#
        );
    }
    if need_memmove {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_memmove", ROM0
__sm83_memmove::
    ld a, b
    cp a, d
    jp c, __sm83_memcpy
    jr nz, .backward
    ld a, c
    cp a, e
    jp c, __sm83_memcpy
    ret z
.backward:
    ld hl, sp+2
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    push hl
    add hl, bc
    ld b, h
    ld c, l
    pop hl
    push hl
    add hl, de
    ld d, h
    ld e, l
    pop hl
.bloop:
    ld a, h
    or a, l
    ret z
    dec bc
    dec de
    ld a, [de]
    ld [bc], a
    dec hl
    jr .bloop"#
        );
    }
    if need_memset {
        // Input: BC = dst, DE = count, [sp+2] = val (u8).
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_memset", ROM0
__sm83_memset::
    ld hl, sp+2
    ld h, [hl]
.loop:
    ld a, d
    or a, e
    ret z
    ld a, h
    ld [bc], a
    inc bc
    dec de
    jr .loop"#
        );
    }
    if need_ctz8 {
        emit_fn(out, &build_ctz_helper(8), cmp_id);
    }
    if need_ctz16 {
        emit_fn(out, &build_ctz_helper(16), cmp_id);
    }
    for sym in &wide_helpers {
        if let Some((op, bytes, signed)) = parse_wide_helper(sym) {
            let helper = build_wide_helper(sym, op, bytes, signed);
            emit_fn(out, &helper, cmp_id);
        }
    }
}

fn parse_wide_helper(sym: &str) -> Option<(&str, usize, bool)> {
    let rest = sym.strip_prefix("__sm83_")?;
    let (op, tag) = if let Some(prefix) = rest.strip_suffix("_i32") {
        (prefix, (4, true))
    } else if let Some(prefix) = rest.strip_suffix("_u32") {
        (prefix, (4, false))
    } else if let Some(prefix) = rest.strip_suffix("_i64") {
        (prefix, (8, true))
    } else if let Some(prefix) = rest.strip_suffix("_u64") {
        (prefix, (8, false))
    } else if let Some(prefix) = rest.strip_suffix("_i128") {
        (prefix, (16, true))
    } else if let Some(prefix) = rest.strip_suffix("_u128") {
        (prefix, (16, false))
    } else {
        return None;
    };
    match op {
        "add" | "sub" | "and" | "or" | "xor" | "add_ovf" | "sub_ovf" | "shl" | "shr" | "neg"
        | "not" | "eq" | "ne" | "lt" | "le" | "gt" | "ge" | "cmp" => Some((op, tag.0, tag.1)),
        _ => None,
    }
}

fn build_ctz_helper(bits: u8) -> AllocatedFn {
    let mut ops = Vec::new();
    if bits <= 8 {
        ops.push(Sm83Op::OrR8(Reg8::A));
        ops.push(Sm83Op::JrCond(JrCond::Nz, ".nonzero".to_string()));
        ops.push(Sm83Op::LdR8Imm(Reg8::A, 8));
        ops.push(Sm83Op::Ret);
        ops.push(Sm83Op::Label(".nonzero".to_string()));
        ops.push(Sm83Op::LdR8Imm(Reg8::B, 0));
        ops.push(Sm83Op::Label(".loop".to_string()));
        ops.push(Sm83Op::SrlR8(Reg8::A));
        ops.push(Sm83Op::JrCond(JrCond::C, ".done".to_string()));
        ops.push(Sm83Op::IncR8(Reg8::B));
        ops.push(Sm83Op::Jr(".loop".to_string()));
        ops.push(Sm83Op::Label(".done".to_string()));
        ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::B));
        ops.push(Sm83Op::Ret);
        AllocatedFn {
            symbol: "__sm83_ctz8".to_string(),
            ops,
        }
    } else {
        ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::B));
        ops.push(Sm83Op::OrR8(Reg8::C));
        ops.push(Sm83Op::JrCond(JrCond::Nz, ".nonzero".to_string()));
        ops.push(Sm83Op::LdR16Imm(Reg16::BC, 16));
        ops.push(Sm83Op::Ret);
        ops.push(Sm83Op::Label(".nonzero".to_string()));
        ops.push(Sm83Op::LdR8Imm(Reg8::D, 0));
        ops.push(Sm83Op::Label(".loop".to_string()));
        ops.push(Sm83Op::SrlR8(Reg8::B));
        ops.push(Sm83Op::RrR8(Reg8::C));
        ops.push(Sm83Op::JrCond(JrCond::C, ".done".to_string()));
        ops.push(Sm83Op::IncR8(Reg8::D));
        ops.push(Sm83Op::Jr(".loop".to_string()));
        ops.push(Sm83Op::Label(".done".to_string()));
        ops.push(Sm83Op::LdR8R8(Reg8::C, Reg8::D));
        ops.push(Sm83Op::LdR8Imm(Reg8::B, 0));
        ops.push(Sm83Op::Ret);
        AllocatedFn {
            symbol: "__sm83_ctz16".to_string(),
            ops,
        }
    }
}

fn build_wide_helper(sym: &str, op: &str, bytes: usize, signed: bool) -> AllocatedFn {
    let mut ops = Vec::new();
    let load_rhs_into_hl = |ops: &mut Vec<Sm83Op>, sp_off: u16| {
        ops.push(Sm83Op::LdHlSp(sp_off));
        ops.push(Sm83Op::LdAFromHlInc);
        ops.push(Sm83Op::LdR8FromHl(Reg8::H));
        ops.push(Sm83Op::LdR8R8(Reg8::L, Reg8::A));
    };
    let advance_ptrs = |ops: &mut Vec<Sm83Op>| {
        ops.push(Sm83Op::IncR16(Reg16::BC));
        ops.push(Sm83Op::IncR16(Reg16::DE));
        ops.push(Sm83Op::IncHl);
    };

    match op {
        "add" | "sub" | "and" | "or" | "xor" => {
            let (first, rest) = match op {
                "add" => (Sm83Op::AddAHl, Sm83Op::AdcAHl),
                "sub" => (Sm83Op::SubAHl, Sm83Op::SbcAHl),
                "and" => (Sm83Op::AndAHl, Sm83Op::AndAHl),
                "or" => (Sm83Op::OrAHl, Sm83Op::OrAHl),
                "xor" => (Sm83Op::XorAHl, Sm83Op::XorAHl),
                _ => unreachable!(),
            };
            load_rhs_into_hl(&mut ops, 2);
            for i in 0..bytes {
                if i > 0 {
                    advance_ptrs(&mut ops);
                }
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(if i == 0 { first.clone() } else { rest.clone() });
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
            }
            ops.push(Sm83Op::Ret);
        }
        "add_ovf" | "sub_ovf" => {
            let is_add = op == "add_ovf";
            let (first, rest) = if is_add {
                (Sm83Op::AddAHl, Sm83Op::AdcAHl)
            } else {
                (Sm83Op::SubAHl, Sm83Op::SbcAHl)
            };
            load_rhs_into_hl(&mut ops, 2);
            for i in 0..(bytes - 1) {
                if i > 0 {
                    advance_ptrs(&mut ops);
                }
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(if i == 0 { first.clone() } else { rest.clone() });
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
            }
            advance_ptrs(&mut ops);
            ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
            ops.push(rest);
            if !signed {
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
                ops.push(Sm83Op::LdR8Imm(Reg8::A, 0));
                ops.push(Sm83Op::Rla);
                ops.push(Sm83Op::IncR16(Reg16::BC));
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
                ops.push(Sm83Op::Ret);
            } else {
                ops.push(Sm83Op::PushAf);
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::LdR8R8(Reg8::D, Reg8::A));
                ops.push(Sm83Op::LdR8FromHl(Reg8::E));
                ops.push(Sm83Op::PopAf);
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
                ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
                if is_add {
                    ops.push(Sm83Op::XorR8(Reg8::D));
                    ops.push(Sm83Op::LdR8R8(Reg8::D, Reg8::A));
                    ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::H));
                    ops.push(Sm83Op::XorR8(Reg8::E));
                    ops.push(Sm83Op::AndR8(Reg8::D));
                } else {
                    ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::D));
                    ops.push(Sm83Op::XorR8(Reg8::E));
                    ops.push(Sm83Op::LdR8R8(Reg8::E, Reg8::A));
                    ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::D));
                    ops.push(Sm83Op::XorR8(Reg8::H));
                    ops.push(Sm83Op::AndR8(Reg8::E));
                }
                ops.push(Sm83Op::Rlca);
                ops.push(Sm83Op::AndAImm(1));
                ops.push(Sm83Op::IncR16(Reg16::BC));
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
                ops.push(Sm83Op::Ret);
            }
        }
        "neg" => {
            ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
            ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
            ops.push(Sm83Op::XorR8(Reg8::A));
            ops.push(Sm83Op::SubR8(Reg8::H));
            ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
            for _ in 1..bytes {
                ops.push(Sm83Op::IncR16(Reg16::BC));
                ops.push(Sm83Op::IncR16(Reg16::DE));
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
                ops.push(Sm83Op::LdR8Imm(Reg8::A, 0));
                ops.push(Sm83Op::SbcAR8(Reg8::H));
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
            }
            ops.push(Sm83Op::Ret);
        }
        "not" => {
            for i in 0..bytes {
                if i > 0 {
                    ops.push(Sm83Op::IncR16(Reg16::BC));
                    ops.push(Sm83Op::IncR16(Reg16::DE));
                }
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::Cpl);
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
            }
            ops.push(Sm83Op::Ret);
        }
        "eq" | "ne" => {
            for i in 0..bytes {
                if i > 0 {
                    ops.push(Sm83Op::IncR16(Reg16::BC));
                    ops.push(Sm83Op::IncR16(Reg16::DE));
                }
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
                ops.push(Sm83Op::LdAFromPtr(Reg16::BC));
                ops.push(Sm83Op::CpR8(Reg8::H));
                ops.push(Sm83Op::JrCond(JrCond::Nz, ".diff".to_string()));
            }
            if op == "eq" {
                ops.push(Sm83Op::LdR8Imm(Reg8::A, 1));
                ops.push(Sm83Op::Ret);
                ops.push(Sm83Op::Label(".diff".to_string()));
                ops.push(Sm83Op::XorR8(Reg8::A));
                ops.push(Sm83Op::Ret);
            } else {
                ops.push(Sm83Op::XorR8(Reg8::A));
                ops.push(Sm83Op::Ret);
                ops.push(Sm83Op::Label(".diff".to_string()));
                ops.push(Sm83Op::LdR8Imm(Reg8::A, 1));
                ops.push(Sm83Op::Ret);
            }
        }
        "lt" | "le" | "gt" | "ge" | "cmp" => {
            let off = (bytes - 1) as u16;
            ops.push(Sm83Op::LdR16Imm(Reg16::HL, off));
            ops.push(Sm83Op::AddHl(Reg16::BC));
            ops.push(Sm83Op::LdR8R8(Reg8::B, Reg8::H));
            ops.push(Sm83Op::LdR8R8(Reg8::C, Reg8::L));
            ops.push(Sm83Op::LdR16Imm(Reg16::HL, off));
            ops.push(Sm83Op::AddHl(Reg16::DE));
            ops.push(Sm83Op::LdR8R8(Reg8::D, Reg8::H));
            ops.push(Sm83Op::LdR8R8(Reg8::E, Reg8::L));
            if signed {
                ops.push(Sm83Op::LdAFromPtr(Reg16::BC));
                ops.push(Sm83Op::XorAImm(0x80));
                ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::XorAImm(0x80));
                ops.push(Sm83Op::LdR8R8(Reg8::L, Reg8::A));
                ops.push(Sm83Op::LdR8R8(Reg8::A, Reg8::H));
                ops.push(Sm83Op::CpR8(Reg8::L));
                ops.push(Sm83Op::JrCond(JrCond::Nz, ".done".to_string()));
            } else {
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
                ops.push(Sm83Op::LdAFromPtr(Reg16::BC));
                ops.push(Sm83Op::CpR8(Reg8::H));
                ops.push(Sm83Op::JrCond(JrCond::Nz, ".done".to_string()));
            }
            for _ in 0..(bytes - 1) {
                ops.push(Sm83Op::DecR16(Reg16::BC));
                ops.push(Sm83Op::DecR16(Reg16::DE));
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::LdR8R8(Reg8::H, Reg8::A));
                ops.push(Sm83Op::LdAFromPtr(Reg16::BC));
                ops.push(Sm83Op::CpR8(Reg8::H));
                ops.push(Sm83Op::JrCond(JrCond::Nz, ".done".to_string()));
            }
            ops.push(Sm83Op::Label(".done".to_string()));
            match op {
                "lt" => {
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 1));
                    ops.push(Sm83Op::RetCond(JrCond::C));
                    ops.push(Sm83Op::XorR8(Reg8::A));
                    ops.push(Sm83Op::Ret);
                }
                "le" => {
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 1));
                    ops.push(Sm83Op::RetCond(JrCond::Z));
                    ops.push(Sm83Op::RetCond(JrCond::C));
                    ops.push(Sm83Op::XorR8(Reg8::A));
                    ops.push(Sm83Op::Ret);
                }
                "gt" => {
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 0));
                    ops.push(Sm83Op::RetCond(JrCond::Z));
                    ops.push(Sm83Op::RetCond(JrCond::C));
                    ops.push(Sm83Op::IncA);
                    ops.push(Sm83Op::Ret);
                }
                "ge" => {
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 0));
                    ops.push(Sm83Op::RetCond(JrCond::C));
                    ops.push(Sm83Op::IncA);
                    ops.push(Sm83Op::Ret);
                }
                "cmp" => {
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 0));
                    ops.push(Sm83Op::RetCond(JrCond::Z));
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 0xFF));
                    ops.push(Sm83Op::RetCond(JrCond::C));
                    ops.push(Sm83Op::LdR8Imm(Reg8::A, 1));
                    ops.push(Sm83Op::Ret);
                }
                _ => unreachable!(),
            }
        }
        "shl" | "shr" => {
            let mask = ((bytes * 8) - 1) as u8;
            ops.push(Sm83Op::Push(Reg16::BC));
            for i in 0..bytes {
                if i > 0 {
                    ops.push(Sm83Op::IncR16(Reg16::BC));
                    ops.push(Sm83Op::IncR16(Reg16::DE));
                }
                ops.push(Sm83Op::LdAFromPtr(Reg16::DE));
                ops.push(Sm83Op::LdPtrFromA(Reg16::BC));
            }
            load_rhs_into_hl(&mut ops, 4);
            ops.push(Sm83Op::LdR8FromHl(Reg8::A));
            ops.push(Sm83Op::AndAImm(mask));
            ops.push(Sm83Op::Pop(Reg16::HL));
            ops.push(Sm83Op::RetCond(JrCond::Z));
            ops.push(Sm83Op::LdR8R8(Reg8::D, Reg8::A));
            ops.push(Sm83Op::Label(".loop".to_string()));
            if op == "shl" {
                ops.push(Sm83Op::Push(Reg16::HL));
                ops.push(Sm83Op::SlaHl);
                for _ in 1..bytes {
                    ops.push(Sm83Op::IncHl);
                    ops.push(Sm83Op::RlHl);
                }
            } else {
                let off = (bytes - 1) as u16;
                ops.push(Sm83Op::Push(Reg16::HL));
                ops.push(Sm83Op::LdR16Imm(Reg16::BC, off));
                ops.push(Sm83Op::AddHl(Reg16::BC));
                ops.push(if signed { Sm83Op::SraHl } else { Sm83Op::SrlHl });
                for _ in 1..bytes {
                    ops.push(Sm83Op::DecR16(Reg16::HL));
                    ops.push(Sm83Op::RrHl);
                }
            }
            ops.push(Sm83Op::Pop(Reg16::HL));
            ops.push(Sm83Op::DecR8(Reg8::D));
            ops.push(Sm83Op::JrCond(JrCond::Nz, ".loop".to_string()));
            ops.push(Sm83Op::Ret);
        }
        _ => {}
    }

    AllocatedFn {
        symbol: sym.to_string(),
        ops,
    }
}

pub fn write_object(funcs: &[AllocatedFn], path: &Path) -> Result<()> {
    let mut obj = Object::default();
    for (idx, func) in funcs.iter().enumerate() {
        let section_id = SectionId(idx as u32);
        obj.sections.push(Section {
            name: func.symbol.clone(),
            region: MemoryRegion::Rom0,
            alignment: 1,
            fixed_address: None,
            data: Vec::new(),
            size: 0,
        });
        obj.symbols.push(Symbol {
            name: func.symbol.clone(),
            binding: Binding::Global,
            definition: Definition::Section {
                section: section_id,
                offset: 0,
            },
        });
    }
    let bytes = obj.encode().map_err(|err| CodegenError::WriteFile {
        path: path.to_path_buf(),
        source: std::io::Error::other(err.to_string()),
    })?;
    std::fs::write(path, bytes).map_err(|source| CodegenError::WriteFile {
        path: path.to_path_buf(),
        source,
    })
}
