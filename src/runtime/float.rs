use super::Object;

pub(super) const OBJECTS: &[Object] = &[
    object!("f32_state", "runtime/float/shared/common/f32/state.asm"),
    object!(
        "sf_shr1s",
        "runtime/float/shared/common/f32/sf_shr1s.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_shr1",
        "runtime/float/shared/common/f32/sf_shr1.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_shl1",
        "runtime/float/shared/common/f32/sf_shl1.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_dec16",
        "runtime/float/shared/common/f32/sf_dec16.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_inc_e",
        "runtime/float/shared/common/f32/sf_inc_e.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_dec_e",
        "runtime/float/shared/common/f32/sf_dec_e.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_is_zero32",
        "runtime/float/shared/common/f32/sf_is_zero32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_is_zero_mag",
        "runtime/float/shared/common/f32/sf_is_zero_mag.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_cmp32",
        "runtime/float/shared/common/f32/sf_cmp32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_cmp_mag",
        "runtime/float/shared/common/f32/sf_cmp_mag.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_sub32",
        "runtime/float/shared/common/f32/sf_sub32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_shl64",
        "runtime/float/shared/common/f32/sf_shl64.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_shr1j64",
        "runtime/float/shared/common/f32/sf_shr1j64.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_shift_jam",
        "runtime/float/shared/common/f32/sf_shift_jam.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_add64",
        "runtime/float/shared/common/f32/sf_add64.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_sub64",
        "runtime/float/shared/common/f32/sf_sub64.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_cmp64",
        "runtime/float/shared/common/f32/sf_cmp64.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_swap_x",
        "runtime/float/shared/common/f32/sf_swap_x.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_ret_nan",
        "runtime/float/shared/common/f32/sf_ret_nan.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_ret_a",
        "runtime/float/shared/common/f32/sf_ret_a.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_ret_c",
        "runtime/float/shared/common/f32/sf_ret_c.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_ret_b",
        "runtime/float/shared/common/f32/sf_ret_b.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_return",
        "runtime/float/shared/common/f32/sf_return.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_ret_zero",
        "runtime/float/shared/common/f32/sf_ret_zero.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_ret_inf",
        "runtime/float/shared/common/f32/sf_ret_inf.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_roundpack",
        "runtime/float/shared/common/f32/sf_roundpack.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fadd32",
        "runtime/float/fadd/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_mul48",
        "runtime/float/shared/common/f32/sf_mul48.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fmul32",
        "runtime/float/fmul/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_compare",
        "runtime/float/shared/common/f32/sf_compare.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fcmp32",
        "runtime/float/fcmp/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fmin32",
        "runtime/float/fmin/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fmax32",
        "runtime/float/fmax/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fdiv32",
        "runtime/float/fdiv/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fsqrt32",
        "runtime/float/fsqrt/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "sf_clear_frac",
        "runtime/float/shared/common/f32/sf_clear_frac.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fround32",
        "runtime/float/fround/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fcvtfromint32",
        "runtime/float/fcvtfromint/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_fcvttoint32",
        "runtime/float/fcvttoint/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_f16tof32",
        "runtime/float/f16tof/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_f32tof16",
        "runtime/float/f32tof16/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!(
        "__gbc_ffma32",
        "runtime/float/ffma/common/f32.asm",
        "runtime/float/shared/common/f32/macros.inc"
    ),
    object!("softfloat64", "runtime/float/f64/common/dispatch.asm"),
    object!("softfloat128", "runtime/float/f128/common/dispatch.asm"),
    object!("convert", "runtime/float/convert/common/dispatch.asm"),
    object!("wide_add_f128", "runtime/float/wide/common/add_f128.asm"),
    object!("wide_add_f16", "runtime/float/wide/common/add_f16.asm"),
    object!("wide_add_f32", "runtime/float/wide/common/add_f32.asm"),
    object!("wide_add_f64", "runtime/float/wide/common/add_f64.asm"),
    object!("wide_div_f128", "runtime/float/wide/common/div_f128.asm"),
    object!("wide_div_f16", "runtime/float/wide/common/div_f16.asm"),
    object!("wide_div_f32", "runtime/float/wide/common/div_f32.asm"),
    object!("wide_div_f64", "runtime/float/wide/common/div_f64.asm"),
    object!("wide_eq_f128", "runtime/float/wide/common/eq_f128.asm"),
    object!("wide_eq_f16", "runtime/float/wide/common/eq_f16.asm"),
    object!("wide_eq_f32", "runtime/float/wide/common/eq_f32.asm"),
    object!("wide_eq_f64", "runtime/float/wide/common/eq_f64.asm"),
    object!("wide_ge_f128", "runtime/float/wide/common/ge_f128.asm"),
    object!("wide_ge_f16", "runtime/float/wide/common/ge_f16.asm"),
    object!("wide_ge_f32", "runtime/float/wide/common/ge_f32.asm"),
    object!("wide_ge_f64", "runtime/float/wide/common/ge_f64.asm"),
    object!("wide_gt_f128", "runtime/float/wide/common/gt_f128.asm"),
    object!("wide_gt_f16", "runtime/float/wide/common/gt_f16.asm"),
    object!("wide_gt_f32", "runtime/float/wide/common/gt_f32.asm"),
    object!("wide_gt_f64", "runtime/float/wide/common/gt_f64.asm"),
    object!("wide_le_f128", "runtime/float/wide/common/le_f128.asm"),
    object!("wide_le_f16", "runtime/float/wide/common/le_f16.asm"),
    object!("wide_le_f32", "runtime/float/wide/common/le_f32.asm"),
    object!("wide_le_f64", "runtime/float/wide/common/le_f64.asm"),
    object!("wide_lt_f128", "runtime/float/wide/common/lt_f128.asm"),
    object!("wide_lt_f16", "runtime/float/wide/common/lt_f16.asm"),
    object!("wide_lt_f32", "runtime/float/wide/common/lt_f32.asm"),
    object!("wide_lt_f64", "runtime/float/wide/common/lt_f64.asm"),
    object!("wide_mul_f128", "runtime/float/wide/common/mul_f128.asm"),
    object!("wide_mul_f16", "runtime/float/wide/common/mul_f16.asm"),
    object!("wide_mul_f32", "runtime/float/wide/common/mul_f32.asm"),
    object!("wide_mul_f64", "runtime/float/wide/common/mul_f64.asm"),
    object!("wide_ne_f128", "runtime/float/wide/common/ne_f128.asm"),
    object!("wide_ne_f16", "runtime/float/wide/common/ne_f16.asm"),
    object!("wide_ne_f32", "runtime/float/wide/common/ne_f32.asm"),
    object!("wide_ne_f64", "runtime/float/wide/common/ne_f64.asm"),
    object!("wide_neg_f128", "runtime/float/wide/common/neg_f128.asm"),
    object!("wide_neg_f16", "runtime/float/wide/common/neg_f16.asm"),
    object!("wide_neg_f32", "runtime/float/wide/common/neg_f32.asm"),
    object!("wide_neg_f64", "runtime/float/wide/common/neg_f64.asm"),
    object!("wide_sub_f128", "runtime/float/wide/common/sub_f128.asm"),
    object!("wide_sub_f16", "runtime/float/wide/common/sub_f16.asm"),
    object!("wide_sub_f32", "runtime/float/wide/common/sub_f32.asm"),
    object!("wide_sub_f64", "runtime/float/wide/common/sub_f64.asm"),
];
