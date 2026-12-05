#!/bin/sh
# Make the packages a router takes: an OpenWrt .ipk and a DD-WRT bundle, from a
# built wickd and the init scripts in init/ (docs/install.md says how to use them).
#
#   sh scripts/package.sh --binary PATH --arch ARCH [--version V] [--out DIR] [--kind ipk|dd-wrt|all]
#
#   --binary   a built wickd (the base build for the router's processor)
#   --arch     OpenWrt's name for the processor: mipsel_24kc, aarch64_cortex-a53, ...
#              (it goes into the control file and into both file names)
#   --version  default: the version in Cargo.toml
#   --out      where the files go, default dist/package
#   --kind     default all
#
# It writes, in the output folder:
#   wick-router_<version>_<arch>.ipk              OpenWrt (opkg)
#   wick-router-<version>-dd-wrt-<arch>.tar.gz    DD-WRT (install.sh, upgrade.sh, uninstall.sh)
#   SHA256SUMS                                    one line per package, sorted by name
#
# The same input gives the same bytes: every file gets the one time in
# SOURCE_DATE_EPOCH (default 1704067200, 2024-01-01), owner 0:0 by number,
# and names go in sorted order. Only tools a Mac has: sh, tar (bsdtar or GNU),
# gzip, shasum or sha256sum, awk, sed. The OpenWrt 25.12 apk format is not made
# here yet (docs/install.md says why and what is next).
#
# Signing is a hook, not a feature: when WICK_SIGN_HOOK names a program, it is
# run once per package as `HOOK <package-file>` after the package is written and
# before SHA256SUMS is made, and may add a `<package-file>.sig` beside it. A
# later lane brings the signing itself.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
epoch="${SOURCE_DATE_EPOCH:-1704067200}"
binary=""
arch=""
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
[ -n "$arch" ] || die "--arch is needed"
# The arch lands in file names and in the control file: letters, digits, _ - .
case "$arch" in
*[!A-Za-z0-9_.-]* | "") die "--arch may hold only letters, digits, _ - and ." ;;
esac
case "$kind" in ipk | dd-wrt | all) ;; *) die "--kind is ipk, dd-wrt or all" ;; esac
if [ -z "$version" ]; then
	version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$here/Cargo.toml" | head -1)
fi
case "$version" in
[0-9]*) ;;
*) die "no version found: give --version" ;;
esac
case "$version" in *[!A-Za-z0-9.+~_-]*) die "--version holds a character a package version may not" ;; esac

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

# --- OpenWrt: an .ipk is a gzip'd tar of debian-binary, control.tar.gz, data.tar.gz.
make_ipk() {
	name="wick-router_${version}_${arch}.ipk"
	root="$work/ipk"
	rm -rf "$root"
	mkdir -p "$root/data/usr/local/bin" "$root/data/etc/init.d" "$root/data/etc/hotplug.d/iface" "$root/control"
	cp "$binary" "$root/data/usr/local/bin/wickd"
	chmod 0755 "$root/data/usr/local/bin/wickd"
	for s in wick-helper wick-apply-kept wick-apply-kept-network wickd; do
		cp "$here/init/openwrt/$s" "$root/data/etc/init.d/$s"
		chmod 0755 "$root/data/etc/init.d/$s"
	done
	# hotplug sources this file, so it needs no execute bit.
	cp "$here/init/openwrt/hotplug-iface-wick-apply-kept-network" "$root/data/etc/hotplug.d/iface/90-wick-apply-kept-network"
	chmod 0644 "$root/data/etc/hotplug.d/iface/90-wick-apply-kept-network"
	chmod 0755 "$root/data/usr" "$root/data/usr/local" "$root/data/usr/local/bin" "$root/data/etc" "$root/data/etc/init.d" \
		"$root/data/etc/hotplug.d" "$root/data/etc/hotplug.d/iface"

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
		echo "Description: Router software in Rust: Wi-Fi, addresses, routes and the rest, as pages, a JSON API and MCP. Starts in observe mode."
	} > "$root/control/control"
	# What the owner changes stays across an upgrade and a remove (wickd writes this file
	# when the owner first sets wick up; the package does not ship it).
	echo "/etc/wick/wickd.json" > "$root/control/conffiles"
	for s in postinst prerm postrm; do
		{
			echo "#!/bin/sh"
			# Each script uses only some of the library's functions and names.
			echo "# shellcheck disable=SC2329,SC2034"
			cat "$here/packaging/openwrt/lib.sh" "$here/packaging/openwrt/$s.sh"
		} > "$root/control/$s"
		chmod 0755 "$root/control/$s"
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
	for f in *.ipk *.tar.gz; do
		[ -e "$f" ] && echo "$f"
	done | LC_ALL=C sort | while IFS= read -r f; do sum "$f"; done > SHA256SUMS
)
for f in $made; do
	printf '%s  %s bytes\n' "$f" "$(size_of "$out/$f")"
done
echo "SHA256SUMS written in $out"
