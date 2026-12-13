SECTION "__sm83_ne_f64", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_ne_f64::
    WIDE_FN_CMP 8, 14, __gbc_f64
