SECTION "__sm83_add_32", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_add_i32::
__sm83_add_u32::
    WIDE_BINOP 4, add, adc, 1
