SECTION "32-bit clz", ROM0

__gbc_clz32::
    xor a
.loop
    sla c
    rl b
    rl e
    rl d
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
