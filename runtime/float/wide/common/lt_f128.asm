SECTION "__sm83_lt_f128", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_lt_f128::
    WIDE_FN_CMP 16, 2, __gbc_f128
