SECTION "usat_add8", ROM0

__sm83_usat_add8::
    add a, b
    ret nc
    ld a, $ff
    ret
