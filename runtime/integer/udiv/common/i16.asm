SECTION "Unsigned 16-bit division", ROM0
__gbc_udiv16::
    call div16_core
    ret
