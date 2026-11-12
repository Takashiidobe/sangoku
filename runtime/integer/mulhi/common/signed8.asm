SECTION "signed 8-bit high multiplication", ROM0

__gbc_smul8hi::
    push bc
    call __gbc_umul8hi
    ld d, a
    pop bc
    ld a, d
    bit 7, b
    jr z, .rhs_sign
    sub c
.rhs_sign
    bit 7, c
    ret z
    sub b
    ret
