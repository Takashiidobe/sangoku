SECTION "__sm83_add_128", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_add_i128::
__sm83_add_u128::
    WIDE_BINOP 16, add, adc, 0
