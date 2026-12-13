SECTION "__sm83_gt_f32", ROM0

INCLUDE "runtime/float/wide/common/f32.inc"

__sm83_gt_f32::
    WIDE_F32_CMP 4, __gbc_fcmp32
