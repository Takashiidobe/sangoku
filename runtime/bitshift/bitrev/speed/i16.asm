SECTION "16-bit bitrev", ROM0

__gbc_bitrev16::
    ld a, c
    call __gbc_bitrev_byte
    ld d, a
    ld a, b
    call __gbc_bitrev_byte
    ld c, a
    ld b, d
    ret
