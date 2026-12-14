.altmacro

.macro SAVE_SN n
    sd s\n, (\n+2)*8(a0)
.endm

.macro LOAD_SN n
    ld s\n, (\n+2)*8(a1)
.endm

    .section .text
    .globl __switch

__switch:
    # a0: current TaskContext pointer
    # a1: next TaskContext pointer

    # Save current kernel stack pointer and return address.
    sd sp, 8(a0)
    sd ra, 0(a0)

    # Save s0-s11.
    .set n, 0
    .rept 12
        SAVE_SN %n
        .set n, n + 1
    .endr

    # Restore next return address and s0-s11.
    ld ra, 0(a1)

    .set n, 0
    .rept 12
        LOAD_SN %n
        .set n, n + 1
    .endr

    # Restore next kernel stack pointer.
    ld sp, 8(a1)
    ret