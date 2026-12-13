SECTION "__sm83_ge_f128", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_ge_f128::
    WIDE_FN_CMP 16, 5, __gbc_f128
