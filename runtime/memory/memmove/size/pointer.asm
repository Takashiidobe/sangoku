SECTION "memmove", ROM0

memmove::
    push bc
    push bc
    push de
    ld hl, sp + 8
    ld c, [hl]
    inc hl
    ld b, [hl]
    pop hl
    pop de
    ld a, e
    sub l
    ld a, d
    sbc h
    jr c, .forward
    add hl, bc
    ld a, e
    add c
    ld e, a
    ld a, d
    adc b
    ld d, a
.backward:
    ld a, b
    or c
    jr z, .done
    dec hl
    dec de
    ld a, [hl]
    ld [de], a
    dec bc
    jr .backward
.forward:
    ld a, b
    or c
    jr z, .done
.copy:
    ld a, [hli]
    ld [de], a
    inc de
    dec bc
    ld a, b
    or c
    jr nz, .copy
.done:
    pop bc
    ret
