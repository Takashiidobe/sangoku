SECTION "__sm83_div_f64", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_div_f64::
    WIDE_FN_BINOP 8, 3, __gbc_f64
