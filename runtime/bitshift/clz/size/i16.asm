SECTION "16-bit clz", ROM0

__gbc_clz16::
    xor a
.loop
    sla c
    rl b
    jr c, .done
    inc a
    cp 16
    jr nz, .loop
.done
    ld c, a
    ld b, 0
    ret
