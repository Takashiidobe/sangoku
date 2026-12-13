SECTION "__sm83_sub_64", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_sub_i64::
__sm83_sub_u64::
    WIDE_BINOP 8, sub, sbc, 1
