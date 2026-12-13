SECTION "__sm83_gt_f128", ROM0

INCLUDE "runtime/float/wide/common/fn.inc"

__sm83_gt_f128::
    WIDE_FN_CMP 16, 4, __gbc_f128
