SECTION "memcmp", ROM0

__rust_memcmp::
    push bc
    push de
    ld hl, sp + 6
    ld c, [hl]
    inc hl
    ld b, [hl]
    pop hl
    pop de
    srl b
    rr c
    jr nc, .skip_one
    ld a, [de]
    cp [hl]
    jr nz, .different
    inc hl
    inc de
.skip_one:
    srl b
    rr c
    inc b
    inc c
    jr nc, .test
    jr .two
.four:
    ld a, [de]
    cp [hl]
    jr nz, .different
    inc hl
    inc de
    ld a, [de]
    cp [hl]
    jr nz, .different
    inc hl
    inc de
.two:
    ld a, [de]
    cp [hl]
    jr nz, .different
    inc hl
    inc de
    ld a, [de]
    cp [hl]
    jr nz, .different
    inc hl
    inc de
.test:
    dec c
    jr nz, .four
    dec b
    jr nz, .four
    jr .equal
.different:
    jr c, .less
    ld bc, 1
    ld de, 0
    ret
.less:
    ld bc, $ffff
    ld de, $ffff
    ret
.equal:
    ld bc, 0
    ld de, 0
    ret
