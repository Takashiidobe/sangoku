SECTION "__sm83_div_f32", ROM0

INCLUDE "runtime/float/wide/common/f32.inc"

__sm83_div_f32::
    WIDE_F32_BINOP __gbc_fdiv32, 0
