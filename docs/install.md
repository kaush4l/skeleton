# Installing, upgrading and removing wick-router on a router

This page is for a router that already runs OpenWrt or DD-WRT and should now also run
wick-router's program, `wickd`. It does not replace the firmware (that is
[docs/dropin/dd-wrt.md](dropin/dd-wrt.md)); it adds a program, its helper and their start-up
scripts, and takes them away again.

**None of this has been tried on a router.** The packages are built and checked on a laptop
(see the last section); the first run on a real router is the owner's. Where a step
depends on something nobody has looked at yet, it says so.

## What you get

`scripts/package.sh` makes these from a built `wickd`:

| File | For | What it holds |
|---|---|---|
| `wick-router-<version>-apk-stage-<arch>.tar.gz` | OpenWrt 25.12 (apk) | **staged, not the package**: the same files and scripts laid out for `apk mkpkg`, the metadata, and `build-apk.sh`, the one call that makes `wick-router-<version>-r1-<arch>.apk` (see "apk" below) |
| `wick-router_<version>_<arch>.ipk` | OpenWrt up to 24.10 (opkg) | `wickd` in `/usr/local/bin`, the four init scripts in `/etc/init.d`, and scripts that run after the files are laid down and before and after they go |
| `wick-router-<version>-dd-wrt-<arch>.tar.gz` | DD-WRT | a folder with `install.sh`, `upgrade.sh`, `uninstall.sh`, and the files they copy to `/jffs` |

`<arch>` is OpenWrt's name for the processor. The default, and the first target, is
`aarch64_cortex-a53` (the Xiaomi Redmi AX6S, OpenWrt mediatek/mt7622); `mipsel_24kc` (MT7621,
MT7628) is the second. The gate (`scripts/check.sh`, step 4c) makes all of them for
`aarch64_cortex-a53` first and then `mipsel_24kc` into `target/package/<arch>/`, with a `SHA256SUMS`
file beside them. Making them by hand:

```sh
sh scripts/package.sh --binary target/aarch64-unknown-linux-musl/release/wickd
sh scripts/package.sh --binary target/mipsel-unknown-linux-musl/release/wickd --arch mipsel_24kc
```

(`--out` picks the folder, default `dist/package`; `--kind apk`, `ipk` or `dd-wrt` makes one.
The apk version is the crate's version with `-r1` added: `0.1.0-r1`.)
The same input gives the same bytes: every file has one fixed time (`SOURCE_DATE_EPOCH`,
default 2024-01-01), owner 0 by number, and names go in sorted order.

wickd starts in **observe mode**: it looks and plans and changes nothing until the owner
sets it up (README). Installing the package does not change the router's network.

## Before you install

Check the checksum, on the laptop and again on the router if it has `sha256sum`:

```sh
sha256sum -c SHA256SUMS
```

Free space: the program is about 7 to 11 MB (the MIPS one is 11.1 MB), so about 12 MB must be
free where it goes (`df /usr/local` on OpenWrt, `df /jffs` on DD-WRT). A router with 16 MB
of flash may not have it; the gate's budget for the binary is in `scripts/check.sh`.

**Signatures.** Nothing is signed yet, and the packages say so by having no signature.
`scripts/package.sh` has one place for it: when `WICK_SIGN_HOOK` names a program, it is run
as `HOOK <package-file>` after each package is written, and may leave a `<file>.sig` beside
it. On the router, DD-WRT's `install.sh` and `upgrade.sh` call `verify_release` (in `lib.sh`): with
`WICK_SIGNATURE=<file> WICK_PACKAGE=<the signed .tar.gz>` the wickd already installed runs
`wickd verify-release PACKAGE SIGNATURE --installed <its version> --target <the bundle's target>`
([release-signing.md](release-signing.md); no `--key`, the key is the one built into wickd) and the script stops if
it says no. A first install has no installed wickd to ask, so it is refused when a signature is
given; check the bundle on another machine first. Without `WICK_SIGNATURE` the script prints
"NOT VERIFIED". No release key is built in yet, so today every release is refused: leave
`WICK_SIGNATURE` out. opkg checks nothing of this kind beyond its own feed signing, which this
`.ipk` does not use. Until a key exists, the checksum file is the only check, and it proves only
that the file was not damaged on the way, not who made it.

## OpenWrt

### OpenWrt 25.12 and later (apk)

See "apk" at the end of this page: apk first, because the Redmi AX6S runs 25.12.

### OpenWrt up to 24.10 (opkg)

Needs opkg. Install:

```sh
scp wick-router_0.1.0_mipsel_24kc.ipk root@192.168.1.1:/tmp/
ssh root@192.168.1.1 opkg install /tmp/wick-router_0.1.0_mipsel_24kc.ipk
```

The package's script then adds the user and group `wick` (numbers from 1100, written
straight into `/etc/passwd` and `/etc/group`; OpenWrt has no `useradd`), makes `/etc/wick` and
`/var/lib/wick` (0700, owned by `wick`; the helper's init script makes them again at every boot, because
`/var` is memory), switches the four services on at boot (`wick-helper` at 17, `wick-apply-kept` at 18,
`wick-apply-kept-network` at 30, `wickd` at 95), and starts the helper and wickd. The second boot stage
runs when a default route exists: from its init script if the route is already there, otherwise from the
hook `/etc/hotplug.d/iface/90-wick-apply-kept-network` on the first interface that comes up with one. At
shutdown wickd stops before the helper (STOP 5 and 10). Look at it:

```sh
/etc/init.d/wickd status
logread -e wick
```

Upgrade: install the newer file the same way. opkg replaces the files, the script runs again
(the user is not added twice), and the helper and wickd start again so the new program runs.
The settings in `/etc/wick` and the state in `/var/lib/wick` are not touched.

Remove:

```sh
opkg remove wick-router
```

wickd and the helper stop, nothing starts at boot any more, the program and the init scripts
go. **The settings, the state and the user `wick` stay**, so putting wick back finds the
router as it was. To erase them as well: `WICK_PURGE=1 opkg remove wick-router`.

Image builds (the image builder, or `opkg --offline-root`): the scripts see `IPKG_INSTROOT`,
make the boot links and start nothing.

A hook for later: `/etc/wick/wickd.json` is listed as a conffile, so a file the owner
changed is kept by opkg when it exists. The package does not ship that file.

## DD-WRT

DD-WRT's root is read-only and its `/etc` is built again at every boot, so everything lives on
JFFS (the router's flash) and a startup script re-adds the user each boot. Switch JFFS on
first (Administration, Management, JFFS2 Support, then reboot), then:

```sh
scp wick-router-0.1.0-dd-wrt-mipsel_24kc.tar.gz root@192.168.1.1:/jffs/
ssh root@192.168.1.1
cd /jffs && tar xzf wick-router-0.1.0-dd-wrt-mipsel_24kc.tar.gz
cd wick-router-0.1.0-dd-wrt-mipsel_24kc && sh install.sh
```

`install.sh` copies `wickd` to `/jffs/usr/local/bin`, the scripts to `/jffs/etc/config`
(`wick-0-user.startup`, `wick-helper.startup`, `wickd.startup`, `wick-apply-kept.firewall`,
`wick-apply-kept-network.wanup`), adds the user, and starts the helper and wickd. DD-WRT runs
those scripts at each boot by itself. Settings live under `/jffs/wick/settings` (0700, owned by `wick`).
DD-WRT builds `/etc/passwd` again at every boot, so the account (its numbers) is kept in
`/jffs/wick/account` and added back at each start; if it cannot be, the script fails with a message and
`sh /jffs/etc/config/wick-helper.startup status` says "failed: ...". A program that ends within 10 seconds,
five times in a row, is not restarted again.

Upgrade: unpack the newer bundle and run its `sh upgrade.sh`. wickd and the helper are
stopped, the files are replaced (each copied under a new name first, so a full flash never
leaves a half-written program), and both start again. `/jffs/wick` is not touched.

Remove: `sh uninstall.sh` from any unpacked bundle. The program and scripts go; `/jffs/wick`
stays; `WICK_PURGE=1 sh uninstall.sh` erases it too.

## Trying a script without a router

Every on-device script takes a root folder, so it can run on a laptop without touching it:

- DD-WRT scripts: `WICK_ROOT=/some/folder sh install.sh`
- OpenWrt scripts: `WICK_ROOT=/some/folder` or the package manager's `IPKG_INSTROOT`
- With a folder set and nothing else, no service is started or stopped. To see the calls,
  set `WICK_SVC_CMD` to a program that is called as `<program> <service> <action>`.

## What is tested here, and what is not

`scripts/test-package.sh` (step 4c of the gate) checks, with no router and nothing outside a
temporary folder:

- the packages unpack; every file is there with the right mode; every entry is owned by 0:0;
  names are in sorted order; two builds give the same checksums; `SHA256SUMS` matches;
- the apk stage: the metadata, the `.list` against the real files, the scripts, `build-apk.sh`
  run against a stub `apk` that writes its arguments down (the `mkpkg` call is read back: every
  `--info`, the four scripts under the right type, `--files`, `--output`), and the apk scripts'
  install, upgrade, remove, purge and image-build dry runs. The `.apk` file is opened with
  `apk adbdump` only where apk-tools is installed; elsewhere the run prints NOT CHECKED;
- every script passes `sh -n` and, when installed, `shellcheck`;
- install, upgrade, remove and purge (OpenWrt) and install, upgrade, uninstall and purge
  (DD-WRT) in a temporary folder, with stub programs on `PATH` that record a call to
  `useradd`, `adduser` or their kin (none is made) and a stub for the init system: the files
  land and leave, the user is added once, settings and state survive upgrade and remove,
  and services are called in the right order.

**Untested until the owner runs it on the router:**

- that apk accepts the package (see "apk" above for the list of what is assumed);
- that opkg accepts the package (the outer tar.gz layout, the control file, a conffile that
  the package does not ship) and which argument its scripts get on an upgrade; the scripts
  take `upgrade` as "do not stop" and anything else as a remove [estimated];
- the init scripts themselves (see [dropin/dd-wrt.md](dropin/dd-wrt.md), 6.6), BusyBox `su`
  and `timeout`, procd's parameters, that `service_stopped` is called by this procd, that
  `/proc/<pid>/cmdline` and `su -c exec` give the tracking the scripts assume, and that hotplug's
  `ifup` comes after the default route is installed;
- `wickd install` is systemd's and is not used on either router: the packages are the install path, and
  the scripts' messages say so;
- that `/usr/local/bin` is on the right filesystem with room (OpenWrt keeps `/usr` in the
  read-only image on squashfs routers, but the overlay holds new files);
- on DD-WRT: that `.startup`, `.firewall` and `.wanup` files run in the order and at the
  moments assumed, including `wick-0-user.startup` running before `wick-helper.startup`
  (it is named to sort first), and that the user lines survive until each script runs;
- where wick keeps its state across reboots (`/var` is memory on both): not decided yet
  (dd-wrt.md, 6.6);
- running the program at all on MIPS (`docs/addons.md`).

## apk (OpenWrt 25.12)

OpenWrt 25.12 replaced opkg with apk, which does not read `.ipk` files. apk v3 packages are an
ADB binary file (typed, sorted blocks with hashes), written only by `apk mkpkg` from apk-tools 3
(25.12 ships 3.0.5). **The apk itself is not made on a laptop**: with no apk-tools to read a file
back, a hand-written ADB writer would be a format nobody checked, and the gate adds no tool. What
`package.sh` does make, and the tests check, is everything `apk mkpkg` takes, in
`wick-router-<version>-apk-stage-<arch>.tar.gz`:

| In the stage | What it is |
|---|---|
| `files/` | the root of the package: `usr/local/bin/wickd`, `etc/init.d/*`, the hotplug hook, plus `lib/apk/packages/wick-router.list` (every file) and `.conffiles` (`/etc/wick/wickd.json`), the two files OpenWrt's own packages carry |
| `scripts/post-install`, `post-upgrade` | the ipk's `postinst`: user, folders, services on at boot, helper and wickd restarted. apk runs the *new* package's `post-upgrade`, never `post-install`, on an upgrade, so both are the same file |
| `scripts/pre-deinstall`, `post-deinstall` | the ipk's `prerm` (stop, switch off) and `postrm` (keep settings; `WICK_PURGE=1` erases) |
| `INFO` | `name`, `version`, `description`, `arch`, `license`, `origin`, `url`, `maintainer`, `build-time`: one `KEY:VALUE` per line, each an `--info` argument |
| `build-apk.sh` | the call, written after OpenWrt 25.12's `include/package-pack.mk` |

The owner's step, on a Linux machine with apk-tools 3 (the OpenWrt SDK builds it as
`staging_dir/host/bin/apk`; Alpine 3.22 and later have `apk-tools`; or `APK=/path/to/apk`):

```sh
tar xzf wick-router-0.1.0-apk-stage-aarch64_cortex-a53.tar.gz
cd wick-router-0.1.0-apk-stage-aarch64_cortex-a53
fakeroot sh build-apk.sh ../wick-router-0.1.0-r1-aarch64_cortex-a53.apk
```

`fakeroot` (or root) makes the files in the package owned by 0:0, as OpenWrt does. The script runs

```sh
apk mkpkg --info name:wick-router --info version:0.1.0-r1 ... --info arch:aarch64_cortex-a53 \
  --script post-install:scripts/post-install --script post-upgrade:scripts/post-upgrade \
  --script pre-deinstall:scripts/pre-deinstall --script post-deinstall:scripts/post-deinstall \
  --files files --output OUT.apk
```

When apk-tools is on `PATH` where `package.sh` runs, it runs this itself and writes
`wick-router-<version>-r1-<arch>.apk` next to the stage (and the tests then open it with
`apk adbdump`). Otherwise it says so and the apk is not there.

Install on the router (apk v3 on OpenWrt 25.12):

```sh
scp wick-router-0.1.0-r1-aarch64_cortex-a53.apk root@192.168.1.1:/tmp/
ssh root@192.168.1.1 apk add --allow-untrusted /tmp/wick-router-0.1.0-r1-aarch64_cortex-a53.apk
```

`--allow-untrusted` is needed because the file is unsigned: apk checks signatures against the keys
in `/etc/apk/keys`, and the keys OpenWrt 25.12 ships are the OpenWrt project's, which signs its own
feeds' index. Upgrade is the same command with the newer file (apk runs `post-upgrade`); remove is
`apk del wick-router` (`WICK_PURGE=1 apk del wick-router` erases settings, state and the user).
Behaviour is the same as the opkg package: the same services, the same observe mode, the same
files kept.

**Two signatures, two jobs.** apk's signature (`apk adbsign --sign-key KEY.pem FILE`, the matching
public key copied to `/etc/apk/keys/` on the router, then no `--allow-untrusted`) says "this file
came from whoever holds that key" to apk. wick's own signature
([release-signing.md](release-signing.md): minisign, checked by `wickd verify-release` against the key
built into wickd, version never older than installed) says it to wickd, and covers the file the
owner releases. They do not replace each other: wick's key is not an apk key, and OpenWrt's key does not
sign wick. Until the owner makes an apk key the package is unsigned for apk and
`WICK_SIGN_HOOK` is the one place either signature is added (it is called for the stage and for
the `.apk`).

**Untested until the owner runs it on the router [estimated]:** that `apk mkpkg` accepts this
`INFO` and the `build-time` field (OpenWrt's own call does not pass it); that apk 3.0.5 passes the
arguments listed in `apk-package(5)` (`post-upgrade NEW OLD`, `pre-deinstall OLD`) and runs no
`pre-deinstall` on an upgrade (the scripts also stop on `PKG_UPGRADE=1`, which OpenWrt's own
scripts set); that `/lib/apk/packages/wick-router.list` and `.conffiles` are used by sysupgrade
the way OpenWrt's own packages' are; that `IPKG_INSTROOT` is set by OpenWrt's apk wrapper in an
image build (the scripts' image-build path is tested with it set by hand).
