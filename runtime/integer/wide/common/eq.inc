; Wide equality comparisons (eq, ne).
; In: BC = lhs ptr, DE = rhs ptr. Out: A = 0 or 1.
; Args: \1 = bytes (4, 8, 16), \2 = 1 for eq / 0 for ne, \3 = 1 to unroll, 0 for size loop.
MACRO WIDE_EQ
IF \3
    ld a, [de]
    ld h, a
    ld a, [bc]
    cp h
    jr nz, .diff
    REPT \1 - 1
        inc bc
        inc de
        ld a, [de]
        ld h, a
        ld a, [bc]
        cp h
        jr nz, .diff
    ENDR
ELSE
    ld l, \1
.loop\@
    ld a, [de]
    ld h, a
    ld a, [bc]
    cp h
    jr nz, .diff
    inc bc
    inc de
    dec l
    jr nz, .loop\@
ENDC
IF \2
    ld a, 1
    ret
.diff
    xor a
    ret
ELSE
    xor a
    ret
.diff
    ld a, 1
    ret
ENDC
ENDM
