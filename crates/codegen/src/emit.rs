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
            if *size == 1 {
                let _ = writeln!(out, "    ld a, [{}]", src.name());
                let _ = writeln!(out, "    ld [{}], a", dst.name());
            } else if *size >= 2 {
                let id = *cmp_id;
                *cmp_id += 1;
                let _ = writeln!(out, "    push bc");
                let _ = writeln!(out, "    push de");
                let _ = writeln!(out, "    ld h, {}", src.hi().name());
                let _ = writeln!(out, "    ld l, {}", src.lo().name());
                if *dst != Reg16::DE {
                    let _ = writeln!(out, "    ld d, {}", dst.hi().name());
                    let _ = writeln!(out, "    ld e, {}", dst.lo().name());
                }
                if *size <= 255 {
                    let _ = writeln!(out, "    ld b, ${:02X}", *size);
                    let _ = writeln!(out, ".mc_loop_{id}:");
                    let _ = writeln!(out, "    ld a, [hli]");
                    let _ = writeln!(out, "    ld [de], a");
                    let _ = writeln!(out, "    inc de");
                    let _ = writeln!(out, "    dec b");
                    let _ = writeln!(out, "    jr nz, .mc_loop_{id}");
                } else {
                    let _ = writeln!(out, "    ld bc, ${:04X}", *size);
                    let _ = writeln!(out, ".mc_loop_{id}:");
                    let _ = writeln!(out, "    ld a, [hli]");
                    let _ = writeln!(out, "    ld [de], a");
                    let _ = writeln!(out, "    inc de");
                    let _ = writeln!(out, "    dec bc");
                    let _ = writeln!(out, "    ld a, b");
                    let _ = writeln!(out, "    or a, c");
                    let _ = writeln!(out, "    jr nz, .mc_loop_{id}");
                }
                let _ = writeln!(out, "    pop de");
                let _ = writeln!(out, "    pop bc");
            }
        }
        Sm83Op::Call(sym) => {
            let _ = writeln!(out, "    call {sym}");
        }
        Sm83Op::CallHl => {
            let _ = writeln!(out, "    call __gbc_call_hl");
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
