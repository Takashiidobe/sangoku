SECTION "16-bit ctz", ROM0

__gbc_ctz16::
    xor a
.loop
    srl b
    rr c
    jr c, .done
    inc a
    cp 16
    jr nz, .loop
.done
    ld c, a
    ld b, 0
    ret
