SECTION "__sm83_xor_64", ROM0

INCLUDE "runtime/integer/wide/common/binop.inc"

__sm83_xor_i64::
__sm83_xor_u64::
    WIDE_BINOP 8, xor, xor, 1
