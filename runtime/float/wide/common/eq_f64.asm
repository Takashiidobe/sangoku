SECTION "__sm83_eq_f64", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_eq_f64::
    WIDE_FN_CMP 8, 1, __gbc_f64
