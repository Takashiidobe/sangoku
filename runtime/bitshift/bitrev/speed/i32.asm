SECTION "32-bit bitrev", ROM0

__gbc_bitrev32::
    ld a, c
    call __gbc_bitrev_byte
    ld c, d
    ld d, a
    ld a, c
    call __gbc_bitrev_byte
    ld c, a
    ld a, b
    call __gbc_bitrev_byte
    ld b, e
    ld e, a
    ld a, b
    call __gbc_bitrev_byte
    ld b, a
    ret
