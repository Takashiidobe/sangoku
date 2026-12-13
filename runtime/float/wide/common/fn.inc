; f64/f128 wide wrappers for __gbc_f64 and __gbc_f128.
; Binary ops: BC = dst ptr, DE = lhs ptr, [sp+2..3] = rhs ptr.
; Args: \1 = bytes (8 or 16), \2 = op (0=add, 1=sub, 2=mul, 3=div), \3 = __gbc_f64 / __gbc_f128.
; Context size: 34 for f64 (4*8 + 2), 66 for f128 (4*16 + 2).
MACRO WIDE_FN_BINOP
    push bc
    add sp, -(\1 * 4 + 2)
    ; Copy lhs (DE) to ctx[0..bytes]
    ld hl, sp + 0
    REPT \1
        ld a, [de]
        ld [hli], a
        inc de
    ENDR
    ; Load rhs ptr from sp + (bytes*4 + 2 + 4) into DE
    push hl
    ld hl, sp + (\1 * 4 + 8)
    ld a, [hli]
    ld d, [hl]
    ld e, a
    pop hl
    ; Copy rhs (DE) to ctx[bytes..2*bytes]
    REPT \1
        ld a, [de]
        ld [hli], a
        inc de
    ENDR
    ; Set op at ctx[4*bytes]
    ld hl, sp + (\1 * 4)
    ld [hl], \2
    ld hl, sp + 0
    ld b, l
    ld c, h
    call \3
    ; Load dst ptr from sp + (bytes*4 + 2) into DE
    ld hl, sp + (\1 * 4 + 2)
    ld a, [hli]
    ld d, [hl]
    ld e, a
    ; Copy result ctx[3*bytes..4*bytes] to dst
    ld hl, sp + (\1 * 3)
    REPT \1
        ld a, [hli]
        ld [de], a
        inc de
    ENDR
    add sp, (\1 * 4 + 4)
    ret
ENDM

; Cmp ops: BC = lhs ptr, DE = rhs ptr. Out: A = 0 or 1.
; Args: \1 = bytes (8 or 16), \2 = mask, \3 = __gbc_f64 / __gbc_f128.
MACRO WIDE_FN_CMP
    add sp, -(\1 * 4 + 2)
    ; Copy lhs (BC) to ctx[0..bytes]
    ld hl, sp + 0
    REPT \1
        ld a, [bc]
        ld [hli], a
        inc bc
    ENDR
    ; Copy rhs (DE) to ctx[bytes..2*bytes]
    REPT \1
        ld a, [de]
        ld [hli], a
        inc de
    ENDR
    ; Set op = 12, mask = \2
    ld hl, sp + (\1 * 4)
    ld [hl], 12
    inc hl
    ld [hl], \2
    ld hl, sp + 0
    ld b, l
    ld c, h
    call \3
    ld hl, sp + (\1 * 3)
    ld a, [hl]
    add sp, (\1 * 4 + 2)
    ret
ENDM
