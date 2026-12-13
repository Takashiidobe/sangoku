SECTION "__sm83_xor_32", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_xor_i32::
__sm83_xor_u32::
    WIDE_BINOP 4, xor, xor, 1
