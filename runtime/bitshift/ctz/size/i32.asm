SECTION "32-bit ctz", ROM0

__gbc_ctz32::
    xor a
.loop
    srl d
    rr e
    rr b
    rr c
    jr c, .done
    inc a
    cp 32
    jr nz, .loop
.done
    ld c, a
    ld b, 0
    ld e, b
    ld d, b
    ret
