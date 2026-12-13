SECTION "__sm83_sub_128", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_sub_i128::
__sm83_sub_u128::
    WIDE_BINOP 16, sub, sbc, 1
