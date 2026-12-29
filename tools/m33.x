/* QEMU MPS2-AN505 secure code and data in the 4 MiB SSRAM0 alias. */
ENTRY(reset)
SECTIONS {
  . = 0x10000000;
  .vectors : { LONG(0x10080000) LONG(reset) }
  .text : { *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss (NOLOAD) : { *(.bss .bss.*) }
  /DISCARD/ : { *(.ARM.exidx*) *(.ARM.extab*) }
}
