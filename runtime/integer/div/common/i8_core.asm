SECTION "8-bit unsigned magnitude division", ROM0
__gbc_div8_core::
    ld a, b
    or a
    jr nz, .nonzero
    rst $10
.nonzero
    xor a
    ld e, 8
.loop
    sla c
    rla
    cp b
    jr c, .next
    sub b
    inc c
.next
    dec e
    jr nz, .loop
    ret
