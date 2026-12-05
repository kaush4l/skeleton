#!/bin/sh
# Make the packages a router takes: an OpenWrt 25.12 .apk, an OpenWrt .ipk (older
# OpenWrt) and a DD-WRT bundle, from a built wickd and the init scripts in init/
# (docs/install.md says how to use them).
#
#   sh scripts/package.sh --binary PATH [--arch ARCH] [--version V] [--out DIR] [--kind apk|ipk|dd-wrt|all]
#
#   --binary   a built wickd (the base build for the router's processor)
#   --arch     OpenWrt's name for the processor, default aarch64_cortex-a53 (the Xiaomi
#              Redmi AX6S); mipsel_24kc is the other one gated
#              (it goes into the metadata and into the file names)
#   --version  default: the version in Cargo.toml
#   --out      where the files go, default dist/package
#   --kind     default all
#
# It writes, in the output folder:
#   wick-router-<version>-apk-stage-<arch>.tar.gz OpenWrt 25.12 (apk v3), STAGED: the file tree,
#                                                 the scripts, the metadata and build-apk.sh, the
#                                                 one `apk mkpkg` call that makes the package
#   wick-router-<version>-r1-<arch>.apk           the apk itself, ONLY when apk-tools is on PATH
#                                                 (or APK=/path/to/apk): the stage's build-apk.sh is run
#   wick-router_<version>_<arch>.ipk              OpenWrt up to 24.10 (opkg)
#   wick-router-<version>-dd-wrt-<arch>.tar.gz    DD-WRT (install.sh, upgrade.sh, uninstall.sh)
#   SHA256SUMS                                    one line per package, sorted by name
#
# Why the apk is staged: an apk v3 package is an ADB binary file (typed blocks, sorted
# arrays, hashes), only apk-tools writes it, and writing it here with no apk-tools to read
# it back would be a format nobody checked. So the staging is what this script owns and
# the tests check; the one tool call is the owner's step on Linux (docs/install.md).
#
# The same input gives the same bytes: every file gets the one time in
# SOURCE_DATE_EPOCH (default 1704067200, 2024-01-01), owner 0:0 by number,
# and names go in sorted order (the .apk itself is whatever apk-tools writes: not claimed
# to be the same bytes). Only tools a Mac has: sh, tar (bsdtar or GNU), gzip, shasum or
# sha256sum, awk, sed.
#
# Signing is a hook, not a feature: when WICK_SIGN_HOOK names a program, it is
# run once per package as `HOOK <package-file>` after the package is written and
# before SHA256SUMS is made, and may add a `<package-file>.sig` beside it. A
# later lane brings the signing itself.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
epoch="${SOURCE_DATE_EPOCH:-1704067200}"
binary=""
arch="aarch64_cortex-a53"
version=""
out="$here/dist/package"
kind=all

die() {
	echo "package.sh: $1" >&2
	exit 1
}

while [ "$#" -gt 0 ]; do
	case "$1" in
	--binary) binary="${2:-}"; shift 2 ;;
	--arch) arch="${2:-}"; shift 2 ;;
	--version) version="${2:-}"; shift 2 ;;
	--out) out="${2:-}"; shift 2 ;;
	--kind) kind="${2:-}"; shift 2 ;;
	*) die "unknown argument $1 (see the top of this file)" ;;
	esac
done

[ -n "$binary" ] || die "--binary is needed"
[ -f "$binary" ] || die "no such file: $binary"
[ -n "$arch" ] || die "--arch is empty"
# The arch lands in file names and in the control file: letters, digits, _ - .
case "$arch" in
*[!A-Za-z0-9_.-]* | "") die "--arch may hold only letters, digits, _ - and ." ;;
esac
case "$kind" in apk | ipk | dd-wrt | all) ;; *) die "--kind is apk, ipk, dd-wrt or all" ;; esac
if [ -z "$version" ]; then
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)
fi
case "$version" in
[0-9]*) ;;
*) die "no version found: give --version" ;;
esac
case "$version" in *[!A-Za-z0-9.+~_-]*) die "--version holds a character a package version may not" ;; esac
# apk's version grammar is stricter than opkg's: numbers with dots, a letter, _suffixes, ~hash,
# then -r<n> (apk-package(5)). A release number is added below, so the version has no -r.
apk_version="$version-r1"
if ! printf '%s\n' "$apk_version" | grep -Eq '^[0-9]+(\.[0-9]+)*[a-z]?(_(alpha|beta|pre|rc|p)[0-9]*)*(~[0-9a-f]+)?-r[0-9]+$'; then
	if [ "$kind" = apk ] || [ "$kind" = all ]; then
		die "version $version is not an apk version (digits and dots, optional _rc1 style suffix): see apk-package(5)"
	fi
fi

mkdir -p "$out"
out=$(cd "$out" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/wick-package.XXXXXX")
trap 'rm -rf "$work"' EXIT INT TERM

# The time stamp touch wants (YYYYMMDDhhmm.ss, UTC) for the epoch, on a Mac and on GNU.
stamp=$(date -u -d "@$epoch" +%Y%m%d%H%M.%S 2>/dev/null || date -u -r "$epoch" +%Y%m%d%H%M.%S)

# GNU tar and bsdtar spell the same options differently.
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
	tar_flavour=gnu
else
	tar_flavour=bsd
fi

# fix_times FOLDER: every file and folder in it gets the one time.
fix_times() {
	find "$1" -print | while IFS= read -r path; do
		TZ=UTC touch -h -t "$stamp" "$path"
	done
}

# make_tar FOLDER FILE: the folder's contents (paths start with ./), sorted, owner 0:0,
# no extra Mac metadata, gzip without a name or time inside.
make_tar() {
	(
		cd "$1"
		find . -mindepth 1 -print | LC_ALL=C sort > "$work/list"
		if [ "$tar_flavour" = gnu ]; then
			tar --no-recursion --numeric-owner --owner=0 --group=0 --format=ustar -cf - -T "$work/list"
		else
			COPYFILE_DISABLE=1 tar -n --numeric-owner --uid 0 --gid 0 --uname '' --gname '' \
				--format ustar --no-mac-metadata --no-xattrs --no-acls -cf - -T "$work/list"
		fi
	) | gzip -n -9 > "$2"
}

size_of() { wc -c < "$1" | tr -d ' '; }

sign_hook() {
	if [ -n "${WICK_SIGN_HOOK:-}" ]; then
		"$WICK_SIGN_HOOK" "$1" || die "the signing hook failed on $1"
	fi
}

# lay_files ROOT: the files both OpenWrt packages put on the router, under ROOT.
lay_files() {
	mkdir -p "$1/usr/local/bin" "$1/etc/init.d" "$1/etc/hotplug.d/iface"
	cp "$binary" "$1/usr/local/bin/wickd"
	chmod 0755 "$1/usr/local/bin/wickd"
	for s in wick-helper wick-apply-kept wick-apply-kept-network wickd; do
		cp "$here/init/openwrt/$s" "$1/etc/init.d/$s"
		chmod 0755 "$1/etc/init.d/$s"
	done
	# hotplug sources this file, so it needs no execute bit.
	cp "$here/init/openwrt/hotplug-iface-wick-apply-kept-network" "$1/etc/hotplug.d/iface/90-wick-apply-kept-network"
	chmod 0644 "$1/etc/hotplug.d/iface/90-wick-apply-kept-network"
	chmod 0755 "$1/usr" "$1/usr/local" "$1/usr/local/bin" "$1/etc" "$1/etc/init.d" \
		"$1/etc/hotplug.d" "$1/etc/hotplug.d/iface"
}

# write_script SOURCE DEST: a package script: the shared library, then the script's own part.
write_script() {
	{
		echo "#!/bin/sh"
		# Each script uses only some of the library's functions and names.
		echo "# shellcheck disable=SC2329,SC2034"
		cat "$here/packaging/openwrt/lib.sh" "$here/packaging/openwrt/$1.sh"
	} > "$2"
	chmod 0755 "$2"
}

# What the owner changes stays across an upgrade and a remove (wickd writes this file
# when the owner first sets wick up; the package does not ship it).
conffile=/etc/wick/wickd.json
description="Router software in Rust: Wi-Fi, addresses, routes and the rest, as pages, a JSON API and MCP. Starts in observe mode."

# --- OpenWrt up to 24.10: an .ipk is a gzip'd tar of debian-binary, control.tar.gz, data.tar.gz.
make_ipk() {
	name="wick-router_${version}_${arch}.ipk"
	root="$work/ipk"
	rm -rf "$root"
	mkdir -p "$root/data" "$root/control"
	lay_files "$root/data"

	installed=$(($(size_of "$binary") + $(cat "$root"/data/etc/init.d/* "$root"/data/etc/hotplug.d/iface/* | wc -c | tr -d ' ')))
	{
		echo "Package: wick-router"
		echo "Version: $version"
		echo "Depends:"
		echo "Source: https://github.com/wick-router/wick-router"
		echo "SourceName: wick-router"
		echo "License: MIT OR Apache-2.0"
		echo "Section: net"
		echo "Maintainer: wick-router <wick-router@localhost>"
		echo "Architecture: $arch"
		echo "Installed-Size: $installed"
		echo "SourceDateEpoch: $epoch"
		echo "Description: $description"
	} > "$root/control/control"
	echo "$conffile" > "$root/control/conffiles"
	for s in postinst prerm postrm; do
		write_script "$s" "$root/control/$s"
	done
	chmod 0644 "$root/control/control" "$root/control/conffiles"
	chmod 0755 "$root/control" "$root/data"
	printf '2.0\n' > "$root/debian-binary"
	chmod 0644 "$root/debian-binary"

	fix_times "$root"
	mkdir "$root/outer"
	make_tar "$root/control" "$root/outer/control.tar.gz"
	make_tar "$root/data" "$root/outer/data.tar.gz"
	cp "$root/debian-binary" "$root/outer/debian-binary"
	fix_times "$root/outer"
	make_tar "$root/outer" "$out/$name"
	sign_hook "$out/$name"
	echo "$name"
}

# --- OpenWrt 25.12: an apk v3 package, staged. The tree is what OpenWrt's own packaging
# (include/package-pack.mk, `apk mkpkg --files IDIR --script TYPE:FILE --info KEY:VALUE`)
# is given, so build-apk.sh is the same call.
#   files/                 the root of the package, plus lib/apk/packages/wick-router.list (every
#                          file, as OpenWrt's sysupgrade and scripts read it) and .conffiles
#   scripts/               post-install, post-upgrade (the same as post-install: apk runs the NEW
#                          package's post-upgrade, never post-install, on an upgrade), pre-deinstall,
#                          post-deinstall: the ipk's postinst, prerm and postrm
#   INFO                   one KEY:VALUE per line, each one an --info argument
#   build-apk.sh           the call
make_apk() {
	name="wick-router-${version}-apk-stage-${arch}.tar.gz"
	top="wick-router-${version}-apk-stage-${arch}"
	root="$work/apk"
	rm -rf "$root"
	mkdir -p "$root/$top/files" "$root/$top/scripts"
	lay_files "$root/$top/files"
	mkdir -p "$root/$top/files/lib/apk/packages"
	chmod 0755 "$root/$top/files/lib" "$root/$top/files/lib/apk" "$root/$top/files/lib/apk/packages"
	pkglist="$root/$top/files/lib/apk/packages/wick-router"
	(cd "$root/$top/files" && find . \( -type f -o -type l \) -print | sed 's|^\.||' | LC_ALL=C sort) > "$pkglist.list"
	echo "$conffile" > "$pkglist.conffiles"
	chmod 0644 "$pkglist.list" "$pkglist.conffiles"
	write_script postinst "$root/$top/scripts/post-install"
	cp "$root/$top/scripts/post-install" "$root/$top/scripts/post-upgrade"
	write_script prerm "$root/$top/scripts/pre-deinstall"
	write_script postrm "$root/$top/scripts/post-deinstall"
	{
		echo "name:wick-router"
		echo "version:$apk_version"
		echo "description:$description"
		echo "arch:$arch"
		echo "license:MIT OR Apache-2.0"
		echo "origin:wick-router"
		echo "url:https://github.com/wick-router/wick-router"
		echo "maintainer:wick-router <wick-router@localhost>"
		echo "build-time:$epoch"
	} > "$root/$top/INFO"
	chmod 0644 "$root/$top/INFO"
	cat > "$root/$top/build-apk.sh" <<'RECIPE'
#!/bin/sh
# Makes the OpenWrt 25.12 package from this folder: `sh build-apk.sh OUTPUT.apk`.
# Needs apk-tools 3 (OpenWrt's SDK builds it as staging_dir/host/bin/apk; Alpine 3.22+ has
# apk-tools; or set APK=/path/to/apk). Run it as root or under fakeroot, so the files in the
# package are owned by 0:0 as OpenWrt's own packages are: `fakeroot sh build-apk.sh out.apk`.
# The package is not signed: the router needs `apk add --allow-untrusted FILE`, or sign it
# first with `apk adbsign --sign-key KEY.pem FILE` and put the public key in /etc/apk/keys.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
apk_bin="${APK:-apk}"
out="${1:?usage: sh build-apk.sh OUTPUT.apk}"
command -v "$apk_bin" > /dev/null 2>&1 || { echo "build-apk.sh: no apk-tools ($apk_bin)" >&2; exit 1; }
set --
while IFS= read -r line; do
	set -- "$@" --info "$line"
done < "$here/INFO"
exec "$apk_bin" mkpkg "$@" \
	--script "post-install:$here/scripts/post-install" \
	--script "post-upgrade:$here/scripts/post-upgrade" \
	--script "pre-deinstall:$here/scripts/pre-deinstall" \
	--script "post-deinstall:$here/scripts/post-deinstall" \
	--files "$here/files" \
	--output "$out"
RECIPE
	chmod 0755 "$root/$top/build-apk.sh"
	chmod 0755 "$root/$top" "$root/$top/files" "$root/$top/scripts"
	fix_times "$root"
	make_tar "$root" "$out/$name"
	sign_hook "$out/$name"
	echo "$name"
	# The package itself, when apk-tools is here: the very same recipe, the owner's files untouched.
	apk_bin="${APK:-apk}"
	if command -v "$apk_bin" > /dev/null 2>&1; then
		apk_name="wick-router-${apk_version}-${arch}.apk"
		APK="$apk_bin" sh "$root/$top/build-apk.sh" "$out/$apk_name" >&2 || die "apk mkpkg failed"
		sign_hook "$out/$apk_name"
		echo "$apk_name"
	else
		echo "package.sh: apk-tools not found: the apk is staged, not built (docs/install.md, apk)" >&2
	fi
}

# --- DD-WRT: a folder with three scripts and the files; the scripts lay them on /jffs.
make_dd_wrt() {
	name="wick-router-${version}-dd-wrt-${arch}.tar.gz"
	top="wick-router-${version}-dd-wrt-${arch}"
	root="$work/ddwrt"
	rm -rf "$root"
	mkdir -p "$root/$top/files/jffs/usr/local/bin" "$root/$top/files/jffs/etc/config"
	cp "$binary" "$root/$top/files/jffs/usr/local/bin/wickd"
	chmod 0755 "$root/$top/files/jffs/usr/local/bin/wickd"
	for s in wick-helper.startup wickd.startup wick-apply-kept.firewall wick-apply-kept-network.wanup; do
		cp "$here/init/dd-wrt/$s" "$root/$top/files/jffs/etc/config/$s"
		chmod 0755 "$root/$top/files/jffs/etc/config/$s"
	done
	# Runs before wick-helper.startup (names are taken in order): DD-WRT rebuilds
	# /etc/passwd at every boot, so the user wick is added again each time.
	cp "$here/packaging/dd-wrt/wick-0-user.startup" "$root/$top/files/jffs/etc/config/wick-0-user.startup"
	chmod 0755 "$root/$top/files/jffs/etc/config/wick-0-user.startup"
	for s in install.sh upgrade.sh uninstall.sh; do
		cp "$here/packaging/dd-wrt/$s" "$root/$top/$s"
		chmod 0755 "$root/$top/$s"
	done
	cp "$here/packaging/dd-wrt/lib.sh" "$root/$top/lib.sh"
	chmod 0644 "$root/$top/lib.sh"
	case "$arch" in
	mips*) target=mipsel-unknown-linux-musl ;;
	aarch64*) target=aarch64-unknown-linux-musl ;;
	*) target=unknown ;;
	esac
	# The version, the processor, and the Rust target (verify-release's --target).
	printf '%s\n%s\n%s\n' "$version" "$arch" "$target" > "$root/$top/VERSION"
	chmod 0644 "$root/$top/VERSION"
	chmod 0755 "$root/$top" "$root/$top/files" "$root/$top/files/jffs" "$root/$top/files/jffs/usr" \
		"$root/$top/files/jffs/usr/local" "$root/$top/files/jffs/usr/local/bin" \
		"$root/$top/files/jffs/etc" "$root/$top/files/jffs/etc/config"
	fix_times "$root"
	make_tar "$root" "$out/$name"
	sign_hook "$out/$name"
	echo "$name"
}

made=""
if [ "$kind" = apk ] || [ "$kind" = all ]; then
	made="$made $(make_apk)"
fi
if [ "$kind" = ipk ] || [ "$kind" = all ]; then
	made="$made $(make_ipk)"
fi
if [ "$kind" = dd-wrt ] || [ "$kind" = all ]; then
	made="$made $(make_dd_wrt)"
fi

# The checksums: one line per package made now, sorted by name. A line for a package
# from an earlier run stays, so one list covers the folder.
if command -v sha256sum >/dev/null 2>&1; then
	sum() { sha256sum "$@"; }
else
	sum() { shasum -a 256 "$@"; }
fi
(
	cd "$out"
	for f in *.apk *.ipk *.tar.gz; do
		[ -e "$f" ] && echo "$f"
	done | LC_ALL=C sort | while IFS= read -r f; do sum "$f"; done > SHA256SUMS
)
for f in $made; do
	printf '%s  %s bytes\n' "$f" "$(size_of "$out/$f")"
done
echo "SHA256SUMS written in $out"
