SECTION "memset", ROM0

__gbc_memset::
    push bc
    ld d, e
    ld hl, sp + 4
    ld a, [hli]
    ld h, [hl]
    ld l, a
.loop:
    ld a, h
    or l
    jr z, .done
    ld a, d
    ld [bc], a
    inc bc
    dec hl
    jr .loop
.done:
    pop bc
    ret
