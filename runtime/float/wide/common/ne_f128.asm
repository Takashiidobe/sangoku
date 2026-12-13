SECTION "__sm83_ne_f128", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_ne_f128::
    WIDE_FN_CMP 16, 14, __gbc_f128
