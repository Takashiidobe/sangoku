; f32 wide wrappers for __gbc_f{add,mul,div,cmp}32.
; Binary ops: BC = dst ptr, DE = lhs ptr, [sp+2..3] = rhs ptr.
; Args: \1 = __gbc_fadd32 / __gbc_fmul32 / __gbc_fdiv32, \2 = 1 for sub (negate rhs).
MACRO WIDE_F32_BINOP
    push bc
    ld hl, sp + 4
    ld a, [hli]
    ld h, [hl]
    ld l, a
    add sp, -5
    ; Copy rhs[0..3] to sp+1..4
    ld a, [hli]
    ld c, a
    ld a, [hli]
    ld b, a
    push hl
    ld hl, sp + 3
    ld [hl], c
    inc hl
    ld [hl], b
    pop hl
    ld a, [hli]
    ld c, a
    ld a, [hl]
IF \2
    xor $80
ENDC
    ld b, a
    ld hl, sp + 3
    ld [hl], c
    inc hl
    ld [hl], b
    ; Load lhs[0..3]: B=lhs[0], C=lhs[1], A=lhs[2], [sp+0]=lhs[3]
    ld h, d
    ld l, e
    ld b, [hl]
    inc hl
    ld c, [hl]
    inc hl
    ld d, [hl]
    inc hl
    ld a, [hl]
    ld hl, sp + 0
    ld [hl], a
    ld a, d
    call \1
    add sp, 5
    pop hl
    ld [hli], a
    ld a, b
    ld [hli], a
    ld a, c
    ld [hli], a
    ld [hl], d
    ret
ENDM

; Cmp ops: BC = lhs ptr, DE = rhs ptr. Out: A = 0 or 1.
; Args: \1 = mask (1=eq, 14=ne, 2=lt, 3=le, 4=gt, 5=ge), \2 = __gbc_fcmp32.
MACRO WIDE_F32_CMP
    add sp, -6
    ; [sp+5] = mask
    ld hl, sp + 5
    ld [hl], \1
    ; Copy rhs[0..3] (DE) to sp+1..4
    ld hl, sp + 1
    REPT 4
        ld a, [de]
        ld [hli], a
        inc de
    ENDR
    ; Load lhs[0..3] (BC): B=lhs[0], C=lhs[1], A=lhs[2], [sp+0]=lhs[3]
    ld h, b
    ld l, c
    ld b, [hl]
    inc hl
    ld c, [hl]
    inc hl
    ld d, [hl]
    inc hl
    ld a, [hl]
    ld hl, sp + 0
    ld [hl], a
    ld a, d
    call \2
    add sp, 6
    ret
ENDM

MACRO WIDE_FNEG
    REPT \1 - 1
        ld a, [de]
        ld [bc], a
        inc bc
        inc de
    ENDR
    ld a, [de]
    xor $80
    ld [bc], a
    ret
ENDM
