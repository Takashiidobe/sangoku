MACRO MUL32_STEP
    ld hl, sp + 3
    srl [hl]
    dec hl
    rr [hl]
    dec hl
    rr [hl]
    dec hl
    rr [hl]
    jr nc, .skip\@
    ld hl, sp + 4
    ld a, [hl+]
    add c
    ld c, a
    ld a, [hl+]
    adc b
    ld b, a
    ld a, [hl+]
    adc e
    ld e, a
    ld a, [hl]
    adc d
    ld d, a
.skip\@
    ld hl, sp + 4
    sla [hl]
    inc hl
    rl [hl]
    inc hl
    rl [hl]
    inc hl
    rl [hl]
ENDM

    add sp, -8
    ld hl, sp + 0
    ld a, c
    ld [hl+], a
    ld a, b
    ld [hl+], a
    ld a, e
    ld [hl+], a
    ld [hl], d
    FOR I, 4
        ld hl, sp + 10 + I
        ld a, [hl]
        ld hl, sp + 4 + I
        ld [hl], a
    ENDR
    ld bc, 0
    ld de, 0
.loop
    ld hl, sp + 0
    ld a, [hl+]
    or [hl]
    inc hl
    or [hl]
    inc hl
    or [hl]
    IF MUL32_STEPS == 1
        jr z, .done
    ELSE
        jp z, .done
    ENDC
    REPT MUL32_STEPS
        MUL32_STEP
    ENDR
    IF MUL32_STEPS == 1
        jr .loop
    ELSE
        jp .loop
    ENDC
.done
    add sp, 8
    ret
