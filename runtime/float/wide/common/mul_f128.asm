SECTION "__sm83_mul_f128", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_mul_f128::
    WIDE_FN_BINOP 16, 2, __gbc_f128
