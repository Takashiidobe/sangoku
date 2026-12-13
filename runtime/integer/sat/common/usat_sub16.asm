SECTION "usat_sub16", ROM0

__sm83_usat_sub16::
    ld a, c
    sub a, e
    ld c, a
    ld a, b
    sbc a, d
    ld b, a
    ret nc
    ld bc, $0000
    ret
