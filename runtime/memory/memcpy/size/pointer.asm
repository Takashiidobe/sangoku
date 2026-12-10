SECTION "memcpy", ROM0

memcpy::
    push bc
    push bc
    push de
    ld hl, sp + 8
    ld c, [hl]
    inc hl
    ld b, [hl]
    pop hl
    pop de
    ld a, b
    or c
    jr z, .done
.loop:
    ld a, [hli]
    ld [de], a
    inc de
    dec bc
    ld a, b
    or c
    jr nz, .loop
.done:
    pop bc
    ret
