SECTION "__sm83_le_f32", ROM0

INCLUDE "runtime/float/wide/common/f32.inc"

__sm83_le_f32::
    WIDE_F32_CMP 3, __gbc_fcmp32
