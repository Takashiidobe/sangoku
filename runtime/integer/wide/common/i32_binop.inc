; Wrapper for 32-bit integer __gbc_* helpers.
; In: BC = dst ptr, DE = lhs ptr, [sp+2..3] = rhs ptr.
MACRO WIDE_I32_BINOP
    push bc
    ld hl, sp + 4
    ld a, [hli]
    ld h, [hl]
    ld l, a
    inc hl
    inc hl
    ld a, [hli]
    ld b, [hl]
    ld c, a
    push bc
    dec hl
    dec hl
    dec hl
    ld a, [hli]
    ld b, [hl]
    ld c, a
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
    call \1
    add sp, 4
    pop hl
    ld [hl], c
    inc hl
    ld [hl], b
    inc hl
    ld [hl], e
    inc hl
    ld [hl], d
    ret
ENDM
