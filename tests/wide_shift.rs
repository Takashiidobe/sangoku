use sangoku_test_support::{Result, ensure, harness};

const OPS: [&str; 5] = ["shl", "ushr", "sshr", "rotl", "rotr"];
const COUNTS: [u8; 12] = [0, 1, 7, 8, 9, 31, 32, 33, 63, 64, 127, 255];

fn expected(op: usize, bits: u32, value: u128, count: u8) -> u128 {
    let mask = u128::MAX >> (128 - bits);
    let value = value & mask;
    let n = u32::from(count) % bits;
    let signed = ((value << (128 - bits)) as i128) >> (128 - bits);
    let rotl = |n: u32| {
        if n == 0 {
            value
        } else {
            ((value << n) | (value >> (bits - n))) & mask
        }
    };
    match op {
        0 => (value << n) & mask,
        1 => value >> n,
        2 => (signed >> n) as u128 & mask,
        3 => rotl(n),
        _ => rotl((bits - n) % bits),
    }
}

fn values(bits: u32) -> [u128; 4] {
    let mask = u128::MAX >> (128 - bits);
    [
        0,
        1,
        0x8000_0000_0000_0000_0000_0000_0000_0001 & mask,
        0x0123_4567_89ab_cdef_fedc_ba98_7654_3210 & mask,
    ]
}

#[test]
fn wide_shift_helpers_match_host_for_boundary_counts() -> Result<()> {
    for bits in [64u32, 128] {
        let width = (bits / 8) as usize;
        for variant in ["size", "opt"] {
            let mut sources = vec![
                (
                    "entry.asm",
                    harness::runtime(&format!("shift{bits}_{variant}"))?,
                ),
                (
                    "bit.asm",
                    harness::runtime(&format!("shift_bit{bits}_{variant}"))?,
                ),
                ("stop.asm", "SECTION \"stop\", ROM0\ndone::\nnop\n".into()),
            ];
            if variant == "opt" {
                sources.push((
                    "byte.asm",
                    harness::runtime(&format!("shift_byte{bits}_opt"))?,
                ));
            }
            let program = harness::assemble_tiny(&sources, None)?;
            let mut worst = 0;
            for (op, name) in OPS.iter().enumerate() {
                for value in values(bits) {
                    for count in COUNTS {
                        let mut e = program.emulator(&format!("__gbc_shift{bits}"))?;
                        let context = 0xdc00u16;
                        e.memory[usize::from(context)..][..width]
                            .copy_from_slice(&value.to_le_bytes()[..width]);
                        e.memory[usize::from(context) + width] = op as u8;
                        e.memory[usize::from(context) + width + 1] = count;
                        [e.c, e.b] = context.to_le_bytes();
                        e.d = 0x55;
                        e.e = 0xaa;
                        e.set_sp(0xde00);
                        e.write16(0xde00, program.symbols["done"]);
                        e.reset_metrics();
                        e.run_until(program.symbols["done"], 500_000)?;
                        let mut actual = [0u8; 16];
                        actual[..width].copy_from_slice(&e.memory[usize::from(context)..][..width]);
                        let actual = u128::from_le_bytes(actual);
                        let want = expected(op, bits, value, count);
                        ensure!(
                            actual == want,
                            "{variant}/{name}/{bits}: {value:#x} by {count} -> {actual:#x}, expected {want:#x}"
                        );
                        ensure!(e.sp() == 0xde02, "{variant}/{name}: stack unbalanced");
                        worst = worst.max(e.cycles);
                    }
                }
            }
            println!(
                "shift{bits}/{variant}: {} linked bytes; worst sampled T-cycles {worst}",
                program.size("ROM0", &[]) - 1
            );
        }
    }
    Ok(())
}
