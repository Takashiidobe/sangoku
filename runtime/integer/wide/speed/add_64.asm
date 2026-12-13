SECTION "__sm83_add_64", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_add_i64::
__sm83_add_u64::
    WIDE_BINOP 8, add, adc, 1
