; Wide unary operations (neg, not).
; In: BC = dst ptr, DE = src ptr.
; Args: \1 = bytes (4, 8, 16), \2 = 1 to unroll, 0 for size loop.
MACRO WIDE_NEG
IF \2
    ld a, [de]
    ld h, a
    xor a
    sub h
    ld [bc], a
    REPT \1 - 1
        inc bc
        inc de
        ld a, [de]
        ld h, a
        ld a, 0
        sbc h
        ld [bc], a
    ENDR
    ret
ELSE
    ld l, \1
    or a
.loop\@
    ld a, [de]
    ld h, a
    ld a, 0
    sbc h
    ld [bc], a
    inc bc
    inc de
    dec l
    jr nz, .loop\@
    ret
ENDC
ENDM

MACRO WIDE_NOT
IF \2
    ld a, [de]
    cpl
    ld [bc], a
    REPT \1 - 1
        inc bc
        inc de
        ld a, [de]
        cpl
        ld [bc], a
    ENDR
    ret
ELSE
    ld l, \1
.loop\@
    ld a, [de]
    cpl
    ld [bc], a
    inc bc
    inc de
    dec l
    jr nz, .loop\@
    ret
ENDC
ENDM
