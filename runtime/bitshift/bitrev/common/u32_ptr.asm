SECTION "bitrev32_ptr", ROM0

__sm83_bitrev_u32::
    push bc
    ld h, d
    ld l, e
    ld c, [hl]
    inc hl
    ld b, [hl]
    inc hl
    ld e, [hl]
    inc hl
    ld d, [hl]
    call __gbc_bitrev32
    pop hl
    ld [hl], c
    inc hl
    ld [hl], b
    inc hl
    ld [hl], e
    inc hl
    ld [hl], d
    ret
