SECTION "32-bit population count", ROM0

__gbc_popcnt32::
    ld a, c
    call __gbc_popcnt_byte
    ld c, a
    ld a, b
    call __gbc_popcnt_byte
    add c
    ld c, a
    ld a, e
    call __gbc_popcnt_byte
    add c
    ld c, a
    ld a, d
    call __gbc_popcnt_byte
    add c
    ld c, a
    ld b, 0
    ld e, b
    ld d, b
    ret
