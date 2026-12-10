use sangoku_test_support::{Result, ensure, harness};

const STACK: u16 = 0xDF00;

#[test]
fn overflow_detection_matches_host_at_boundaries() -> Result<()> {
    let program = harness::assemble_tiny(
        &[
            (
                "stop.asm",
                "SECTION \"reserved\", ROM0[$0000]\nds $100, 0\ndone::\nnop\n".into(),
            ),
            (
                "mulo16.asm",
                harness::read("runtime/integer/mulo/common/i16.asm")?,
            ),
        ],
        None,
    )?;
    let values = [
        0u16, 1, 2, 3, 127, 128, 181, 182, 255, 256, 257, 0x4000, 0x7FFF, 0x8000, 0x8001, 0xC000,
        0xFFFE, 0xFFFF,
    ];
    for lhs in values {
        for rhs in values {
            for (name, expected) in [
                ("__gbc_umul16_overflows", lhs.overflowing_mul(rhs).1),
                (
                    "__gbc_smul16_overflows",
                    (lhs as i16).overflowing_mul(rhs as i16).1,
                ),
            ] {
                let mut e = program.emulator(name)?;
                [e.c, e.b] = lhs.to_le_bytes();
                [e.e, e.d] = rhs.to_le_bytes();
                e.set_sp(STACK);
                e.write16(STACK, program.symbols["done"]);
                e.run_until(program.symbols["done"], 5000)?;
                ensure!(e.a == u8::from(expected), "{name}({lhs:#x}, {rhs:#x})");
                ensure!(e.sp() == STACK + 2, "{name}: stack pointer");
            }
        }
    }
    Ok(())
}
