; Wide overflowing add/sub.
; In: BC = dst ptr (bytes + 1 bytes), DE = lhs ptr, [sp+2..3] = rhs ptr.
; Args: \1 = bytes (4, 8, 16), \2 = 1 for add_ovf / 0 for sub_ovf,
;       \3 = 1 for signed / 0 for unsigned, \4 = 1 to unroll, 0 for size loop.
MACRO WIDE_OVF
    ld hl, sp + 2
    ld a, [hli]
    ld h, [hl]
    ld l, a
IF \4
    ld a, [de]
IF \2
    add a, [hl]
ELSE
    sub a, [hl]
ENDC
    ld [bc], a
    REPT \1 - 2
        inc bc
        inc de
        inc hl
        ld a, [de]
IF \2
        adc a, [hl]
ELSE
        sbc a, [hl]
ENDC
        ld [bc], a
    ENDR
ELSE
    ld a, \1 - 1
    push af
    or a
    push af
.loop\@
    pop af
    ld a, [de]
IF \2
    adc a, [hl]
ELSE
    sbc a, [hl]
ENDC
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
    inc sp
    inc sp
ENDC
IF \4
    inc bc
    inc de
    inc hl
ENDC
    ld a, [de]
IF \2
    adc a, [hl]
ELSE
    sbc a, [hl]
ENDC
IF \3 == 0
    ld [bc], a
    ld a, 0
    rla
    inc bc
    ld [bc], a
    ret
ELSE
    push af
    ld a, [de]
    ld d, a
    ld e, [hl]
    pop af
    ld [bc], a
    ld h, a
IF \2
    xor d
    ld d, a
    ld a, h
    xor e
    and d
ELSE
    ld a, d
    xor e
    ld e, a
    ld a, d
    xor h
    and e
ENDC
    rlca
    and 1
    inc bc
    ld [bc], a
    ret
ENDC
ENDM
