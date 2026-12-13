SECTION "__sm83_eq_f16", ROM0

INCLUDE "runtime/float/wide/common/f16.inc"

__sm83_eq_f16::
    WIDE_F16_CMP 1, __gbc_f16tof32, __gbc_fcmp32
