INCLUDE "runtime/integer/mulhi/common/step8.inc"

SECTION "unsigned 8-bit high multiplication", ROM0

__gbc_umul8hi::
    xor a
    REPT 8
        UMULHI8_STEP
    ENDR
    ret
