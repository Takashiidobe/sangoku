SECTION "memset", ROM0

__gbc_memset::
    push bc
    ld hl, sp + 4
    ld a, [hli]
    ld h, [hl]
    ld l, a
    push hl
    ld h, b
    ld l, c
    pop bc
    ld a, e
    srl b
    rr c
    jr nc, .skip_one
    ld [hli], a
.skip_one:
    srl b
    rr c
    inc b
    inc c
    jr nc, .test
    jr .fill_two
.fill_four:
    ld [hli], a
    ld [hli], a
.fill_two:
    ld [hli], a
    ld [hli], a
.test:
    dec c
    jr nz, .fill_four
    dec b
    jr nz, .fill_four
.done:
    pop bc
    ret
