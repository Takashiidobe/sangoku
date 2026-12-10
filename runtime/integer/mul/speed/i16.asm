INCLUDE "runtime/integer/mul/common/i16.inc"

SECTION "16-bit multiplication", ROM0

__gbc_mul16::
    ld a, d
    ld hl, 0
    or a
    jp z, .narrow
    REPT 16
        MUL16_STEP
    ENDR
    jr .done
.narrow
    ld a, e
    REPT 8
        MUL16_NARROW_STEP
    ENDR
.done
    ld c, l
    ld b, h
    ret
