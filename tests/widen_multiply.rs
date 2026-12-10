use sangoku_test_support::{Result, ensure, harness};

fn pairs() -> [(u16, u16); 9] {
    [
        (0, 0xffff),
        (0xffff, 0),
        (1, 1),
        (0xffff, 0xffff),
        (0x8000, 0xffff),
        (0x8000, 0x8000),
        (0x7fff, 2),
        (0x1234, 0xabcd),
        (0xff00, 0x0101),
    ]
}

#[test]
fn widening_helpers_produce_full_signed_and_unsigned_products() -> Result<()> {
    for variant in ["size", "opt"] {
        for signed in [false, true] {
            let mut sources = vec![(
                "unsigned.asm",
                harness::runtime(&format!("umul16wide_{variant}"))?,
            )];
            if signed {
                sources.push(("signed.asm", harness::runtime("smul16wide")?));
            }
            sources.push(("stop.asm", "SECTION \"stop\", ROM0\ndone::\nnop\n".into()));
            let program = harness::assemble_tiny(&sources, None)?;
            let mut costs = vec![];
            for (lhs, rhs) in pairs() {
                let mut e = program.emulator(if signed {
                    "__gbc_smul16wide"
                } else {
                    "__gbc_umul16wide"
                })?;
                [e.b, e.c] = lhs.to_le_bytes();
                e.a = rhs as u8;
                e.d = 0x55;
                e.e = 0xaa;
                e.set_hl(0xbeef);
                e.set_sp(0xde00);
                e.write16(0xde00, program.symbols["done"]);
                let args = [(rhs >> 8) as u8, 0x12, 0x34];
                e.memory[0xde02..0xde05].copy_from_slice(&args);
                e.reset_metrics();
                e.run_until(program.symbols["done"], 4096)?;
                let actual = u32::from_le_bytes([e.a, e.b, e.c, e.d]);
                let expected = if signed {
                    (i32::from(lhs as i16) * i32::from(rhs as i16)) as u32
                } else {
                    u32::from(lhs) * u32::from(rhs)
                };
                ensure!(
                    actual == expected,
                    "{variant}/{signed}: {lhs:#x} * {rhs:#x} -> {actual:#x}, expected {expected:#x}"
                );
                ensure!(e.sp() == 0xde02 && e.memory[0xde02..0xde05] == args);
                ensure!(e.peak_stack_bytes == if signed { 8 } else { 0 });
                ensure!(
                    e.written_addresses
                        .iter()
                        .all(|address| (0xddf8..0xde00).contains(address))
                );
                costs.push(e.cycles);
            }
            println!(
                "widen16/{variant}/signed={signed}: {} linked bytes; T-cycles {costs:?}",
                program.size("ROM0", &[]) - 1
            );
        }
    }
    Ok(())
}
