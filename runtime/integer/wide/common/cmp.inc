; Wide ordering comparisons (lt, le, gt, ge, cmp).
; In: BC = lhs ptr, DE = rhs ptr. Out: A = 0/1 (or 0/1/$FF for cmp).
; Args: \1 = bytes (4, 8, 16), \2 = 1 for signed / 0 for unsigned,
;       \3 = op (0=lt, 1=le, 2=gt, 3=ge, 4=cmp), \4 = 1 to unroll, 0 for size loop.
MACRO WIDE_CMP
    ld hl, \1 - 1
    add hl, bc
    ld b, h
    ld c, l
    ld hl, \1 - 1
    add hl, de
    ld d, h
    ld e, l
IF \2
    ld a, [bc]
    xor $80
    ld h, a
    ld a, [de]
    xor $80
    ld l, a
    ld a, h
    cp l
    jr nz, .done
ELSE
    ld a, [de]
    ld h, a
    ld a, [bc]
    cp h
    jr nz, .done
ENDC
IF \4
    REPT \1 - 1
        dec bc
        dec de
        ld a, [de]
        ld h, a
        ld a, [bc]
        cp h
        jr nz, .done
    ENDR
ELSE
    ld l, \1 - 1
.loop\@
    dec bc
    dec de
    ld a, [de]
    ld h, a
    ld a, [bc]
    cp h
    jr nz, .done
    dec l
    jr nz, .loop\@
ENDC
.done
IF \3 == 0
    ld a, 1
    ret c
    xor a
    ret
ELIF \3 == 1
    ld a, 1
    ret z
    ret c
    xor a
    ret
ELIF \3 == 2
    ld a, 0
    ret z
    ret c
    inc a
    ret
ELIF \3 == 3
    ld a, 0
    ret c
    inc a
    ret
ELSE
    ld a, 0
    ret z
    ld a, $ff
    ret c
    ld a, 1
    ret
ENDC
ENDM
