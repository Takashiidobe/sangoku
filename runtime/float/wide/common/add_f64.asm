SECTION "__sm83_add_f64", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_add_f64::
    WIDE_FN_BINOP 8, 0, __gbc_f64
