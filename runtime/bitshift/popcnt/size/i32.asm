SECTION "32-bit population count", ROM0

__gbc_popcnt32::
    ld l, 32
    xor a
.loop:
    srl d
    rr e
    rr b
    rr c
    adc 0
    dec l
    jr nz, .loop
    ld c, a
    ld b, 0
    ld e, b
    ld d, b
    ret
