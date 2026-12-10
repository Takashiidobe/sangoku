use std::fmt::Write as _;
use std::path::Path;

use sangoku_object::{Binding, Definition, MemoryRegion, Object, Section, SectionId, Symbol};

use crate::error::{CodegenError, Result};
use crate::ir::CmpCond;
use crate::regalloc::{AllocatedFn, Sm83Op};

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
        let _ = writeln!(out, "SECTION \"{}\", ROM0", func.symbol);
        let _ = writeln!(out, "{}::", func.symbol);
        for op in &func.ops {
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
                Sm83Op::Cpl => {
                    let _ = writeln!(out, "    cpl");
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
                    let id = cmp_id;
                    cmp_id += 1;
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
                    let id = cmp_id;
                    cmp_id += 1;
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
                    let id = cmp_id;
                    cmp_id += 1;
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
                    let id = cmp_id;
                    cmp_id += 1;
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
                    let id = cmp_id;
                    cmp_id += 1;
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
    }
    emit_sm83_helpers(&mut out, funcs);
    out
}

fn emit_sm83_helpers(out: &mut String, funcs: &[AllocatedFn]) {
    let mut need_udiv16 = false;
    let mut need_urem16 = false;
    let mut need_mul8 = false;
    let mut need_mul16 = false;
    let mut need_usat_sub8 = false;
    let mut need_usat_sub16 = false;
    let mut need_abort = false;
    let mut need_memcpy = false;
    let mut need_memmove = false;
    for f in funcs {
        for op in &f.ops {
            if let Sm83Op::Call(sym) = op {
                match sym.as_str() {
                    "__sm83_udiv16" => need_udiv16 = true,
                    "__sm83_urem16" => need_urem16 = true,
                    "__sm83_mul8" => need_mul8 = true,
                    "__sm83_mul16" => need_mul16 = true,
                    "__sm83_usat_sub8" => need_usat_sub8 = true,
                    "__sm83_usat_sub16" => need_usat_sub16 = true,
                    "__sm83_abort" => need_abort = true,
                    "__sm83_memcpy" => need_memcpy = true,
                    "__sm83_memmove" => {
                        need_memmove = true;
                        need_memcpy = true;
                    }
                    _ => {}
                }
            }
        }
    }
    if need_udiv16 || need_urem16 {
        // Input: BC = dividend, DE = divisor. Output: BC = quotient, HL = remainder.
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_udiv16_core", ROM0
__sm83_udiv16::
    ld hl, $0000
    ld a, 16
.loop:
    sla c
    rl b
    rl l
    rl h
    push af
    ld a, l
    sub a, e
    ld l, a
    ld a, h
    sbc a, d
    ld h, a
    jr nc, .ge
    ld a, l
    add a, e
    ld l, a
    ld a, h
    adc a, d
    ld h, a
    pop af
    jr .next
.ge:
    pop af
    inc c
.next:
    dec a
    jr nz, .loop
    ret
SECTION "__sm83_urem16", ROM0
__sm83_urem16::
    call __sm83_udiv16
    ld b, h
    ld c, l
    ret"#
        );
    }
    if need_mul8 {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_mul8", ROM0
__sm83_mul8::
    ld c, a
    xor a, a
    ld d, 8
.loop:
    srl c
    jr nc, .skip
    add a, b
.skip:
    sla b
    dec d
    jr nz, .loop
    ret"#
        );
    }
    if need_mul16 {
        let _ = writeln!(
            out,
            r#"SECTION "__sm83_mul16", ROM0
__sm83_mul16::
    ld hl, $0000
    ld a, 16
.loop:
    srl d
    rr e
    jr nc, .skip
    add hl, bc
.skip:
    sla c
    rl b
    dec a
    jr nz, .loop
    ld b, h
    ld c, l
    ret"#
        );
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
    ld a, $01
    halt
    jr __sm83_abort"#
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
