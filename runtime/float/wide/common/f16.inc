; f16 wide wrappers using __gbc_f16tof32, __gbc_f{add,mul,div,cmp}32, __gbc_f32tof16.
; Binary ops: BC = dst ptr, DE = lhs ptr, [sp+2..3] = rhs ptr.
; Args: \1 = f32 op, \2 = 1 for sub, \3 = __gbc_f16tof32, \4 = __gbc_f32tof16.
MACRO WIDE_F16_BINOP
    push bc
    push de
    ; Load rhs ptr from sp+6..7
    ld hl, sp + 6
    ld a, [hli]
    ld h, [hl]
    ld l, a
    ; Convert rhs (f16) -> f32
    ld b, [hl]
    inc hl
    ld c, [hl]
    xor a
    add sp, -2
    ld hl, sp + 0
    ld [hl], a
    call \3
    add sp, 2
IF \2
    ld e, a
    ld a, d
    xor $80
    ld d, a
    ld a, e
ENDC
    ; Save rhs_f32 (A, B, C, D) in sp+0..3, reserve sp+0 for lhs[3] -> add sp, -5
    pop hl ; lhs ptr (was DE)
    add sp, -5
    push hl
    ld hl, sp + 3
    ld [hli], a
    ld a, b
    ld [hli], a
    ld a, c
    ld [hli], a
    ld [hl], d
    pop hl ; lhs ptr
    ; Convert lhs (f16) -> f32
    ld b, [hl]
    inc hl
    ld c, [hl]
    xor a
    add sp, -2
    ld hl, sp + 0
    ld [hl], a
    call \3
    add sp, 2
    ; Move lhs_f32 (A, B, C, D) -> B=A, C=B, A=C, [sp+0]=D
    ld hl, sp + 0
    ld [hl], d
    ld d, a
    ld a, c
    ld c, b
    ld b, d
    call \1
    add sp, 5
    ; Convert result f32 (A, B, C, D) -> f16
    add sp, -2
    ld hl, sp + 0
    ld [hl], d
    ld d, a
    ld a, c
    ld c, b
    ld b, d
    call \4
    add sp, 2
    pop hl
    ld [hli], a
    ld [hl], b
    ret
ENDM

; Cmp ops: BC = lhs ptr, DE = rhs ptr. Out: A = 0 or 1.
; Args: \1 = mask, \2 = __gbc_f16tof32, \3 = __gbc_fcmp32.
MACRO WIDE_F16_CMP
    push bc
    ; Convert rhs (DE) -> f32
    ld h, d
    ld l, e
    ld b, [hl]
    inc hl
    ld c, [hl]
    xor a
    add sp, -2
    ld hl, sp + 0
    ld [hl], a
    call \2
    add sp, 2
    add sp, -6
    ld hl, sp + 1
    ld [hli], a
    ld a, b
    ld [hli], a
    ld a, c
    ld [hli], a
    ld a, d
    ld [hli], a
    ld [hl], \1
    ld hl, sp + 6
    ld a, [hli]
    ld h, [hl]
    ld l, a
    ; Convert lhs (HL) -> f32
    ld b, [hl]
    inc hl
    ld c, [hl]
    xor a
    add sp, -2
    ld hl, sp + 0
    ld [hl], a
    call \2
    add sp, 2
    ; Move lhs_f32 (A, B, C, D) -> B=A, C=B, A=C, [sp+0]=D
    ld hl, sp + 0
    ld [hl], d
    ld d, a
    ld a, c
    ld c, b
    ld b, d
    call \3
    add sp, 8
    ret
ENDM
