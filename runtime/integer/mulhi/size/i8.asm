INCLUDE "runtime/integer/mulhi/common/step8.inc"

SECTION "unsigned 8-bit high multiplication", ROM0

__gbc_umul8hi::
    xor a
    ld d, 8
.loop
    UMULHI8_STEP
    dec d
    jr nz, .loop
    ret
