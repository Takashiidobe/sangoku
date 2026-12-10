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
.loop:
    ld a, b
    or c
    jr z, .equal
    ld a, [de]
    cp [hl]
    jr nz, .different
    inc hl
    inc de
    dec bc
    jr .loop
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
