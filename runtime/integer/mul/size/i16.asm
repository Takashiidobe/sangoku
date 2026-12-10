SECTION "16-bit multiplication", ROM0

EXPORT __gbc_mul16
__gbc_mul16::
    ld a, d
    ld hl, 0
    ld d, 16
    or a
    jr nz, .bit
    ld d, 8
    ld a, e
.loop
    add hl, hl
.bit
    rl e
    rla
    jr nc, .skip_add
    add hl, bc
.skip_add
    dec d
    jr nz, .loop
    ld c, l
    ld b, h
    ret
