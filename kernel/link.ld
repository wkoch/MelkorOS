ENTRY(kernel_entry)
BASE = 0xffffffff80000000;
SECTIONS {
    . = BASE;
    .header : {
        QUAD(0x4d454c4b4f520001)
        QUAD(kernel_entry)
        QUAD(ADDR(.rodata) - BASE)
        QUAD(ADDR(.data) - BASE)
        QUAD(_end - BASE)
    }
    .text ALIGN(4096) : { *(.text .text.*) }
    .rodata ALIGN(4096) : { *(.rodata .rodata.* .got .got.* .data.rel.ro .data.rel.ro.*) }
    .data ALIGN(4096) : {
        *(.data .data.*)
        *(.bss .bss.* COMMON)
    }
    .tail : {
        BYTE(0)
        . = ALIGN(4096);
    }
    _end = .;
    /DISCARD/ : { *(.eh_frame* .note* .comment) }
}
