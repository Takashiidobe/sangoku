SECTION "16-bit shifts", ROM0

; 16-bit shift or rotate by a variable count. Arguments: BC value,
; D = op << 4 | count (op 0 shl, 1 ushr, 2 sshr, 3 rotl, 4 rotr,
; count 0..15). Result in BC. Every register is clobbered.
EXPORT __gbc_shift16
__gbc_shift16::
    ld a, d
    and $0f
    ld e, a
    ld a, d
    swap a
    and $0f
    ld d, a
.loop
    ld a, e
    or a
    jr z, .done
    dec e
    ld a, d
    or a
    jr z, .shl
    dec a
    jr z, .ushr
    dec a
    jr z, .sshr
    dec a
    jr z, .rotl
    srl b
    rr c
    jr nc, .loop
    set 7, b
    jr .loop
.shl
    sla c
    rl b
    jr .loop
.ushr
    srl b
    rr c
    jr .loop
.sshr
    sra b
    rr c
    jr .loop
.rotl
    sla c
    rl b
    jr nc, .loop
    set 0, c
    jr .loop
.done
    ret
