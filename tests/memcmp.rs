use sangoku_test_support::{Result, ensure, harness};

fn expected(left: &[u8], right: &[u8]) -> i32 {
    match left.cmp(right) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

fn run(
    program: &harness::Program,
    entry: &str,
    left: &[u8],
    right: &[u8],
    offset: usize,
) -> Result<i32> {
    let mut e = program.emulator(entry)?;
    let lhs = 0xc100 + offset;
    let rhs = 0xc800 + offset;
    e.memory[lhs..lhs + left.len()].copy_from_slice(left);
    e.memory[rhs..rhs + right.len()].copy_from_slice(right);
    [e.c, e.b] = (lhs as u16).to_le_bytes();
    [e.e, e.d] = (rhs as u16).to_le_bytes();
    e.set_hl(0xbeef);
    e.set_sp(0xde00);
    e.write16(0xde00, program.symbols["done"]);
    let len = (left.len() as u16).to_le_bytes();
    let arguments = [len[0], len[1], 0x33, 0xaa, 0x55];
    e.memory[0xde02..0xde07].copy_from_slice(&arguments);
    e.reset_metrics();
    e.run_until(program.symbols["done"], 50_000)?;
    ensure!(e.sp() == 0xde02 && e.memory[0xde02..0xde07] == arguments);
    ensure!(
        e.written_addresses
            .iter()
            .all(|address| (0xdd00..0xde00).contains(address)),
        "comparison wrote outside its stack"
    );
    Ok(i32::from_le_bytes([e.c, e.b, e.e, e.d]))
}

fn cases(len: usize) -> Vec<(Vec<u8>, Vec<u8>)> {
    let pattern: Vec<_> = (0..len)
        .map(|i| (i as u8).wrapping_mul(37).wrapping_add(128))
        .collect();
    let mut cases = vec![(pattern.clone(), pattern.clone())];
    if len > 0 {
        for index in [0, len / 2, len - 1]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>()
        {
            for (a, b) in [(0, 255), (255, 0)] {
                let mut left = pattern.clone();
                let mut right = pattern.clone();
                left[index] = a;
                right[index] = b;
                cases.push((left, right));
            }
        }
    }
    cases
}

#[test]
fn memcmp_variants_preserve_unsigned_ordering_and_abi() -> Result<()> {
    for variant in ["size", "opt"] {
        let program = harness::assemble_tiny(
            &[
                (
                    "compare.asm",
                    harness::runtime(&format!("memcmp_{variant}"))?,
                ),
                ("stop.asm", "SECTION \"stop\", ROM0\ndone::\nnop\n".into()),
            ],
            None,
        )?;
        println!(
            "memcmp_{variant}: {} ROM bytes",
            program.size("ROM0", &["memcmp"])
        );
        for len in [0, 1, 2, 3, 4, 7, 8, 16, 255, 256, 257, 1024] {
            for (left, right) in cases(len) {
                for offset in [0, 1] {
                    ensure!(
                        run(&program, "__rust_memcmp", &left, &right, offset)?.signum()
                            == expected(&left, &right)
                    );
                }
            }
        }
        let mut e = program.emulator("__rust_memcmp")?;
        [e.c, e.b, e.e, e.d] = [0xff, 0xff, 0xfe, 0xff];
        e.memory[0xffff] = 0;
        e.memory[0xfffe] = 255;
        e.set_sp(0xde00);
        e.write16(0xde00, program.symbols["done"]);
        e.memory[0xde02..0xde04].copy_from_slice(&[0, 0]);
        e.run_until(program.symbols["done"], 128)?;
        ensure!(
            [e.c, e.b, e.e, e.d] == [0; 4],
            "zero length compared invalid pointers"
        );
    }
    Ok(())
}
