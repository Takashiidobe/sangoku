SECTION "32-bit clz", ROM0

__gbc_clz32::
    ld a, d
    or a
    ld h, 0
    jr nz, .found
    ld a, e
    or a
    ld h, 8
    jr nz, .found
    ld a, b
    or a
    ld h, 16
    jr nz, .found
    ld a, c
    or a
    ld h, 24
    jr nz, .found
    ld a, 32
    jr .done
.found
    call __gbc_clz_byte
    add h
.done
    ld c, a
    ld b, 0
    ld e, b
    ld d, b
    ret
