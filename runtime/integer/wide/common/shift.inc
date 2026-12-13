; Wide shifts (shl, shr).
; In: BC = dst ptr, DE = lhs ptr, [sp+2..3] = rhs shift count ptr.
; Args: \1 = bytes (4, 8, 16), \2 = 1 for shl / 0 for shr,
;       \3 = 1 for signed / 0 for unsigned, \4 = 1 to unroll, 0 for size loop.
MACRO WIDE_SHIFT
    push bc
IF \4
    ld a, [de]
    ld [bc], a
    REPT \1 - 1
        inc bc
        inc de
        ld a, [de]
        ld [bc], a
    ENDR
ELSE
    ld l, \1
.copy\@
    ld a, [de]
    ld [bc], a
    inc bc
    inc de
    dec l
    jr nz, .copy\@
ENDC
    ld hl, sp + 4
    ld a, [hli]
    ld h, [hl]
    ld l, a
    ld a, [hl]
    and (\1 * 8) - 1
    pop hl
    ret z
    ld d, a
.loop\@
    push hl
IF \2
    sla [hl]
IF \4
    REPT \1 - 1
        inc hl
        rl [hl]
    ENDR
ELSE
    ld e, \1 - 1
.inner\@
    inc hl
    rl [hl]
    dec e
    jr nz, .inner\@
ENDC
ELSE
    ld bc, \1 - 1
    add hl, bc
IF \3
    sra [hl]
ELSE
    srl [hl]
ENDC
IF \4
    REPT \1 - 1
        dec hl
        rr [hl]
    ENDR
ELSE
    ld e, \1 - 1
.inner\@
    dec hl
    rr [hl]
    dec e
    jr nz, .inner\@
ENDC
ENDC
    pop hl
    dec d
    jr nz, .loop\@
    ret
ENDM
