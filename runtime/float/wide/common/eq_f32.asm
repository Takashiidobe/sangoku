SECTION "__sm83_eq_f32", ROM0

INCLUDE "runtime/float/wide/common/f32.inc"

__sm83_eq_f32::
    WIDE_F32_CMP 1, __gbc_fcmp32
