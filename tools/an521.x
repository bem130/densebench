/* QEMU MPS2-AN521, Secure SSRAM0 alias. Core 1 gets a separate 8 KiB stack. */
ENTRY(reset)
SECTIONS {
  . = 0x10000000;
  .vectors : { LONG(0x100f0000) LONG(reset) }
  . = 0x10001000;
  .secondary : { LONG(0x100f2000) LONG(core1_reset) }
  .text : { *(.text .text.*) }
  .rodata : { *(.rodata .rodata.*) }
  .data : { *(.data .data.*) }
  .bss (NOLOAD) : { *(.bss .bss.*) }
  ASSERT(. < 0x10070000, "AN521 test must leave 512 KiB for the reference renderer")
  /DISCARD/ : { *(.ARM.exidx*) *(.ARM.extab*) }
}
