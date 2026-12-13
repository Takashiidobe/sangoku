SECTION "__sm83_sub_f16", ROM0

INCLUDE "runtime/float/wide/common/f16.inc"

__sm83_sub_f16::
    WIDE_F16_BINOP __gbc_fadd32, 1, __gbc_f16tof32, __gbc_f32tof16
