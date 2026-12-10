SECTION "Unsigned 16-bit remainder", ROM0
__gbc_urem16::
    call div16_core
    ld c, l
    ld b, h
    ret
