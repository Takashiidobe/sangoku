SECTION "usat_sub8", ROM0

__sm83_usat_sub8::
    sub a, b
    ret nc
    xor a, a
    ret
