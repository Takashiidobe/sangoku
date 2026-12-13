SECTION "__sm83_ge_f32", ROM0

INCLUDE "runtime/float/wide/common/f32.inc"

__sm83_ge_f32::
    WIDE_F32_CMP 5, __gbc_fcmp32
