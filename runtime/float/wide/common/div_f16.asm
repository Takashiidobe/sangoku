SECTION "__sm83_div_f16", ROM0

INCLUDE "runtime/float/wide/common/f16.inc"

__sm83_div_f16::
    WIDE_F16_BINOP __gbc_fdiv32, 0, __gbc_f16tof32, __gbc_f32tof16
