use sangoku_test_support::{Result, ensure, harness};
use std::collections::HashMap;
use std::collections::hash_map::Entry;

fn sext(value: u128, bits: u32) -> i128 {
    ((value << (128 - bits)) as i128) >> (128 - bits)
}

fn test_values(bits: u32) -> Vec<u128> {
    let mask = u128::MAX >> (128 - bits);
    let min = 1u128 << (bits - 1);
    [
        0,
        1,
        0xff,
        0x100,
        0x1234_5678,
        0x0123_4567_89ab_cdef_fedc_ba98_7654_3210,
        min,
        min - 1,
        mask,
    ]
    .into_iter()
    .map(|v| v & mask)
    .collect()
}

macro_rules! get_program {
    ($cache:expr, $obj:expr) => {{
        match $cache.entry($obj.to_string()) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(harness::assemble_tiny(
                &[
                    ("entry.asm", harness::runtime($obj)?),
                    ("stop.asm", "SECTION \"stop\", ROM0\ndone::\nnop\n".into()),
                ],
                None,
            )?),
        }
    }};
}

#[test]
fn wide_size_and_speed_helpers_match_host() -> Result<()> {
    let dst = 0xdc00u16;
    let lhs = 0xdc20u16;
    let rhs = 0xdc40u16;
    let mut cache = HashMap::new();

    for variant in ["size", "opt"] {
        for (bits, tag, signed) in [
            (32u32, "u32", false),
            (32, "i32", true),
            (64, "u64", false),
            (64, "i64", true),
            (128, "u128", false),
            (128, "i128", true),
        ] {
            let width = (bits / 8) as usize;
            let mask = u128::MAX >> (128 - bits);
            let vals = test_values(bits);

            let run_bin = |cache: &mut HashMap<String, _>,
                           op: &str,
                           obj_suffix: &str,
                           a: u128,
                           b: u128|
             -> Result<u128> {
                let sym = format!("__sm83_{op}_{tag}");
                let obj = format!("wide_{op}_{obj_suffix}_{variant}");
                let program = get_program!(cache, &obj);
                let mut e = program.emulator(&sym)?;
                e.memory[usize::from(lhs)..][..width].copy_from_slice(&a.to_le_bytes()[..width]);
                e.memory[usize::from(rhs)..][..width].copy_from_slice(&b.to_le_bytes()[..width]);
                [e.b, e.c] = dst.to_be_bytes();
                [e.d, e.e] = lhs.to_be_bytes();
                e.set_sp(0xddfe);
                e.write16(0xddfe, program.symbols["done"]);
                e.write16(0xde00, rhs);
                e.run_until(program.symbols["done"], 200_000)?;
                ensure!(e.sp() == 0xde00, "{sym}/{variant}: stack unbalanced");
                let mut out = [0u8; 16];
                out[..width].copy_from_slice(&e.memory[usize::from(dst)..][..width]);
                Ok(u128::from_le_bytes(out))
            };

            let run_ovf = |cache: &mut HashMap<String, _>,
                           op: &str,
                           a: u128,
                           b: u128|
             -> Result<(u128, u8)> {
                let sym = format!("__sm83_{op}_{tag}");
                let obj = format!("wide_{op}_{tag}_{variant}");
                let program = get_program!(cache, &obj);
                let mut e = program.emulator(&sym)?;
                e.memory[usize::from(lhs)..][..width].copy_from_slice(&a.to_le_bytes()[..width]);
                e.memory[usize::from(rhs)..][..width].copy_from_slice(&b.to_le_bytes()[..width]);
                [e.b, e.c] = dst.to_be_bytes();
                [e.d, e.e] = lhs.to_be_bytes();
                e.set_sp(0xddfe);
                e.write16(0xddfe, program.symbols["done"]);
                e.write16(0xde00, rhs);
                e.run_until(program.symbols["done"], 200_000)?;
                ensure!(e.sp() == 0xde00, "{sym}/{variant}: stack unbalanced");
                let mut out = [0u8; 16];
                out[..width].copy_from_slice(&e.memory[usize::from(dst)..][..width]);
                let ovf = e.memory[usize::from(dst) + width];
                Ok((u128::from_le_bytes(out), ovf))
            };

            let run_cmp = |cache: &mut HashMap<String, _>,
                           op: &str,
                           obj_suffix: &str,
                           a: u128,
                           b: u128|
             -> Result<u8> {
                let sym = format!("__sm83_{op}_{tag}");
                let obj = format!("wide_{op}_{obj_suffix}_{variant}");
                let program = get_program!(cache, &obj);
                let mut e = program.emulator(&sym)?;
                e.memory[usize::from(lhs)..][..width].copy_from_slice(&a.to_le_bytes()[..width]);
                e.memory[usize::from(rhs)..][..width].copy_from_slice(&b.to_le_bytes()[..width]);
                [e.b, e.c] = lhs.to_be_bytes();
                [e.d, e.e] = rhs.to_be_bytes();
                e.set_sp(0xde00);
                e.write16(0xde00, program.symbols["done"]);
                e.run_until(program.symbols["done"], 200_000)?;
                ensure!(e.sp() == 0xde02, "{sym}/{variant}: stack unbalanced");
                Ok(e.a)
            };

            let run_un = |cache: &mut HashMap<String, _>, op: &str, a: u128| -> Result<u128> {
                let sym = format!("__sm83_{op}_{tag}");
                let obj = format!("wide_{op}_{bits}_{variant}");
                let program = get_program!(cache, &obj);
                let mut e = program.emulator(&sym)?;
                e.memory[usize::from(lhs)..][..width].copy_from_slice(&a.to_le_bytes()[..width]);
                [e.b, e.c] = dst.to_be_bytes();
                [e.d, e.e] = lhs.to_be_bytes();
                e.set_sp(0xde00);
                e.write16(0xde00, program.symbols["done"]);
                e.run_until(program.symbols["done"], 200_000)?;
                ensure!(e.sp() == 0xde02, "{sym}/{variant}: stack unbalanced");
                let mut out = [0u8; 16];
                out[..width].copy_from_slice(&e.memory[usize::from(dst)..][..width]);
                Ok(u128::from_le_bytes(out))
            };

            let pairs = [
                (vals[0], vals[0]),
                (vals[0], vals[1]),
                (vals[1], vals[0]),
                (vals[2], vals[1]),
                (vals[5], vals[4]),
                (vals[6], vals[1]),
                (vals[7], vals[1]),
                (vals[8], vals[1]),
                (vals[8], vals[8]),
            ];
            for &(a, b) in &pairs {
                if !signed {
                    let got = run_bin(&mut cache, "add", &bits.to_string(), a, b)?;
                    let want = a.wrapping_add(b) & mask;
                    ensure!(
                        got == want,
                        "add/{bits}/{variant}: {a:#x} + {b:#x} = {got:#x}, want {want:#x}"
                    );
                    ensure!(
                        run_bin(&mut cache, "sub", &bits.to_string(), a, b)?
                            == a.wrapping_sub(b) & mask
                    );
                    ensure!(run_bin(&mut cache, "and", &bits.to_string(), a, b)? == (a & b));
                    ensure!(run_bin(&mut cache, "or", &bits.to_string(), a, b)? == (a | b));
                    ensure!(run_bin(&mut cache, "xor", &bits.to_string(), a, b)? == (a ^ b));
                    ensure!(
                        run_cmp(&mut cache, "eq", &bits.to_string(), a, b)? == u8::from(a == b)
                    );
                    ensure!(
                        run_cmp(&mut cache, "ne", &bits.to_string(), a, b)? == u8::from(a != b)
                    );
                }

                let (sum, add_ovf) = if signed {
                    let (sa, sb) = (sext(a, bits), sext(b, bits));
                    let (r, o) = match bits {
                        32 => {
                            let (r, o) = (sa as i32).overflowing_add(sb as i32);
                            (r as u32 as u128, o)
                        }
                        64 => {
                            let (r, o) = (sa as i64).overflowing_add(sb as i64);
                            (r as u64 as u128, o)
                        }
                        _ => {
                            let (r, o) = sa.overflowing_add(sb);
                            (r as u128, o)
                        }
                    };
                    (r, u8::from(o))
                } else {
                    let sum = a.wrapping_add(b);
                    let ovf = u8::from(a > mask - b);
                    (sum & mask, ovf)
                };
                ensure!(
                    run_ovf(&mut cache, "add_ovf", a, b)? == (sum, add_ovf),
                    "add_ovf/{tag}/{variant}: {a:#x}, {b:#x}"
                );

                let (diff, sub_ovf) = if signed {
                    let (sa, sb) = (sext(a, bits), sext(b, bits));
                    let (r, o) = match bits {
                        32 => {
                            let (r, o) = (sa as i32).overflowing_sub(sb as i32);
                            (r as u32 as u128, o)
                        }
                        64 => {
                            let (r, o) = (sa as i64).overflowing_sub(sb as i64);
                            (r as u64 as u128, o)
                        }
                        _ => {
                            let (r, o) = sa.overflowing_sub(sb);
                            (r as u128, o)
                        }
                    };
                    (r, u8::from(o))
                } else {
                    (a.wrapping_sub(b) & mask, u8::from(a < b))
                };
                ensure!(
                    run_ovf(&mut cache, "sub_ovf", a, b)? == (diff, sub_ovf),
                    "sub_ovf/{tag}/{variant}: {a:#x}, {b:#x}"
                );

                let (lt, le, gt, ge, cmp) = if signed {
                    let (sa, sb) = (sext(a, bits), sext(b, bits));
                    (
                        u8::from(sa < sb),
                        u8::from(sa <= sb),
                        u8::from(sa > sb),
                        u8::from(sa >= sb),
                        match sa.cmp(&sb) {
                            std::cmp::Ordering::Less => 0xffu8,
                            std::cmp::Ordering::Equal => 0u8,
                            std::cmp::Ordering::Greater => 1u8,
                        },
                    )
                } else {
                    (
                        u8::from(a < b),
                        u8::from(a <= b),
                        u8::from(a > b),
                        u8::from(a >= b),
                        match a.cmp(&b) {
                            std::cmp::Ordering::Less => 0xffu8,
                            std::cmp::Ordering::Equal => 0u8,
                            std::cmp::Ordering::Greater => 1u8,
                        },
                    )
                };
                ensure!(run_cmp(&mut cache, "lt", tag, a, b)? == lt);
                ensure!(run_cmp(&mut cache, "le", tag, a, b)? == le);
                ensure!(run_cmp(&mut cache, "gt", tag, a, b)? == gt);
                ensure!(run_cmp(&mut cache, "ge", tag, a, b)? == ge);
                ensure!(run_cmp(&mut cache, "cmp", tag, a, b)? == cmp);
            }

            if !signed {
                for &a in &vals {
                    ensure!(run_un(&mut cache, "neg", a)? == (0u128.wrapping_sub(a) & mask));
                    ensure!(run_un(&mut cache, "not", a)? == ((!a) & mask));
                }
            }

            for &a in &[vals[5], vals[6], vals[8]] {
                for shift in [0u128, 1, 7, 8, (bits - 1) as u128] {
                    if !signed {
                        ensure!(
                            run_bin(&mut cache, "shl", &bits.to_string(), a, shift)?
                                == ((a << (shift as u32)) & mask)
                        );
                    }
                    let want_shr = if signed {
                        ((sext(a, bits) >> (shift as u32)) as u128) & mask
                    } else {
                        a >> (shift as u32)
                    };
                    ensure!(run_bin(&mut cache, "shr", tag, a, shift)? == want_shr);
                }
            }
        }
    }
    Ok(())
}

#[test]
fn wide_float_helpers_match_host() -> Result<()> {
    let dst = 0xdc00u16;
    let lhs = 0xdc20u16;
    let rhs = 0xdc40u16;

    let check_bin = |objs: &[&str], sym: &str, a: &[u8], b: &[u8], want: &[u8]| -> Result<()> {
        let mut inputs: Vec<(String, String)> = objs
            .iter()
            .enumerate()
            .map(|(i, obj)| Ok((format!("o{i}.asm"), harness::runtime(obj)?)))
            .collect::<Result<_>>()?;
        inputs.push(("stop.asm".into(), "SECTION \"stop\", ROM0\ndone::\nnop\n".into()));
        let refs: Vec<(&str, String)> = inputs.iter().map(|(n, s)| (n.as_str(), s.clone())).collect();
        let program = harness::assemble_tiny(&refs, None)?;
        let mut e = program.emulator(sym)?;
        e.memory[usize::from(lhs)..][..a.len()].copy_from_slice(a);
        e.memory[usize::from(rhs)..][..b.len()].copy_from_slice(b);
        [e.b, e.c] = dst.to_be_bytes();
        [e.d, e.e] = lhs.to_be_bytes();
        e.set_sp(0xddfe);
        e.write16(0xddfe, program.symbols["done"]);
        e.write16(0xde00, rhs);
        e.run_until(program.symbols["done"], 400_000)?;
        ensure!(e.sp() == 0xde00, "{sym}: stack unbalanced");
        let got = &e.memory[usize::from(dst)..][..want.len()];
        ensure!(got == want, "{sym}: got {got:02x?}, want {want:02x?}");
        Ok(())
    };
    let check_cmp = |objs: &[&str], sym: &str, a: &[u8], b: &[u8], want: u8| -> Result<()> {
        let mut inputs: Vec<(String, String)> = objs
            .iter()
            .enumerate()
            .map(|(i, obj)| Ok((format!("o{i}.asm"), harness::runtime(obj)?)))
            .collect::<Result<_>>()?;
        inputs.push(("stop.asm".into(), "SECTION \"stop\", ROM0\ndone::\nnop\n".into()));
        let refs: Vec<(&str, String)> = inputs.iter().map(|(n, s)| (n.as_str(), s.clone())).collect();
        let program = harness::assemble_tiny(&refs, None)?;
        let mut e = program.emulator(sym)?;
        e.memory[usize::from(lhs)..][..a.len()].copy_from_slice(a);
        e.memory[usize::from(rhs)..][..b.len()].copy_from_slice(b);
        [e.b, e.c] = lhs.to_be_bytes();
        [e.d, e.e] = rhs.to_be_bytes();
        e.set_sp(0xde00);
        e.write16(0xde00, program.symbols["done"]);
        e.run_until(program.symbols["done"], 400_000)?;
        ensure!(e.sp() == 0xde02, "{sym}: stack unbalanced");
        ensure!(e.a == want, "{sym}: got {}, want {want}", e.a);
        Ok(())
    };

    // f64: 1.0 + 2.0 == 3.0
    check_cmp(&["wide_eq_f64", "softfloat64"], "__sm83_eq_f64", &3.0f64.to_le_bytes(), &3.0f64.to_le_bytes(), 1)?;
    check_bin(&["wide_add_f64", "softfloat64"], "__sm83_add_f64", &1.0f64.to_le_bytes(), &2.0f64.to_le_bytes(), &3.0f64.to_le_bytes())?;

    // f128: 1.0=0x3fff0000..., 2.0=0x40000000..., 3.0=0x40008000...
    let mut f128_1 = [0u8; 16];
    f128_1[14..16].copy_from_slice(&0x3fffu16.to_le_bytes());
    let mut f128_2 = [0u8; 16];
    f128_2[14..16].copy_from_slice(&0x4000u16.to_le_bytes());
    let mut f128_3 = [0u8; 16];
    f128_3[13] = 0x80;
    f128_3[14..16].copy_from_slice(&0x4000u16.to_le_bytes());
    check_bin(&["wide_add_f128", "softfloat128"], "__sm83_add_f128", &f128_1, &f128_2, &f128_3)?;
    check_cmp(&["wide_eq_f128", "softfloat128"], "__sm83_eq_f128", &f128_3, &f128_3, 1)?;

    // i32/u32 mul_ovf: i32::MAX * 2 == (-2, true), u32::MAX * 2 == (u32::MAX - 1, true)
    let mut check_ovf = |objs: &[&str], sym: &str, a: u32, b: u32, want_val: u32, want_ovf: u8| -> Result<()> {
        let mut inputs: Vec<(String, String)> = objs
            .iter()
            .enumerate()
            .map(|(i, obj)| Ok((format!("o{i}.asm"), harness::runtime(obj)?)))
            .collect::<Result<_>>()?;
        inputs.push(("stop.asm".into(), "SECTION \"stop\", ROM0\ndone::\nnop\n".into()));
        let refs: Vec<(&str, String)> = inputs.iter().map(|(n, s)| (n.as_str(), s.clone())).collect();
        let program = harness::assemble_tiny(&refs, None)?;
        let mut e = program.emulator(sym)?;
        e.memory[usize::from(lhs)..][..4].copy_from_slice(&a.to_le_bytes());
        e.memory[usize::from(rhs)..][..4].copy_from_slice(&b.to_le_bytes());
        [e.b, e.c] = dst.to_be_bytes();
        [e.d, e.e] = lhs.to_be_bytes();
        e.set_sp(0xddfe);
        e.write16(0xddfe, program.symbols["done"]);
        e.write16(0xde00, rhs);
        e.run_until(program.symbols["done"], 400_000)?;
        ensure!(e.sp() == 0xde00, "{sym}: stack unbalanced");
        let got_val = u32::from_le_bytes(e.memory[usize::from(dst)..][..4].try_into().unwrap());
        let got_ovf = e.memory[usize::from(dst) + 4];
        ensure!((got_val, got_ovf) == (want_val, want_ovf), "{sym}: got ({got_val:#x}, {got_ovf}), want ({want_val:#x}, {want_ovf})");
        Ok(())
    };
    check_ovf(&["wide_mul_ovf_i32", "wide64", "wide_core"], "__sm83_mul_ovf_i32", i32::MAX as u32, 2, (-2i32) as u32, 1)?;
    check_ovf(&["wide_mul_ovf_u32", "wide64", "wide_core"], "__sm83_mul_ovf_u32", u32::MAX, 2, u32::MAX.wrapping_mul(2), 1)?;

    Ok(())
}
