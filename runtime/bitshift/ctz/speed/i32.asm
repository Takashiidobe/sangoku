SECTION "32-bit ctz", ROM0

__gbc_ctz32::
    ld a, c
    or a
    ld h, 0
    jr nz, .found
    ld a, b
    or a
    ld h, 8
    jr nz, .found
    ld a, e
    or a
    ld h, 16
    jr nz, .found
    ld a, d
    or a
    ld h, 24
    jr nz, .found
    ld a, 32
    jr .done
.found
    call __gbc_ctz_byte
    add h
.done
    ld c, a
    ld b, 0
    ld e, b
    ld d, b
    ret
