SECTION "usat_add16", ROM0

__sm83_usat_add16::
    ld a, c
    add a, e
    ld c, a
    ld a, b
    adc a, d
    ld b, a
    ret nc
    ld bc, $ffff
    ret
