MACRO UMULHI8_STEP
    srl b
    jr nc, .skip\@
    add a, c
.skip\@
    rra
ENDM
