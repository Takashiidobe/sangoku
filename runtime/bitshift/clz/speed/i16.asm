SECTION "16-bit clz", ROM0

__gbc_clz16::
    ld a, b
    or a
    ld h, 0
    jr nz, .found
    ld a, c
    or a
    ld h, 8
    jr nz, .found
    ld a, 16
    jr .done
.found
    call __gbc_clz_byte
    add h
.done
    ld c, a
    ld b, 0
    ret
