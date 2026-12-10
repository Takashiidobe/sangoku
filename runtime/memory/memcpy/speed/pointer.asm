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
.forward:
    srl b
    rr c
    jr nc, .skip_one
    ld a, [hli]
    ld [de], a
    inc de
.skip_one:
    srl b
    rr c
    inc b
    inc c
    jr nc, .test
    jr .copy_two
.copy_four:
    ld a, [hli]
    ld [de], a
    inc de
    ld a, [hli]
    ld [de], a
    inc de
.copy_two:
    ld a, [hli]
    ld [de], a
    inc de
    ld a, [hli]
    ld [de], a
    inc de
.test:
    dec c
    jr nz, .copy_four
    dec b
    jr nz, .copy_four
.done:
    pop bc
    ret
