SECTION "__sm83_mul_ovf_i32", ROM0

INCLUDE "runtime/integer/wide/common/mul_ovf_32.inc"

__sm83_mul_ovf_i32::
    WIDE_MUL_OVF_32 1, __gbc_wide64
