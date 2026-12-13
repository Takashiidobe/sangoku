SECTION "__sm83_xor_128", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_xor_i128::
__sm83_xor_u128::
    WIDE_BINOP 16, xor, xor, 1
