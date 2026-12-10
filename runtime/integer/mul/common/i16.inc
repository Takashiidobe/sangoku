MACRO MUL16_STEP
    add hl, hl
    rl e
    rla
    jr nc, .skip\@
    add hl, bc
.skip\@
ENDM

MACRO MUL16_NARROW_STEP
    add hl, hl
    rla
    jr nc, .skip\@
    add hl, bc
.skip\@
ENDM
