use crate::Result;
use crate::harness::{self, Program};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
pub const OPS: &[&str] = &["shl", "shr", "sar", "rol", "ror"];
const REGISTERS: &[&str] = &["b", "c", "d", "e"];
#[derive(Clone, Debug)]
pub struct Spec {
    pub op: String,
    pub width: u32,
    pub count: Option<u8>,
}
impl Spec {
    pub fn name(&self) -> String {
        format!(
            "{}{}-{}",
            self.op,
            self.width,
            self.count.map_or("var".into(), |n| n.to_string())
        )
    }
    pub fn bytes(&self) -> usize {
        self.width as usize / 8
    }
    pub fn mask(&self) -> u32 {
        if self.width == 16 { 65535 } else { u32::MAX }
    }
}
pub fn expected(s: &Spec, value: u32, count: u8) -> u32 {
    let n = u32::from(s.count.unwrap_or(count)) & (s.width - 1);
    let v = value & s.mask();
    match (s.op.as_str(), s.width) {
        ("shl", _) => v.wrapping_shl(n) & s.mask(),
        ("shr", _) => v >> n,
        ("sar", 16) => ((v as u16 as i16) >> n) as u16 as u32,
        ("sar", 32) => ((v as i32) >> n) as u32,
        ("rol", 16) => (v as u16).rotate_left(n) as u32,
        ("ror", 16) => (v as u16).rotate_right(n) as u32,
        ("rol", 32) => v.rotate_left(n),
        ("ror", 32) => v.rotate_right(n),
        _ => unreachable!(),
    }
}
fn instruction(lines: &mut String, text: impl AsRef<str>) {
    lines.push_str("    ");
    lines.push_str(text.as_ref());
    lines.push('\n');
}
fn one_bit(op: &str, regs: &[&str]) -> String {
    let mut out = String::new();
    match op {
        "shl" => {
            instruction(&mut out, format!("sla {}", regs[0]));
            for reg in &regs[1..] {
                instruction(&mut out, format!("rl {reg}"));
            }
        }
        "shr" | "sar" => {
            instruction(
                &mut out,
                format!(
                    "{} {}",
                    if op == "sar" { "sra" } else { "srl" },
                    regs.last().unwrap()
                ),
            );
            for reg in regs[..regs.len() - 1].iter().rev() {
                instruction(&mut out, format!("rr {reg}"));
            }
        }
        "rol" => {
            instruction(&mut out, format!("ld a, {}", regs.last().unwrap()));
            instruction(&mut out, "rla");
            for reg in regs {
                instruction(&mut out, format!("rl {reg}"));
            }
        }
        "ror" => {
            instruction(&mut out, format!("ld a, {}", regs[0]));
            instruction(&mut out, "rra");
            for reg in regs.iter().rev() {
                instruction(&mut out, format!("rr {reg}"));
            }
        }
        _ => unreachable!(),
    };
    out
}
fn byte_step(op: &str, regs: &[&str], k: usize) -> String {
    let mut out = String::new();
    let m = regs.len();
    if k == 0 || k == m {
        return out;
    }
    if op == "rol" || op == "ror" {
        let mut visited = vec![false; m];
        for start in 0..m {
            if visited[start] {
                continue;
            }
            instruction(&mut out, format!("ld a, {}", regs[start]));
            let mut i = start;
            loop {
                visited[i] = true;
                let j = if op == "rol" {
                    (i + m - k) % m
                } else {
                    (i + k) % m
                };
                if j == start {
                    instruction(&mut out, format!("ld {}, a", regs[i]));
                    break;
                }
                instruction(&mut out, format!("ld {}, {}", regs[i], regs[j]));
                i = j;
            }
        }
    } else if op == "shl" {
        for i in (0..m).rev() {
            instruction(
                &mut out,
                if i >= k {
                    format!("ld {}, {}", regs[i], regs[i - k])
                } else {
                    format!("ld {}, 0", regs[i])
                },
            );
        }
    } else {
        if op == "sar" {
            instruction(&mut out, format!("ld a, {}", regs[m - 1]));
            instruction(&mut out, "rlca");
            instruction(&mut out, "sbc a, a");
        }
        for i in 0..m {
            instruction(
                &mut out,
                if i + k < m {
                    format!("ld {}, {}", regs[i], regs[i + k])
                } else {
                    format!("ld {}, {}", regs[i], if op == "sar" { "a" } else { "0" })
                },
            );
        }
    }
    out
}
fn kernel(s: &Spec, variant: &str) -> Result<(String, bool)> {
    let regs = &REGISTERS[..s.bytes()];
    let mut out = String::new();
    let mut pair = false;
    if variant == "bits" || variant == "bytes" || variant == "pair" {
        let n =
            u32::from(s.count.ok_or_else(|| crate::error!("constant required"))?) & (s.width - 1);
        if variant == "pair" {
            ensure!(
                s.width == 16 && s.op == "shl",
                "pair specialization is shl16 only"
            );
            instruction(&mut out, "ld l, b");
            instruction(&mut out, "ld h, c");
            for _ in 0..n {
                instruction(&mut out, "add hl, hl");
            }
            pair = true;
        } else if variant == "bits" {
            for _ in 0..n {
                out += &one_bit(&s.op, regs);
            }
        } else {
            let (mut k, mut r) = (n as usize / 8, n % 8);
            let mut op = s.op.as_str();
            if op == "rol" || op == "ror" {
                if r > 4 {
                    k = (k + 1) % s.bytes();
                    r = 8 - r;
                    op = if op == "rol" { "ror" } else { "rol" };
                }
                out += &byte_step(&s.op, regs, k);
                for _ in 0..r {
                    out += &one_bit(op, regs);
                }
            } else {
                out += &byte_step(op, regs, k);
                let active = if op == "shl" {
                    &regs[k..]
                } else {
                    &regs[..regs.len() - k]
                };
                for _ in 0..r {
                    out += &one_bit(op, active);
                }
            }
        }
    } else {
        ensure!(
            variant == "loop" || variant == "byte-loop",
            "unknown shift variant {variant}"
        );
        if let Some(n) = s.count {
            instruction(&mut out, format!("ld a, {}", u32::from(n) & (s.width - 1)));
        } else {
            instruction(&mut out, format!("and {}", s.width - 1));
        }
        instruction(&mut out, "ld h, a");
        if variant == "byte-loop" {
            out += ".byte_check:\n";
            instruction(&mut out, "ld a, h");
            instruction(&mut out, "cp 8");
            instruction(&mut out, "jr c, .residual");
            instruction(&mut out, "sub 8");
            instruction(&mut out, "ld h, a");
            out += &byte_step(&s.op, regs, 1);
            instruction(&mut out, "jr .byte_check");
            out += ".residual:\n";
            instruction(&mut out, "ld a, h");
        }
        instruction(&mut out, "or a");
        instruction(&mut out, "jr z, .done");
        out += ".bit_loop:\n";
        out += &one_bit(&s.op, regs);
        instruction(&mut out, "dec h");
        instruction(&mut out, "jr nz, .bit_loop");
        out += ".done:\n";
    }
    Ok((out, pair))
}
fn finish(width: u32, pair: bool) -> String {
    if pair {
        "    ld a, l\n    ld b, h\n".into()
    } else if width == 16 {
        "    ld a, b\n    ld b, c\n".into()
    } else {
        "    ld a, b\n    ld b, c\n    ld c, d\n    ld d, e\n".into()
    }
}
fn sdcc_body(s: &Spec, variant: &str) -> Result<String> {
    let raw = harness::read(format!("tests/fixtures/shifts/{variant}.s"))?;
    normalized_sdcc_body(s, &raw)
}
fn normalized_sdcc_body(s: &Spec, raw: &str) -> Result<String> {
    let name = format!(
        "_{}{}_{}::",
        s.op,
        s.width,
        s.count
            .map_or("var".into(), |n| (u32::from(n) & (s.width - 1)).to_string())
    );
    let body = raw
        .split_once(&name)
        .ok_or_else(|| crate::error!("missing SDCC function {name}"))?
        .1;
    let body = body.split("\n_").next().unwrap();
    let label = regex::Regex::new(r"\b(\d+)\$")?;
    let mut lines = vec!["sdcc_native:".to_owned()];
    for line in body.lines() {
        let line = line.split(';').next().unwrap().trim();
        if line.is_empty() || line.starts_with('.') {
            continue;
        }
        let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut line = label.replace_all(&line, "sdcc_$1").replace('#', "");
        line = line
            .replace("(hl+)", "[hli]")
            .replace("(hl-)", "[hld]")
            .replace("(hl)", "[hl]");
        if let Some(args) = line.strip_prefix("ldhl ") {
            let offset = args.split(',').nth(1).unwrap().trim();
            line = format!("ld hl, sp + {offset}");
        }
        if line == "jp [hl]" {
            line = "jp hl".into();
        }
        lines.push(line);
    }
    Ok(lines.join("\n") + "\n")
}
fn sdcc_wrapper(s: &Spec) -> String {
    if s.width == 16 {
        "    ld e, b\n    ld d, c\n    call sdcc_native\n    ld a, c\n    ret\n".into()
    } else {
        let mut out="    ld e, a\n    ld hl, sp + 2\n    ld d, [hl]\n    ld a, b\n    ld b, c\n    ld c, a\n".to_owned();
        if s.count.is_none() {
            out += "    ld hl, sp + 3\n    ld a, [hl]\n    dec sp\n    ld hl, sp + 0\n    ld [hl], a\n";
        }
        out += "    call sdcc_native\n    ld a, c\n    ld c, e\n    ret\n";
        out
    }
}
fn load(s: &Spec, inline: bool) -> String {
    let mut out = "    ld hl, audit_input\n    ld b, [hl]\n    inc hl\n    ld c, [hl]\n".to_owned();
    if s.width == 32 {
        out += "    inc hl\n    ld d, [hl]\n    inc hl\n    ld e, [hl]\n";
    }
    if s.count.is_none() {
        instruction(&mut out, format!("ld a, [audit_input + {}]", s.bytes()));
    }
    if !inline && s.width == 32 {
        if s.count.is_none() {
            out +=
                "    add sp, -2\n    ld hl, sp + 1\n    ld [hl], a\n    dec hl\n    ld [hl], e\n";
        } else {
            out += "    add sp, -2\n    ld hl, sp + 0\n    ld [hl], e\n";
        }
        out += "    ld a, d\n";
    }
    out
}
fn add_live(width: u32) -> &'static str {
    if width == 16 {
        "    pop de\n    add d\n    ld c, a\n    ld a, b\n    adc e\n    ld b, a\n    ld a, c\n"
    } else {
        "    ld hl, sp + 3\n    add [hl]\n    ld e, a\n    dec hl\n    ld a, b\n    adc [hl]\n    ld b, a\n    dec hl\n    ld a, c\n    adc [hl]\n    ld c, a\n    dec hl\n    ld a, d\n    adc [hl]\n    ld d, a\n    ld a, e\n    add sp, 4\n"
    }
}
pub struct Built {
    pub program: Program,
    pub modes: Vec<&'static str>,
    pub helper: usize,
    pub caller: BTreeMap<String, usize>,
}
pub fn build(s: &Spec, variant: &str, artifacts: Option<&Path>) -> Result<Built> {
    let sdcc = variant.starts_with("sdcc-");
    let (mut source, inline) = if sdcc {
        (
            format!(
                "audit_shift::\n{}audit_shift_end::\n{}",
                sdcc_wrapper(s),
                sdcc_body(s, variant)?
            ),
            None,
        )
    } else {
        let (k, pair) = if variant == "lanes" {
            (String::new(), false)
        } else {
            kernel(s, variant)?
        };
        let flat = if variant == "lanes" {
            lane_kernel(s)?
        } else {
            k.clone() + &finish(s.width, pair)
        };
        let prep = if s.width == 32
            && variant == "lanes"
            && s.op == "shl"
            && s.count.is_some_and(|n| (u32::from(n) & 31) >= 8)
        {
            if (u32::from(s.count.unwrap()) & 31) < 16 {
                "    ld d, a\n"
            } else {
                ""
            }
        } else if s.width == 32
            && variant == "lanes"
            && (s.op == "shr" || s.op == "sar")
            && s.count.is_some_and(|n| (u32::from(n) & 31) >= 24)
        {
            "    ld hl, sp + 2\n    ld e, [hl]\n"
        } else if s.width == 32 {
            if s.count.is_none() {
                "    ld d, a\n    ld hl, sp + 2\n    ld e, [hl]\n    inc hl\n    ld a, [hl]\n"
            } else {
                "    ld d, a\n    ld hl, sp + 2\n    ld e, [hl]\n"
            }
        } else {
            ""
        };
        (
            format!("audit_shift::\n{prep}{flat}    ret\naudit_shift_end::\n"),
            Some(flat),
        )
    };
    source = "SECTION \"Shift helper\", ROM0[$1000]\n".to_owned() + &source;
    let mut callers = "SECTION \"Shift callers\", ROM0[$100]\n".to_owned();
    let mut modes = vec!["body", "call"];
    modes.push("call-live");
    if let Some(inline) = &inline {
        modes.extend(["inline", "inline-live"]);
        callers += "MACRO SHIFT_INLINE\n";
        callers += inline;
        callers += "ENDM\n";
    }
    for &mode in &modes[1..] {
        let key = mode.replace('-', "_");
        let inlined = mode.starts_with("inline");
        let live = mode.ends_with("live");
        callers += &format!("audit_{key}_start::\n");
        // save original inputs before packing outgoing stack arguments.
        if live && !inlined && s.width == 32 {
            callers += &load(s, true);
            callers += "    push bc\n    push de\n";
            if s.count.is_none() {
                callers += "    add sp, -2\n    ld hl, sp + 1\n    ld [hl], a\n    dec hl\n    ld [hl], e\n";
            } else {
                callers += "    add sp, -2\n    ld hl, sp + 0\n    ld [hl], e\n";
            }
            callers += "    ld a, d\n";
        } else {
            callers += &load(s, inlined);
            if live {
                callers += "    push bc\n";
                if s.width == 32 {
                    callers += "    push de\n";
                }
            }
        }
        callers += if inlined {
            "    SHIFT_INLINE\n"
        } else {
            "    call audit_shift\n"
        };
        if !inlined && s.width == 32 {
            callers += "    add sp, 2\n";
        }
        if live {
            callers += add_live(s.width);
        }
        callers += &format!("audit_{key}_done::\n");
    }
    callers += "SECTION \"Shift input\", WRAM0[$c100]\naudit_input::\n    ds 5\n";
    let p = harness::assemble(
        &[("helper.asm", source), ("callers.asm", callers)],
        artifacts,
    )?;
    let caller = modes[1..]
        .iter()
        .map(|m| {
            let key = m.replace('-', "_");
            (
                (*m).to_owned(),
                (p.symbols[&format!("audit_{key}_done")] - p.symbols[&format!("audit_{key}_start")])
                    as usize,
            )
        })
        .collect();
    let helper = p.size("ROM0", &["Shift helper"]);
    Ok(Built {
        program: p,
        modes,
        helper,
        caller,
    })
}
#[derive(Debug)]
pub struct Measurement {
    pub cycles: u64,
    pub peak: i32,
    pub correct: bool,
    pub actual: u32,
    pub expected: u32,
    pub changes: BTreeSet<String>,
}
pub fn run_case(
    b: &Built,
    s: &Spec,
    value: u32,
    count: u8,
    mode: &str,
    stack: u16,
    poison: u8,
) -> Result<Measurement> {
    let body = mode == "body";
    let key = mode.replace('-', "_");
    let stop = b.program.symbols[if body {
        "audit_call_done".to_owned()
    } else {
        format!("audit_{key}_done")
    }
    .as_str()];
    let entry = if body {
        "audit_shift".into()
    } else {
        format!("audit_{key}_start")
    };
    let mut e = b.program.emulator(&entry)?;
    for (i, r) in "adehl".chars().enumerate() {
        e.set_reg(r, poison.wrapping_add((i * 31) as u8));
    }
    e.f = poison & 0xF0;
    e.set_sp(stack);
    let input = value.to_le_bytes();
    e.memory[0xC100..0xC100 + s.bytes()].copy_from_slice(&input[..s.bytes()]);
    e.memory[0xC100 + s.bytes()] = count;
    let args = if s.width == 32 { 2 } else { 0 };
    if body {
        e.b = value as u8;
        e.c = (value >> 8) as u8;
        e.a = if s.width == 32 {
            (value >> 16) as u8
        } else {
            count
        };
        e.set_sp(stack - 2 - args);
        e.write16(e.sp(), stop);
        if args != 0 {
            e.memory[e.sp() as usize + 2] = (value >> 24) as u8;
            e.memory[e.sp() as usize + 3] = count;
        }
    }
    let return_sp = e.sp();
    let initial: Vec<_> = "abcdefhl".chars().map(|r| (r, e.reg(r))).collect();
    e.reset_metrics();
    e.run_until(stop, 8192)?;
    let actual = e.a as u32
        | (e.b as u32) << 8
        | if s.width == 32 {
            (e.c as u32) << 16 | (e.d as u32) << 24
        } else {
            0
        };
    let mut expected = expected(s, value, count);
    if mode.ends_with("live") {
        expected = expected.wrapping_add(value) & s.mask();
    }
    let peak = if body { 2 + args as i32 } else { 0 } + e.peak_stack_bytes;
    let restored = e.sp() == if body { stack - args } else { stack };
    let writes = e
        .written_addresses
        .iter()
        .all(|&a| stack as i32 - peak <= a as i32 && a < stack);
    let frame = !body || e.read16(return_sp) == stop;
    let argument = !body
        || args == 0
        || (e.memory[(return_sp + 2) as usize] == (value >> 24) as u8
            && e.memory[(return_sp + 3) as usize] == count);
    Ok(Measurement {
        cycles: e.cycles,
        peak,
        correct: actual == expected && restored && writes && frame && argument,
        actual,
        expected,
        changes: initial
            .into_iter()
            .filter(|(r, v)| e.reg(*r) != *v)
            .map(|(r, _)| r.to_string())
            .collect(),
    })
}

fn lane_kernel(s: &Spec) -> Result<String> {
    let n = u32::from(s.count.ok_or_else(|| crate::error!("constant required"))?) & (s.width - 1);
    let m = s.bytes();
    let regs = &["a", "b", "c", "d"][..m];
    let k = n as usize / 8;
    let mut r = n % 8;
    let mut op = s.op.as_str();
    let mut out = String::new();
    let mut byte_count = k;
    if s.op == "shl" && k == m - 1 && r > 4 {
        instruction(&mut out, "ld a, b");
        for _ in 0..8 - r {
            instruction(&mut out, "rrca");
        }
        instruction(&mut out, format!("and {}", (255u32 << r) & 255));
        instruction(&mut out, format!("ld {}, a", regs[m - 1]));
        instruction(&mut out, "xor a");
        for reg in &regs[1..m - 1] {
            instruction(&mut out, format!("ld {reg}, a"));
        }
        return Ok(out);
    }
    if (op == "rol" || op == "ror") && r > 4 {
        byte_count = (k + 1) % m;
        r = 8 - r;
        op = if op == "rol" { "ror" } else { "rol" };
    }
    if s.op == "sar" && k != 0 {
        instruction(&mut out, format!("ld a, {}", REGISTERS[m - 1]));
        instruction(&mut out, "rlca");
        instruction(&mut out, "sbc a, a");
        instruction(&mut out, "ld h, a");
    }
    let mut pending: Vec<(&str, &str)> = (0..m)
        .map(|i| {
            let source = match s.op.as_str() {
                "shl" => {
                    if i >= k {
                        REGISTERS[i - k]
                    } else {
                        "0"
                    }
                }
                "shr" | "sar" => {
                    if i + k < m {
                        REGISTERS[i + k]
                    } else if s.op == "sar" {
                        "h"
                    } else {
                        "0"
                    }
                }
                "rol" => REGISTERS[(i + m - byte_count) % m],
                _ => REGISTERS[(i + byte_count) % m],
            };
            (regs[i], source)
        })
        .filter(|(d, s)| d != s)
        .collect();
    let mut a_zero = false;
    while !pending.is_empty() {
        if let Some(index) = pending
            .iter()
            .position(|(dst, _)| !pending.iter().any(|(_, src)| dst == src))
        {
            let (dst, src) = pending.remove(index);
            if src == "0" && dst == "a" {
                instruction(&mut out, "xor a");
                a_zero = true;
            } else {
                instruction(
                    &mut out,
                    format!("ld {dst}, {}", if src == "0" && a_zero { "a" } else { src }),
                );
                if dst == "a" {
                    a_zero = false;
                }
            }
        } else {
            let register = pending[0].0;
            instruction(&mut out, format!("ld l, {register}"));
            for (_, src) in &mut pending {
                if *src == register {
                    *src = "l";
                }
            }
        }
    }
    let active = if s.op == "shl" {
        &regs[k..]
    } else if s.op == "shr" || s.op == "sar" {
        &regs[..m - k]
    } else {
        regs
    };
    if op == "shr" && active.len() == 1 && active[0] == "a" && r != 0 {
        for _ in 0..if r > 4 { 8 - r } else { r } {
            instruction(&mut out, if r > 4 { "rlca" } else { "rrca" });
        }
        instruction(&mut out, format!("and {}", 255u32 >> r));
        return Ok(out);
    }
    for _ in 0..r {
        match op {
            "shl" => {
                instruction(
                    &mut out,
                    if active[0] == "a" {
                        "add a, a".into()
                    } else {
                        format!("sla {}", active[0])
                    },
                );
                for reg in &active[1..] {
                    instruction(&mut out, format!("rl {reg}"));
                }
            }
            "shr" | "sar" => {
                instruction(
                    &mut out,
                    format!(
                        "{} {}",
                        if op == "sar" { "sra" } else { "srl" },
                        active.last().unwrap()
                    ),
                );
                for &reg in active[..active.len() - 1].iter().rev() {
                    instruction(
                        &mut out,
                        if reg == "a" {
                            "rra".into()
                        } else {
                            format!("rr {reg}")
                        },
                    );
                }
            }
            "rol" => {
                instruction(&mut out, format!("ld e, {}", regs[m - 1]));
                instruction(&mut out, "rlc e");
                instruction(&mut out, "rla");
                for reg in &regs[1..] {
                    instruction(&mut out, format!("rl {reg}"));
                }
            }
            "ror" => {
                instruction(&mut out, "ld e, a");
                instruction(&mut out, "rrc e");
                for reg in regs[1..].iter().rev() {
                    instruction(&mut out, format!("rr {reg}"));
                }
                instruction(&mut out, "rra");
            }
            _ => unreachable!(),
        }
    }
    Ok(out)
}
