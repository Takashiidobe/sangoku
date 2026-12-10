SECTION "Audit division", ROM0[$400]

audit_q::
    call audit_core
    ret

audit_r::
    call audit_core
    ld c, l
    ld b, h
    ret

audit_both::
    call audit_core
    ld e, l
    ld d, h
    ret
