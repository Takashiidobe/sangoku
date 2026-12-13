SECTION "__sm83_div_f128", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_div_f128::
    WIDE_FN_BINOP 16, 3, __gbc_f128
