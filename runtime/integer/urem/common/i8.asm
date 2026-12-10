SECTION "Unsigned 8-bit urem", ROM0
__gbc_urem8::
    ld c, a
    call __gbc_div8_core
    ret
