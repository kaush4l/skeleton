#!/bin/sh
# The linker for the MIPS router build (docs/addons.md, "MIPS"). rustc calls
# it as a C compiler; zig's own musl, crt files and unwinder do the rest, so
# no cross toolchain is installed. Soft float and MIPS32r2 match what rust's
# mipsel-unknown-linux-musl target assumes (the MT7621 and MT7628 routers
# run without hardware floating point in userland builds).
exec zig cc -target mipsel-linux-musleabi -mcpu=mips32r2 "$@"
