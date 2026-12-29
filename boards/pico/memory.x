MEMORY
{
  BOOT2 : ORIGIN = 0x10000000, LENGTH = 0x100
  FLASH : ORIGIN = 0x10000100, LENGTH = 2M - 0x100
  RAM : ORIGIN = 0x20000000, LENGTH = 264K
}

SECTIONS
{
  .boot2 ORIGIN(BOOT2) :
  {
    KEEP(*(.boot2));
  } > BOOT2
} INSERT BEFORE .text;

/* Code that runs for every position, and the compiler's helpers for it. */
SECTIONS
{
  .code : ALIGN(4)
  {
    __code_start = .;
    *(.text.*6search* .text.*6picker* .text.*3see* .text.*2tt* .text.*2m0*);
    *(.text.*8generate* .text.*8castling* .text.*make_move* .text.*8in_check*);
    *(.text.*compiler_builtins* .text.__aeabi* .text.__clz* .text.__ctz*);
    . = ALIGN(4);
    __code_end = .;
  } > RAM AT > FLASH
  __code_flash = LOADADDR(.code);
} INSERT AFTER .data;
