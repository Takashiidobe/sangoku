; 32-bit overflowing multiply using __gbc_wide64.
; In: BC = dst ptr (5 bytes), DE = lhs ptr, [sp+2..3] = rhs ptr.
; Args: \1 = 1 for signed (i32), 0 for unsigned (u32), \2 = __gbc_wide64.
MACRO WIDE_MUL_OVF_32
    push bc
    add sp, -18
    ld hl, sp + 0
    REPT 4
        ld a, [de]
        ld [hli], a
        inc de
    ENDR
IF \1
    rlca
    sbc a
ELSE
    xor a
ENDC
    REPT 4
        ld [hli], a
    ENDR
    push hl
    ld hl, sp + 24
    ld a, [hli]
    ld d, [hl]
    ld e, a
    pop hl
    REPT 4
        ld a, [de]
        ld [hli], a
        inc de
    ENDR
IF \1
    rlca
    sbc a
ELSE
    xor a
ENDC
    REPT 4
        ld [hli], a
    ENDR
    ld a, 6
    ld [hli], a
    xor a
    ld [hl], a
    ld hl, sp + 0
    ld b, l
    ld c, h
    call \2
    ld hl, sp + 18
    ld a, [hli]
    ld d, [hl]
    ld e, a
    ld hl, sp + 0
    REPT 4
        ld a, [hli]
        ld [de], a
        inc de
    ENDR
IF \1
    rlca
    sbc a
    ld b, a
    ld a, [hli]
    xor b
    ld c, a
    ld a, [hli]
    xor b
    or c
    ld c, a
    ld a, [hli]
    xor b
    or c
    ld c, a
    ld a, [hl]
    xor b
    or c
ELSE
    ld a, [hli]
    or [hl]
    inc hl
    or [hl]
    inc hl
    or [hl]
ENDC
    jr z, .no_ovf\@
    ld a, 1
.no_ovf\@
    ld [de], a
    add sp, 20
    ret
ENDM
