SECTION "16-bit ctz", ROM0

__gbc_ctz16::
    ld a, c
    or a
    ld h, 0
    jr nz, .found
    ld a, b
    or a
    ld h, 8
    jr nz, .found
    ld a, 16
    jr .done
.found
    call __gbc_ctz_byte
    add h
.done
    ld c, a
    ld b, 0
    ret
