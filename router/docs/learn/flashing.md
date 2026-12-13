# What flashing is

You will learn where a router keeps its software, what "flashing" means, why
it can go wrong, and how a router can be saved when it does. Read it any time
after [lesson 1](01-what-is-a-network.md).

## The story

Think of a music box. Inside it is a metal roll with little pins. The pins are
the song. When you wind the box, it always plays the same song, because the
roll stays the same even when the box is put away.

A router is like that. Inside it is a small chip that keeps its software even
when the power is off. Every time the router is switched on, it starts that
software. To give the router a new song, you take out the old roll and put in
a new one. With a router, nobody opens the box: the new software is written
onto the same chip. That writing is called **flashing**.

## The real words

- **Firmware** is the software a router starts from: the whole thing, from
  the first program that runs to the pages you open in a browser. DD-WRT and
  OpenWrt are two kinds of firmware many routers can run.
- **Flash memory** (expert: **NOR** or **NAND flash**) is the chip that keeps
  the firmware when the power is off. It is called flash because a whole block
  of it is wiped at once, in a flash, before it is written again.
- **Flashing** (expert: **writing the firmware image**) is replacing the
  firmware in the flash memory with another. The new firmware comes as one
  file, an **image**, made for exactly one router model.
- The **bootloader** is a tiny program at the very start of the flash memory.
  It runs first, then starts the firmware. Flashing the firmware usually leaves
  it alone.
- **Recovery** (expert: **TFTP recovery**) is a way the bootloader can take a
  new image from a computer on a cable, when the firmware will not start. On
  many routers you hold a button while you switch it on.
- A router that does not start any more after a flash went wrong is called
  **bricked**: as useful as a brick. Recovery is how you un-brick it.

## Why it can go wrong

- **The power goes off in the middle.** Half the old firmware is wiped and half
  the new one is written. Then only the bootloader can help.
- **The wrong image.** An image for another model does not fit the chips of
  this one. Good firmware checks the image before it writes it, and refuses one
  that is not for this model.
- **No way back.** Before you flash, find out how to put the old firmware back
  for your exact model and its hardware version, and keep that file.

## And wick-router?

wick-router cannot be flashed onto a router yet: there is no image. Today it
runs as a program on a small Linux computer, like the board in the lab or a
Raspberry Pi, and is installed like any other program. The plan for images,
and for the way back to DD-WRT, is in
[docs/dropin/dd-wrt.md](../dropin/dd-wrt.md). What wick can already do is
bring a DD-WRT router's settings across, as plans you read first: the manual's
chapter [Moving from DD-WRT](../manual/moving-from-dd-wrt.md).

## Quiz

1. Why does a router still have its software after the power was off?
2. What does the bootloader do?
3. You are flashing and the power goes off. What can still save the router?
4. Why must an image be made for exactly your router model?

## For grown-ups

- Flash memory and erase blocks: the Linux MTD documentation,
  Documentation/driver-api/mtdnand.rst, and the UBI and UBIFS docs for NAND.
- TFTP: RFC 1350. A bootloader's recovery is vendor-specific; each model's way
  is in the drop-in plan, section 9, with its source.
- OpenWrt checks an image before it writes it (`sysupgrade -T`), and refuses
  one that fails unless forced (`-F`): the drop-in plan, sections 5 and 9.

## Answers

1. Its firmware is kept in flash memory, a chip that holds what is written on it
   without power.
2. It runs first when the router is switched on, and starts the firmware. It can
   also take a new image from a computer (recovery).
3. The bootloader's recovery: flashing the firmware usually does not touch it, so it can take a
   new image over a cable.
4. Each model has its own chips (processor, flash, radios). An image made for
   another model does not fit them, and the router would not start.
