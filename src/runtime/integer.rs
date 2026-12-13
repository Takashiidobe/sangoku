use super::Object;

pub(super) const OBJECTS: &[Object] = &[
    object!("sdiv8", "runtime/integer/sdiv/common/i8.asm"),
    object!("srem8", "runtime/integer/srem/common/i8.asm"),
    object!("sdiv16", "runtime/integer/sdiv/common/i16.asm"),
    object!("srem16", "runtime/integer/srem/common/i16.asm"),
    object!("div8_core", "runtime/integer/div/common/i8_core.asm"),
    object!("udiv8", "runtime/integer/udiv/common/i8.asm"),
    object!("urem8", "runtime/integer/urem/common/i8.asm"),
    object!("udiv16", "runtime/integer/udiv/common/i16.asm"),
    object!("urem16", "runtime/integer/urem/common/i16.asm"),
    object!("div16_core", "runtime/integer/div/common/i16_core.asm"),
    object!("mul8_size", "runtime/integer/mul/size/i8.asm"),
    object!("mul8_opt", "runtime/integer/mul/speed/i8.asm"),
    object!("umul8hi_size", "runtime/integer/mulhi/size/i8.asm"),
    object!("umul8hi_opt", "runtime/integer/mulhi/speed/i8.asm"),
    object!("smul8hi", "runtime/integer/mulhi/common/signed8.asm"),
    object!("mul16_size", "runtime/integer/mul/size/i16.asm"),
    object!("mul16_opt", "runtime/integer/mul/speed/i16.asm"),
    object!("mul32_size", "runtime/integer/mul/size/i32.asm"),
    object!("mul32_opt", "runtime/integer/mul/speed/i32.asm"),
    object!("umul16wide_size", "runtime/integer/mulwide/size/i16.asm"),
    object!("umul16wide_opt", "runtime/integer/mulwide/speed/i16.asm"),
    object!("smul16wide", "runtime/integer/mulwide/common/signed16.asm"),
    object!("div32_core", "runtime/integer/div/common/i32_core.asm"),
    object!("udiv32", "runtime/integer/udiv/common/i32.asm"),
    object!("urem32", "runtime/integer/urem/common/i32.asm"),
    object!("sdiv32", "runtime/integer/sdiv/common/i32.asm"),
    object!("srem32", "runtime/integer/srem/common/i32.asm"),
    object!("mulo16", "runtime/integer/mulo/common/i16.asm"),
    object!("mulo128", "runtime/integer/mulo/common/i128.asm"),
    object!("wide64", "runtime/integer/wide/common/i64.asm"),
    object!("wide128", "runtime/integer/wide/common/i128.asm"),
    object!("wide_core", "runtime/integer/wide/common/core.asm"),
    object!("usat_add8", "runtime/integer/sat/common/usat_add8.asm"),
    object!("usat_add16", "runtime/integer/sat/common/usat_add16.asm"),
    object!("usat_sub8", "runtime/integer/sat/common/usat_sub8.asm"),
    object!("usat_sub16", "runtime/integer/sat/common/usat_sub16.asm"),
    object!("wide_mul_32", "runtime/integer/wide/common/mul_32.asm"),
    object!("wide_div_u32", "runtime/integer/wide/common/div_u32.asm"),
    object!("wide_rem_u32", "runtime/integer/wide/common/rem_u32.asm"),
    object!("wide_div_i32", "runtime/integer/wide/common/div_i32.asm"),
    object!("wide_rem_i32", "runtime/integer/wide/common/rem_i32.asm"),
    object!("wide_mul_ovf_u32", "runtime/integer/wide/common/mul_ovf_u32.asm"),
    object!("wide_mul_ovf_i32", "runtime/integer/wide/common/mul_ovf_i32.asm"),
    object!("wide_add_128_size", "runtime/integer/wide/size/add_128.asm"),
    object!("wide_add_32_size", "runtime/integer/wide/size/add_32.asm"),
    object!("wide_add_64_size", "runtime/integer/wide/size/add_64.asm"),
    object!(
        "wide_add_ovf_i128_size",
        "runtime/integer/wide/size/add_ovf_i128.asm"
    ),
    object!(
        "wide_add_ovf_i32_size",
        "runtime/integer/wide/size/add_ovf_i32.asm"
    ),
    object!(
        "wide_add_ovf_i64_size",
        "runtime/integer/wide/size/add_ovf_i64.asm"
    ),
    object!(
        "wide_add_ovf_u128_size",
        "runtime/integer/wide/size/add_ovf_u128.asm"
    ),
    object!(
        "wide_add_ovf_u32_size",
        "runtime/integer/wide/size/add_ovf_u32.asm"
    ),
    object!(
        "wide_add_ovf_u64_size",
        "runtime/integer/wide/size/add_ovf_u64.asm"
    ),
    object!("wide_and_128_size", "runtime/integer/wide/size/and_128.asm"),
    object!("wide_and_32_size", "runtime/integer/wide/size/and_32.asm"),
    object!("wide_and_64_size", "runtime/integer/wide/size/and_64.asm"),
    object!(
        "wide_cmp_i128_size",
        "runtime/integer/wide/size/cmp_i128.asm"
    ),
    object!("wide_cmp_i32_size", "runtime/integer/wide/size/cmp_i32.asm"),
    object!("wide_cmp_i64_size", "runtime/integer/wide/size/cmp_i64.asm"),
    object!(
        "wide_cmp_u128_size",
        "runtime/integer/wide/size/cmp_u128.asm"
    ),
    object!("wide_cmp_u32_size", "runtime/integer/wide/size/cmp_u32.asm"),
    object!("wide_cmp_u64_size", "runtime/integer/wide/size/cmp_u64.asm"),
    object!("wide_eq_128_size", "runtime/integer/wide/size/eq_128.asm"),
    object!("wide_eq_32_size", "runtime/integer/wide/size/eq_32.asm"),
    object!("wide_eq_64_size", "runtime/integer/wide/size/eq_64.asm"),
    object!("wide_ge_i128_size", "runtime/integer/wide/size/ge_i128.asm"),
    object!("wide_ge_i32_size", "runtime/integer/wide/size/ge_i32.asm"),
    object!("wide_ge_i64_size", "runtime/integer/wide/size/ge_i64.asm"),
    object!("wide_ge_u128_size", "runtime/integer/wide/size/ge_u128.asm"),
    object!("wide_ge_u32_size", "runtime/integer/wide/size/ge_u32.asm"),
    object!("wide_ge_u64_size", "runtime/integer/wide/size/ge_u64.asm"),
    object!("wide_gt_i128_size", "runtime/integer/wide/size/gt_i128.asm"),
    object!("wide_gt_i32_size", "runtime/integer/wide/size/gt_i32.asm"),
    object!("wide_gt_i64_size", "runtime/integer/wide/size/gt_i64.asm"),
    object!("wide_gt_u128_size", "runtime/integer/wide/size/gt_u128.asm"),
    object!("wide_gt_u32_size", "runtime/integer/wide/size/gt_u32.asm"),
    object!("wide_gt_u64_size", "runtime/integer/wide/size/gt_u64.asm"),
    object!("wide_le_i128_size", "runtime/integer/wide/size/le_i128.asm"),
    object!("wide_le_i32_size", "runtime/integer/wide/size/le_i32.asm"),
    object!("wide_le_i64_size", "runtime/integer/wide/size/le_i64.asm"),
    object!("wide_le_u128_size", "runtime/integer/wide/size/le_u128.asm"),
    object!("wide_le_u32_size", "runtime/integer/wide/size/le_u32.asm"),
    object!("wide_le_u64_size", "runtime/integer/wide/size/le_u64.asm"),
    object!("wide_lt_i128_size", "runtime/integer/wide/size/lt_i128.asm"),
    object!("wide_lt_i32_size", "runtime/integer/wide/size/lt_i32.asm"),
    object!("wide_lt_i64_size", "runtime/integer/wide/size/lt_i64.asm"),
    object!("wide_lt_u128_size", "runtime/integer/wide/size/lt_u128.asm"),
    object!("wide_lt_u32_size", "runtime/integer/wide/size/lt_u32.asm"),
    object!("wide_lt_u64_size", "runtime/integer/wide/size/lt_u64.asm"),
    object!("wide_ne_128_size", "runtime/integer/wide/size/ne_128.asm"),
    object!("wide_ne_32_size", "runtime/integer/wide/size/ne_32.asm"),
    object!("wide_ne_64_size", "runtime/integer/wide/size/ne_64.asm"),
    object!("wide_neg_128_size", "runtime/integer/wide/size/neg_128.asm"),
    object!("wide_neg_32_size", "runtime/integer/wide/size/neg_32.asm"),
    object!("wide_neg_64_size", "runtime/integer/wide/size/neg_64.asm"),
    object!("wide_not_128_size", "runtime/integer/wide/size/not_128.asm"),
    object!("wide_not_32_size", "runtime/integer/wide/size/not_32.asm"),
    object!("wide_not_64_size", "runtime/integer/wide/size/not_64.asm"),
    object!("wide_or_128_size", "runtime/integer/wide/size/or_128.asm"),
    object!("wide_or_32_size", "runtime/integer/wide/size/or_32.asm"),
    object!("wide_or_64_size", "runtime/integer/wide/size/or_64.asm"),
    object!("wide_shl_128_size", "runtime/integer/wide/size/shl_128.asm"),
    object!("wide_shl_32_size", "runtime/integer/wide/size/shl_32.asm"),
    object!("wide_shl_64_size", "runtime/integer/wide/size/shl_64.asm"),
    object!(
        "wide_shr_i128_size",
        "runtime/integer/wide/size/shr_i128.asm"
    ),
    object!("wide_shr_i32_size", "runtime/integer/wide/size/shr_i32.asm"),
    object!("wide_shr_i64_size", "runtime/integer/wide/size/shr_i64.asm"),
    object!(
        "wide_shr_u128_size",
        "runtime/integer/wide/size/shr_u128.asm"
    ),
    object!("wide_shr_u32_size", "runtime/integer/wide/size/shr_u32.asm"),
    object!("wide_shr_u64_size", "runtime/integer/wide/size/shr_u64.asm"),
    object!("wide_sub_128_size", "runtime/integer/wide/size/sub_128.asm"),
    object!("wide_sub_32_size", "runtime/integer/wide/size/sub_32.asm"),
    object!("wide_sub_64_size", "runtime/integer/wide/size/sub_64.asm"),
    object!(
        "wide_sub_ovf_i128_size",
        "runtime/integer/wide/size/sub_ovf_i128.asm"
    ),
    object!(
        "wide_sub_ovf_i32_size",
        "runtime/integer/wide/size/sub_ovf_i32.asm"
    ),
    object!(
        "wide_sub_ovf_i64_size",
        "runtime/integer/wide/size/sub_ovf_i64.asm"
    ),
    object!(
        "wide_sub_ovf_u128_size",
        "runtime/integer/wide/size/sub_ovf_u128.asm"
    ),
    object!(
        "wide_sub_ovf_u32_size",
        "runtime/integer/wide/size/sub_ovf_u32.asm"
    ),
    object!(
        "wide_sub_ovf_u64_size",
        "runtime/integer/wide/size/sub_ovf_u64.asm"
    ),
    object!("wide_xor_128_size", "runtime/integer/wide/size/xor_128.asm"),
    object!("wide_xor_32_size", "runtime/integer/wide/size/xor_32.asm"),
    object!("wide_xor_64_size", "runtime/integer/wide/size/xor_64.asm"),
    object!("wide_add_128_opt", "runtime/integer/wide/speed/add_128.asm"),
    object!("wide_add_32_opt", "runtime/integer/wide/speed/add_32.asm"),
    object!("wide_add_64_opt", "runtime/integer/wide/speed/add_64.asm"),
    object!(
        "wide_add_ovf_i128_opt",
        "runtime/integer/wide/speed/add_ovf_i128.asm"
    ),
    object!(
        "wide_add_ovf_i32_opt",
        "runtime/integer/wide/speed/add_ovf_i32.asm"
    ),
    object!(
        "wide_add_ovf_i64_opt",
        "runtime/integer/wide/speed/add_ovf_i64.asm"
    ),
    object!(
        "wide_add_ovf_u128_opt",
        "runtime/integer/wide/speed/add_ovf_u128.asm"
    ),
    object!(
        "wide_add_ovf_u32_opt",
        "runtime/integer/wide/speed/add_ovf_u32.asm"
    ),
    object!(
        "wide_add_ovf_u64_opt",
        "runtime/integer/wide/speed/add_ovf_u64.asm"
    ),
    object!("wide_and_128_opt", "runtime/integer/wide/speed/and_128.asm"),
    object!("wide_and_32_opt", "runtime/integer/wide/speed/and_32.asm"),
    object!("wide_and_64_opt", "runtime/integer/wide/speed/and_64.asm"),
    object!(
        "wide_cmp_i128_opt",
        "runtime/integer/wide/speed/cmp_i128.asm"
    ),
    object!("wide_cmp_i32_opt", "runtime/integer/wide/speed/cmp_i32.asm"),
    object!("wide_cmp_i64_opt", "runtime/integer/wide/speed/cmp_i64.asm"),
    object!(
        "wide_cmp_u128_opt",
        "runtime/integer/wide/speed/cmp_u128.asm"
    ),
    object!("wide_cmp_u32_opt", "runtime/integer/wide/speed/cmp_u32.asm"),
    object!("wide_cmp_u64_opt", "runtime/integer/wide/speed/cmp_u64.asm"),
    object!("wide_eq_128_opt", "runtime/integer/wide/speed/eq_128.asm"),
    object!("wide_eq_32_opt", "runtime/integer/wide/speed/eq_32.asm"),
    object!("wide_eq_64_opt", "runtime/integer/wide/speed/eq_64.asm"),
    object!("wide_ge_i128_opt", "runtime/integer/wide/speed/ge_i128.asm"),
    object!("wide_ge_i32_opt", "runtime/integer/wide/speed/ge_i32.asm"),
    object!("wide_ge_i64_opt", "runtime/integer/wide/speed/ge_i64.asm"),
    object!("wide_ge_u128_opt", "runtime/integer/wide/speed/ge_u128.asm"),
    object!("wide_ge_u32_opt", "runtime/integer/wide/speed/ge_u32.asm"),
    object!("wide_ge_u64_opt", "runtime/integer/wide/speed/ge_u64.asm"),
    object!("wide_gt_i128_opt", "runtime/integer/wide/speed/gt_i128.asm"),
    object!("wide_gt_i32_opt", "runtime/integer/wide/speed/gt_i32.asm"),
    object!("wide_gt_i64_opt", "runtime/integer/wide/speed/gt_i64.asm"),
    object!("wide_gt_u128_opt", "runtime/integer/wide/speed/gt_u128.asm"),
    object!("wide_gt_u32_opt", "runtime/integer/wide/speed/gt_u32.asm"),
    object!("wide_gt_u64_opt", "runtime/integer/wide/speed/gt_u64.asm"),
    object!("wide_le_i128_opt", "runtime/integer/wide/speed/le_i128.asm"),
    object!("wide_le_i32_opt", "runtime/integer/wide/speed/le_i32.asm"),
    object!("wide_le_i64_opt", "runtime/integer/wide/speed/le_i64.asm"),
    object!("wide_le_u128_opt", "runtime/integer/wide/speed/le_u128.asm"),
    object!("wide_le_u32_opt", "runtime/integer/wide/speed/le_u32.asm"),
    object!("wide_le_u64_opt", "runtime/integer/wide/speed/le_u64.asm"),
    object!("wide_lt_i128_opt", "runtime/integer/wide/speed/lt_i128.asm"),
    object!("wide_lt_i32_opt", "runtime/integer/wide/speed/lt_i32.asm"),
    object!("wide_lt_i64_opt", "runtime/integer/wide/speed/lt_i64.asm"),
    object!("wide_lt_u128_opt", "runtime/integer/wide/speed/lt_u128.asm"),
    object!("wide_lt_u32_opt", "runtime/integer/wide/speed/lt_u32.asm"),
    object!("wide_lt_u64_opt", "runtime/integer/wide/speed/lt_u64.asm"),
    object!("wide_ne_128_opt", "runtime/integer/wide/speed/ne_128.asm"),
    object!("wide_ne_32_opt", "runtime/integer/wide/speed/ne_32.asm"),
    object!("wide_ne_64_opt", "runtime/integer/wide/speed/ne_64.asm"),
    object!("wide_neg_128_opt", "runtime/integer/wide/speed/neg_128.asm"),
    object!("wide_neg_32_opt", "runtime/integer/wide/speed/neg_32.asm"),
    object!("wide_neg_64_opt", "runtime/integer/wide/speed/neg_64.asm"),
    object!("wide_not_128_opt", "runtime/integer/wide/speed/not_128.asm"),
    object!("wide_not_32_opt", "runtime/integer/wide/speed/not_32.asm"),
    object!("wide_not_64_opt", "runtime/integer/wide/speed/not_64.asm"),
    object!("wide_or_128_opt", "runtime/integer/wide/speed/or_128.asm"),
    object!("wide_or_32_opt", "runtime/integer/wide/speed/or_32.asm"),
    object!("wide_or_64_opt", "runtime/integer/wide/speed/or_64.asm"),
    object!("wide_shl_128_opt", "runtime/integer/wide/speed/shl_128.asm"),
    object!("wide_shl_32_opt", "runtime/integer/wide/speed/shl_32.asm"),
    object!("wide_shl_64_opt", "runtime/integer/wide/speed/shl_64.asm"),
    object!(
        "wide_shr_i128_opt",
        "runtime/integer/wide/speed/shr_i128.asm"
    ),
    object!("wide_shr_i32_opt", "runtime/integer/wide/speed/shr_i32.asm"),
    object!("wide_shr_i64_opt", "runtime/integer/wide/speed/shr_i64.asm"),
    object!(
        "wide_shr_u128_opt",
        "runtime/integer/wide/speed/shr_u128.asm"
    ),
    object!("wide_shr_u32_opt", "runtime/integer/wide/speed/shr_u32.asm"),
    object!("wide_shr_u64_opt", "runtime/integer/wide/speed/shr_u64.asm"),
    object!("wide_sub_128_opt", "runtime/integer/wide/speed/sub_128.asm"),
    object!("wide_sub_32_opt", "runtime/integer/wide/speed/sub_32.asm"),
    object!("wide_sub_64_opt", "runtime/integer/wide/speed/sub_64.asm"),
    object!(
        "wide_sub_ovf_i128_opt",
        "runtime/integer/wide/speed/sub_ovf_i128.asm"
    ),
    object!(
        "wide_sub_ovf_i32_opt",
        "runtime/integer/wide/speed/sub_ovf_i32.asm"
    ),
    object!(
        "wide_sub_ovf_i64_opt",
        "runtime/integer/wide/speed/sub_ovf_i64.asm"
    ),
    object!(
        "wide_sub_ovf_u128_opt",
        "runtime/integer/wide/speed/sub_ovf_u128.asm"
    ),
    object!(
        "wide_sub_ovf_u32_opt",
        "runtime/integer/wide/speed/sub_ovf_u32.asm"
    ),
    object!(
        "wide_sub_ovf_u64_opt",
        "runtime/integer/wide/speed/sub_ovf_u64.asm"
    ),
    object!("wide_xor_128_opt", "runtime/integer/wide/speed/xor_128.asm"),
    object!("wide_xor_32_opt", "runtime/integer/wide/speed/xor_32.asm"),
    object!("wide_xor_64_opt", "runtime/integer/wide/speed/xor_64.asm"),
];
