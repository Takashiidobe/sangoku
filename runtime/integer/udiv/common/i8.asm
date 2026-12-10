SECTION "Unsigned 8-bit udiv", ROM0
__gbc_udiv8::
    ld c, a
    call __gbc_div8_core
    ld a, c
    ret
