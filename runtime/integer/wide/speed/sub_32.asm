SECTION "__sm83_sub_32", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_sub_i32::
__sm83_sub_u32::
    WIDE_BINOP 4, sub, sbc, 1
