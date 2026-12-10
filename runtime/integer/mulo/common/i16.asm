SECTION "16-bit overflow detection", ROM0

; lhs = BC, rhs = DE, returns A = 1 when the product does not fit
__gbc_umul16_overflows::
    call .magnitude
    sbc a, a
    and 1
    ret

.magnitude
    ld hl, 0
    ld a, 16
.loop
    add hl, hl
    ret c
    sla e
    rl d
    jr nc, .next
    add hl, bc
    ret c
.next
    dec a
    jr nz, .loop
    and a
    ret

__gbc_smul16_overflows::
    ld a, b
    xor d
    push af
    bit 7, b
    jr z, .lhs_positive
    xor a
    sub c
    ld c, a
    sbc a, a
    sub b
    ld b, a
.lhs_positive
    bit 7, d
    jr z, .rhs_positive
    xor a
    sub e
    ld e, a
    sbc a, a
    sub d
    ld d, a
.rhs_positive
    call __gbc_umul16_overflows.magnitude
    jr c, .overflows_after_pop
    pop af
    bit 7, a
    jr nz, .negative
    ld a, h
    rlca
    and 1
    ret
.negative
    ; a negative product may reach exactly $8000
    xor a
    sub l
    ld a, $80
    sbc h
    sbc a, a
    and 1
    ret
.overflows_after_pop
    pop af
    ld a, 1
    ret
