; Wide binary arithmetic/bitwise operations (add, sub, and, or, xor).
; In: BC = dst ptr, DE = lhs ptr, [sp+2..3] = rhs ptr.
; Args: \1 = bytes (4, 8, 16), \2 = first op (add/sub/and/or/xor),
;       \3 = rest op (adc/sbc/and/or/xor), \4 = 1 to unroll, 0 for size loop.
MACRO WIDE_BINOP
    ld hl, sp + 2
    ld a, [hli]
    ld h, [hl]
    ld l, a
IF \4
    ld a, [de]
    \2 a, [hl]
    ld [bc], a
    REPT \1 - 1
        inc bc
        inc de
        inc hl
        ld a, [de]
        \3 a, [hl]
        ld [bc], a
    ENDR
    ret
ELSE
    ld a, \1
    push af
    or a
    push af
.loop\@
    pop af
    ld a, [de]
    \3 a, [hl]
    ld [bc], a
    inc bc
    inc de
    inc hl
    push af
    push hl
    ld hl, sp + 5
    dec [hl]
    pop hl
    jr nz, .loop\@
    pop af
    pop af
    ret
ENDC
ENDM
