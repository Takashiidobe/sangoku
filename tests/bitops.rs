use sangoku_test_support::{Result, ensure, harness};

fn values(width: u32) -> Vec<u32> {
    let mask = u32::MAX >> (32 - width);
    let mut values = vec![
        0,
        mask,
        0x55555555 & mask,
        0xaaaaaaaa & mask,
        0x12345678 & mask,
    ];
    values.extend((0..width).map(|bit| 1 << bit));
    values.sort_unstable();
    values.dedup();
    values
}

fn expected(op: &str, width: u32, value: u32) -> u32 {
    match op {
        "clz" => value.leading_zeros() - (32 - width),
        "ctz" => value.trailing_zeros().min(width),
        _ => value.reverse_bits() >> (32 - width),
    }
}

fn run(
    program: &harness::Program,
    entry: &str,
    width: u32,
    value: u32,
    result_width: u32,
) -> Result<(u32, u64, i32)> {
    let mut e = program.emulator(entry)?;
    let input = value.to_le_bytes();
    [e.a, e.b, e.c, e.d, e.e] = [0xa5, 0x11, 0x22, 0x55, 0xaa];
    match width {
        8 => e.a = input[0],
        16 => [e.c, e.b] = [input[0], input[1]],
        _ => [e.c, e.b, e.e, e.d] = input,
    }
    e.set_hl(0xbeef);
    e.set_sp(0xde00);
    e.write16(0xde00, program.symbols["done"]);
    let arguments = [0x56, 0x12, 0x34];
    e.memory[0xde02..0xde05].copy_from_slice(&arguments);
    e.reset_metrics();
    e.run_until(program.symbols["done"], 4096)?;
    ensure!(
        e.sp() == 0xde02 && e.memory[0xde02..0xde05] == arguments,
        "{entry}: stack/arguments changed"
    );
    ensure!(
        e.written_addresses
            .iter()
            .all(|address| (0xdd00..0xde00).contains(address)),
        "{entry}: non-stack write"
    );
    Ok((
        match result_width {
            8 => u32::from(e.a),
            16 => u32::from(u16::from_le_bytes([e.c, e.b])),
            _ => u32::from_le_bytes([e.c, e.b, e.e, e.d]),
        },
        e.cycles,
        e.peak_stack_bytes,
    ))
}

#[test]
fn native_bit_variants_match_zero_single_bits_and_patterns() -> Result<()> {
    for op in ["clz", "ctz", "bitrev"] {
        for width in [8, 16, 32] {
            for variant in ["size", "opt"] {
                let mut sources = vec![(
                    "entry.asm",
                    harness::runtime(&format!("{op}{width}_{variant}"))?,
                )];
                if op == "bitrev" {
                    sources.push((
                        "byte.asm",
                        harness::runtime(&format!("bitrev_byte_{variant}"))?,
                    ));
                } else if variant == "opt" {
                    sources.push(("byte.asm", harness::runtime(&format!("{op}_byte_opt"))?));
                }
                sources.push(("stop.asm", "SECTION \"stop\", ROM0\ndone::\nnop\n".into()));
                let program = harness::assemble_tiny(&sources, None)?;
                let mut costs = std::collections::BTreeMap::new();
                let mut peak = 0;
                for value in values(width) {
                    let (actual, cycles, stack) =
                        run(&program, &format!("__gbc_{op}{width}"), width, value, width)?;
                    ensure!(
                        actual == expected(op, width, value),
                        "{op}{width}/{variant}: {value:#x} -> {actual:#x}"
                    );
                    ensure!(stack <= 2 && (stack == 0 || variant == "opt" || op == "bitrev"));
                    peak = peak.max(stack);
                    costs.insert(value, cycles);
                }
                let mask = u32::MAX >> (32 - width);
                println!(
                    "{op}{width}_{variant}: {} linked bytes; T-cycles zero/one/msb/all={}/{}/{}/{}; extra stack {peak}",
                    program.size("ROM0", &[]) - 1,
                    costs[&0],
                    costs[&1],
                    costs[&(1 << (width - 1))],
                    costs[&mask]
                );
            }
        }
    }
    Ok(())
}
