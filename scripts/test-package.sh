#!/bin/sh
# Off-device tests of the packages (docs/install.md). Nothing here touches the real
# system: every install, upgrade and removal runs in a temporary folder, with stub
# programs first on PATH that record it if a script reaches for useradd, adduser or
# their kin, and a stub in place of the init system.
#
#   sh scripts/test-package.sh [PACKAGE_FOLDER]
#
# It builds a pair of packages from a made-up wickd (twice, to see the bytes are the
# same), then checks them. With PACKAGE_FOLDER (the gate gives the folder holding the
# real packages) it checks those too: contents, modes, syntax, and the dry runs.
# The checks: the packages unpack and hold the right files with the right modes and
# owner 0; every script passes `sh -n` and, when installed, shellcheck; install,
# upgrade and uninstall put files where they belong and take them away again, keep the
# owner's settings and state, and call the init system in the right order.
set -eu

here=$(cd "$(dirname "$0")/.." && pwd)
real_folder="${1:-}"
tmp=$(mktemp -d "${TMPDIR:-/tmp}/wick-package-test.XXXXXX")
trap 'rm -rf "${tmp:?}"' EXIT INT TERM
failures=0

fail() {
	echo "FAIL: $1" >&2
	failures=$((failures + 1))
}

ok() {
	echo "ok: $1"
}

# expect_file PATH LABEL: a file or link must be there.
expect_file() {
	if [ -e "$1" ] || [ -L "$1" ]; then ok "$2"; else fail "$2 ($1 is missing)"; fi
}

expect_gone() {
	if [ -e "$1" ] || [ -L "$1" ]; then fail "$2 ($1 is still there)"; else ok "$2"; fi
}

expect_text() {
	if grep -q -e "$2" "$1" 2>/dev/null; then ok "$3"; else fail "$3 (no line '$2' in $1)"; fi
}

expect_no_text() {
	if grep -q -e "$2" "$1" 2>/dev/null; then fail "$3 ('$2' found in $1)"; else ok "$3"; fi
}

# The mode of a file in octal, the same on a Mac and on Linux.
mode_of() {
	stat -c "%a" "$1" 2>/dev/null || stat -f "%Lp" "$1"
}

expect_mode() {
	m=$(mode_of "$1")
	if [ "$m" = "$2" ]; then ok "$3"; else fail "$3 (mode $m, wanted $2)"; fi
}

# wipe FOLDER: erase a folder under the test's own temporary folder, never anything else.
wipe() {
	case "$1" in
	"$tmp"/?*) rm -rf "${1:?}" ;;
	*) fail "wipe refused $1: not under the test's folder" ;;
	esac
}

# --- Stubs: programs the scripts must never really run.
stubs="$tmp/stubs"
mkdir -p "$stubs"
for p in useradd adduser addgroup groupadd userdel deluser usermod; do
	printf '#!/bin/sh\necho "stub %s called: a script reached for it" >> "%s/forbidden"\nexit 1\n' "$p" "$tmp" > "$stubs/$p"
	chmod +x "$stubs/$p"
done
printf '#!/bin/sh\nexit 0\n' > "$stubs/logger"
# chown would fail for a test that is not root, so it only records.
printf '#!/bin/sh\necho "chown $*" >> "%s/calls"\nexit 0\n' "$tmp" > "$stubs/chown"
# The one program the scripts call for a service: WICK_SVC_CMD <service> <action>.
# shellcheck disable=SC2016
printf '#!/bin/sh\necho "$1 $2" >> "%s/calls"\n' "$tmp" > "$stubs/svc"
chmod +x "$stubs/logger" "$stubs/chown" "$stubs/svc"
PATH="$stubs:$PATH"
export PATH

reset_calls() {
	: > "$tmp/calls"
	rm -f "$tmp/forbidden"
}

no_forbidden() {
	if [ -e "$tmp/forbidden" ]; then fail "$1: $(cat "$tmp/forbidden")"; else ok "$1: no forbidden program was called"; fi
}

# calls_are LABEL "a b|c d|": the recorded service calls, in order, must be exactly
# these (chown lines are about files, not services).
calls_are() {
	got=$(grep -v '^chown ' "$tmp/calls" | tr '\n' '|')
	if [ "$got" = "$2" ]; then ok "$1: services called in order"; else fail "$1: services called '$got', wanted '$2'"; fi
}

# --- Scripts: syntax and shellcheck.
lint_script() {
	sh -n "$1" || fail "sh -n: $1"
	if command -v shellcheck >/dev/null 2>&1; then
		# -s sh: BusyBox sh is POSIX. SC1091: a sourced file is checked on its own.
		shellcheck -s sh -e SC1091 "$1" || fail "shellcheck: $1"
	fi
}

echo "== scripts in the repository"
for f in "$here"/scripts/package.sh "$here"/scripts/test-package.sh "$here"/packaging/dd-wrt/*.sh \
	"$here"/packaging/dd-wrt/wick-0-user.startup; do
	lint_script "$f"
done
if ! command -v shellcheck >/dev/null 2>&1; then
	# WICK_REQUIRE_SHELLCHECK=1 (CI) makes a missing shellcheck a failure, not a note.
	if [ "${WICK_REQUIRE_SHELLCHECK:-0}" = "1" ]; then
		fail "shellcheck is not installed and WICK_REQUIRE_SHELLCHECK=1"
	else
		echo "NOT CHECKED: shellcheck is not installed: only sh -n ran"
	fi
fi

# --- Making the packages.
fake="$tmp/fake/wickd"
mkdir -p "$tmp/fake"
printf 'made-up wickd, first version' > "$fake"
chmod 0755 "$fake"
echo "== building from a made-up wickd"
sh "$here/scripts/package.sh" --binary "$fake" --arch mipsel_24kc --out "$tmp/build1" > /dev/null
sh "$here/scripts/package.sh" --binary "$fake" --arch mipsel_24kc --out "$tmp/build2" > /dev/null
if cmp -s "$tmp/build1/SHA256SUMS" "$tmp/build2/SHA256SUMS"; then ok "two builds give the same bytes"; else fail "two builds differ"; fi
printf 'made-up wickd, second version' > "$fake"
sh "$here/scripts/package.sh" --binary "$fake" --arch mipsel_24kc --out "$tmp/build3" > /dev/null
if cmp -s "$tmp/build1/SHA256SUMS" "$tmp/build3/SHA256SUMS"; then fail "a changed binary gave the same package"; else ok "a changed binary gives another package"; fi

# --- The OpenWrt package.
# check_ipk FILE LABEL: contents, modes, scripts. The unpacked parts stay in
# $tmp/unpack-LABEL for the dry run.
check_ipk() {
	f="$1"
	d="$tmp/unpack-$2"
	wipe "$d"
	mkdir -p "$d/outer" "$d/control" "$d/data"
	tar xzf "$f" -C "$d/outer" || { fail "$2: the .ipk does not unpack"; return; }
	for part in debian-binary control.tar.gz data.tar.gz; do
		expect_file "$d/outer/$part" "$2: .ipk holds $part"
	done
	if [ "$(cat "$d/outer/debian-binary")" = "2.0" ]; then ok "$2: debian-binary says 2.0"; else fail "$2: debian-binary"; fi
	tar xzf "$d/outer/control.tar.gz" -C "$d/control"
	tar xzf "$d/outer/data.tar.gz" -C "$d/data"
	for k in control conffiles postinst prerm postrm; do
		expect_file "$d/control/$k" "$2: control.tar.gz holds $k"
	done
	expect_text "$d/control/control" '^Package: wick-router$' "$2: control names the package"
	expect_text "$d/control/control" '^Architecture: ' "$2: control names the architecture"
	expect_text "$d/control/control" '^Version: [0-9]' "$2: control has a version"
	expect_text "$d/control/conffiles" '^/etc/wick/wickd.json$' "$2: conffiles keeps the owner's settings"
	expect_mode "$d/data/usr/local/bin/wickd" 755 "$2: wickd is 0755"
	expect_mode "$d/data/etc/hotplug.d/iface/90-wick-apply-kept-network" 644 "$2: the hotplug hook is 0644 (it is sourced)"
	if cmp -s "$d/data/etc/hotplug.d/iface/90-wick-apply-kept-network" "$here/init/openwrt/hotplug-iface-wick-apply-kept-network"; then ok "$2: the hotplug hook is the one in init/openwrt"; else fail "$2: the hotplug hook differs from init/openwrt"; fi
	for s in wick-helper wick-apply-kept wick-apply-kept-network wickd; do
		expect_mode "$d/data/etc/init.d/$s" 755 "$2: init script $s is 0755"
		if cmp -s "$d/data/etc/init.d/$s" "$here/init/openwrt/$s"; then ok "$2: $s is the one in init/openwrt"; else fail "$2: $s differs from init/openwrt"; fi
	done
	for s in postinst prerm postrm; do
		expect_mode "$d/control/$s" 755 "$2: $s is 0755"
		lint_script "$d/control/$s"
	done
	# Owner 0:0 in every entry, at every level.
	for part in "$f" "$d/outer/control.tar.gz" "$d/outer/data.tar.gz"; do
		bad=$(tar tvzf "$part" | awk '$3 != "0" || $4 != "0"' | wc -l | tr -d ' ')
		if [ "$bad" = 0 ]; then ok "$2: $(basename "$part") is all owner 0:0"; else fail "$2: $(basename "$part") has $bad entries not owned by 0:0"; fi
	done
	for part in "$f" "$d/outer/data.tar.gz"; do
		tar tzf "$part" | sed 's|/$||' > "$d/names"
		if LC_ALL=C sort "$d/names" | cmp -s - "$d/names"; then ok "$2: $(basename "$part") is in sorted order"; else fail "$2: $(basename "$part") is not sorted"; fi
	done
}

# dry_run_ipk LABEL: install, upgrade, remove and purge in a folder.
dry_run_ipk() {
	old="$tmp/unpack-$1"
	root="$tmp/root-ipk-$1"
	wipe "$root"
	mkdir -p "$root/etc"
	# A router's /etc/passwd already has others in it.
	printf 'root:x:0:0:root:/root:/bin/ash\nnobody:x:65534:65534:nobody:/var:/bin/false\n' > "$root/etc/passwd"
	printf 'root:x:0:\nnogroup:x:65534:\n' > "$root/etc/group"
	cp "$root/etc/passwd" "$tmp/passwd-before"
	export WICK_ROOT="$root"
	export WICK_SVC_CMD="$stubs/svc"

	# Install: unpack the data as opkg does, then postinst.
	reset_calls
	tar xzf "$old/outer/data.tar.gz" -C "$root"
	sh "$old/control/postinst" > /dev/null
	expect_file "$root/usr/local/bin/wickd" "$1 install: wickd is laid down"
	expect_file "$root/etc/init.d/wickd" "$1 install: the init scripts are laid down"
	expect_text "$root/etc/passwd" '^wick:x:1100:1100:' "$1 install: the user wick was added"
	expect_text "$root/etc/group" '^wick:x:1100:' "$1 install: the group wick was added"
	expect_text "$root/etc/passwd" '^root:' "$1 install: the other users are still there"
	expect_file "$root/etc/wick" "$1 install: the settings folder exists"
	expect_file "$root/var/lib/wick-helper" "$1 install: the helper's state folder exists"
	expect_mode "$root/var/lib/wick-helper" 700 "$1 install: the helper's state folder is 0700"
	expect_mode "$root/etc/wick" 700 "$1 install: the settings folder is 0700"
	expect_mode "$root/var/lib/wick" 700 "$1 install: the state folder is 0700"
	expect_text "$tmp/calls" '^chown wick:wick .*/etc/wick' "$1 install: the settings folder is given to wick"
	expect_file "$root/etc/hotplug.d/iface/90-wick-apply-kept-network" "$1 install: the hotplug hook is laid down"
	calls_are "$1 install" "wick-helper enable|wick-apply-kept enable|wick-apply-kept-network enable|wickd enable|wick-helper restart|wickd restart|"
	no_forbidden "$1 install"

	# The owner uses it: settings and state appear.
	echo '{"mode":"observe"}' > "$root/etc/wick/wickd.json"
	echo 'journal line' > "$root/var/lib/wick/journal"
	# Upgrade: prerm upgrade, the new data over the old, postinst. A marker stands for
	# the old binary.
	echo 'the old binary' > "$root/usr/local/bin/wickd"
	reset_calls
	sh "$old/control/prerm" upgrade > /dev/null
	tar xzf "$old/outer/data.tar.gz" -C "$root"
	sh "$old/control/postinst" > /dev/null
	if [ "$(cat "$root/usr/local/bin/wickd")" != "the old binary" ]; then ok "$1 upgrade: wickd was replaced"; else fail "$1 upgrade: wickd is still the old one"; fi
	expect_text "$root/etc/wick/wickd.json" 'observe' "$1 upgrade: the owner's settings are kept"
	expect_text "$root/var/lib/wick/journal" 'journal line' "$1 upgrade: the state is kept"
	n=$(grep -c '^wick:' "$root/etc/passwd")
	if [ "$n" = 1 ]; then ok "$1 upgrade: the user was not added twice"; else fail "$1 upgrade: $n wick lines in passwd"; fi
	n=$(grep -c '^wick:' "$root/etc/group")
	if [ "$n" = 1 ]; then ok "$1 upgrade: the group was not added twice"; else fail "$1 upgrade: $n wick lines in group"; fi
	calls_are "$1 upgrade" "wick-helper enable|wick-apply-kept enable|wick-apply-kept-network enable|wickd enable|wick-helper restart|wickd restart|"
	no_forbidden "$1 upgrade"

	# Remove: prerm, then the files the data tar lists go (as opkg does), then postrm.
	reset_calls
	sh "$old/control/prerm" remove > /dev/null
	calls_are "$1 remove" "wickd stop|wick-helper stop|wick-helper disable|wick-apply-kept disable|wick-apply-kept-network disable|wickd disable|"
	tar tzf "$old/outer/data.tar.gz" | sed 's|^\./||' | grep -v '/$' | while IFS= read -r p; do
		rm -f "${root:?}/${p:?}"
	done
	sh "$old/control/postrm" remove > /dev/null
	expect_gone "$root/usr/local/bin/wickd" "$1 remove: wickd is gone"
	expect_gone "$root/etc/init.d/wickd" "$1 remove: the init scripts are gone"
	expect_text "$root/etc/wick/wickd.json" 'observe' "$1 remove: the owner's settings stay"
	expect_text "$root/var/lib/wick/journal" 'journal line' "$1 remove: the state stays"
	expect_text "$root/etc/passwd" '^wick:' "$1 remove: the user stays"
	no_forbidden "$1 remove"

	# Purge: the settings, state and user go.
	WICK_PURGE=1 sh "$old/control/postrm" remove > /dev/null
	expect_gone "$root/etc/wick" "$1 purge: the settings are erased"
	expect_gone "$root/var/lib/wick" "$1 purge: the state are erased"
	expect_no_text "$root/etc/passwd" '^wick:' "$1 purge: the user is removed"
	expect_no_text "$root/etc/group" '^wick:' "$1 purge: the group is removed"
	if cmp -s "$root/etc/passwd" "$tmp/passwd-before"; then ok "$1 purge: passwd is as it was"; else fail "$1 purge: passwd differs from before"; fi

	# No live system and no service command: an image build. The boot links are made
	# and nothing is called.
	wipe "$root"
	mkdir -p "$root"
	unset WICK_SVC_CMD
	reset_calls
	tar xzf "$old/outer/data.tar.gz" -C "$root"
	IPKG_INSTROOT="$root" sh "$old/control/postinst" > /dev/null
	expect_file "$root/etc/rc.d/S17wick-helper" "$1 image build: the helper is linked to start at boot"
	expect_file "$root/etc/rc.d/S95wickd" "$1 image build: wickd is linked to start at boot"
	if ! grep -qv '^chown ' "$tmp/calls"; then ok "$1 image build: no service was called"; else fail "$1 image build: a service was called"; fi
	IPKG_INSTROOT="$root" sh "$old/control/prerm" remove > /dev/null
	expect_gone "$root/etc/rc.d/S95wickd" "$1 image build: remove takes the link away"
	# IPKG_NO_SCRIPT=1 makes the scripts do nothing.
	wipe "$root"
	mkdir -p "$root"
	IPKG_NO_SCRIPT=1 sh "$old/control/postinst" > /dev/null
	expect_gone "$root/etc/passwd" "$1: IPKG_NO_SCRIPT=1 does nothing"
	unset WICK_ROOT
}

# --- The DD-WRT bundle.
# check_ddwrt FILE LABEL: sets BUNDLE to the unpacked folder.
check_ddwrt() {
	f="$1"
	d="$tmp/unpack-$2"
	wipe "$d"
	mkdir -p "$d"
	tar xzf "$f" -C "$d" || { fail "$2: the bundle does not unpack"; return; }
	b=$(ls "$d")
	if [ "$(echo "$b" | wc -l | tr -d ' ')" = 1 ]; then ok "$2: one folder at the top"; else fail "$2: more than one entry at the top"; fi
	b="$d/$b"
	for s in install.sh upgrade.sh uninstall.sh; do
		expect_mode "$b/$s" 755 "$2: $s is 0755"
		lint_script "$b/$s"
	done
	expect_file "$b/lib.sh" "$2: lib.sh is there"
	expect_file "$b/VERSION" "$2: VERSION is there"
	sh -n "$b/lib.sh" || fail "$2: sh -n lib.sh"
	expect_mode "$b/files/jffs/usr/local/bin/wickd" 755 "$2: wickd is 0755"
	for s in wick-helper.startup wickd.startup wick-apply-kept.firewall wick-apply-kept-network.wanup; do
		expect_mode "$b/files/jffs/etc/config/$s" 755 "$2: $s is 0755"
		if cmp -s "$b/files/jffs/etc/config/$s" "$here/init/dd-wrt/$s"; then ok "$2: $s is the one in init/dd-wrt"; else fail "$2: $s differs from init/dd-wrt"; fi
	done
	expect_mode "$b/files/jffs/etc/config/wick-0-user.startup" 755 "$2: wick-0-user.startup is 0755"
	bad=$(tar tvzf "$f" | awk '$3 != "0" || $4 != "0"' | wc -l | tr -d ' ')
	if [ "$bad" = 0 ]; then ok "$2: all owner 0:0"; else fail "$2: $bad entries not owned by 0:0"; fi
	tar tzf "$f" | sed 's|/$||' > "$d/names"
	if LC_ALL=C sort "$d/names" | cmp -s - "$d/names"; then ok "$2: entries are in sorted order"; else fail "$2: entries are not sorted"; fi
	BUNDLE="$b"
}

dry_run_ddwrt() {
	b="$BUNDLE"
	root="$tmp/root-dd-$1"
	wipe "$root"
	mkdir -p "$root/etc"
	printf 'root:x:0:0:root:/tmp/root:/bin/sh\n' > "$root/etc/passwd"
	printf 'root:x:0:\n' > "$root/etc/group"
	export WICK_ROOT="$root"
	export WICK_SVC_CMD="$stubs/svc"

	reset_calls
	sh "$b/install.sh" > /dev/null
	expect_mode "$root/jffs/usr/local/bin/wickd" 755 "$1 install: wickd is on /jffs, 0755"
	for s in wick-0-user.startup wick-helper.startup wickd.startup wick-apply-kept.firewall wick-apply-kept-network.wanup; do
		expect_mode "$root/jffs/etc/config/$s" 755 "$1 install: $s is on /jffs, 0755"
	done
	expect_file "$root/jffs/wick/settings" "$1 install: the settings folder exists"
	expect_mode "$root/jffs/wick/settings" 700 "$1 install: the settings folder is 0700"
	expect_text "$tmp/calls" '^chown wick:wick .*jffs/wick/settings' "$1 install: the settings folder is given to wick"
	expect_file "$root/jffs/wick/account" "$1 install: the account is kept on /jffs"
	expect_text "$root/etc/passwd" '^wick:x:1100:1100:' "$1 install: the user wick was added"
	expect_text "$root/etc/group" '^wick:x:1100:' "$1 install: the group wick was added"
	calls_are "$1 install" "wick-helper start|wickd start|"
	no_forbidden "$1 install"
	if sh "$b/install.sh" > /dev/null 2>&1; then fail "$1 install: a second install should say use upgrade.sh"; else ok "$1 install: a second install is refused"; fi

	echo '{"mode":"observe"}' > "$root/jffs/wick/settings/wickd.json"
	echo 'the old binary' > "$root/jffs/usr/local/bin/wickd"
	reset_calls
	sh "$b/upgrade.sh" > /dev/null
	if [ "$(cat "$root/jffs/usr/local/bin/wickd")" != "the old binary" ]; then ok "$1 upgrade: wickd was replaced"; else fail "$1 upgrade: wickd is still the old one"; fi
	expect_text "$root/jffs/wick/settings/wickd.json" 'observe' "$1 upgrade: the settings are kept"
	expect_gone "$root/jffs/usr/local/bin/wickd.new" "$1 upgrade: no half-copied file is left"
	calls_are "$1 upgrade" "wickd stop|wick-helper stop|wick-helper start|wickd start|"
	n=$(grep -c '^wick:' "$root/etc/passwd")
	if [ "$n" = 1 ]; then ok "$1 upgrade: the user was not added twice"; else fail "$1 upgrade: $n wick lines in passwd"; fi
	no_forbidden "$1 upgrade"

	reset_calls
	sh "$b/uninstall.sh" > /dev/null
	expect_gone "$root/jffs/usr/local/bin/wickd" "$1 uninstall: wickd is gone"
	expect_gone "$root/jffs/etc/config/wickd.startup" "$1 uninstall: the startup scripts are gone"
	expect_gone "$root/jffs/etc/config/wick-apply-kept.firewall" "$1 uninstall: the stage scripts are gone"
	expect_text "$root/jffs/wick/settings/wickd.json" 'observe' "$1 uninstall: the settings stay"
	calls_are "$1 uninstall" "wickd stop|wick-helper stop|"
	no_forbidden "$1 uninstall"
	WICK_PURGE=1 sh "$b/uninstall.sh" > /dev/null
	expect_gone "$root/jffs/wick" "$1 purge: the settings are erased"

	# A signature with no installed wickd to check it: refused, nothing changed.
	wipe "$root"
	mkdir -p "$root"
	if WICK_SIGNATURE=/nonexistent WICK_PACKAGE=/nonexistent sh "$b/install.sh" > /dev/null 2>&1; then fail "$1 install: a signature with no installed wickd to check it should be refused"; else ok "$1 install: a signature with no installed wickd to check it is refused"; fi
	expect_gone "$root/jffs/usr/local/bin/wickd" "$1 install: the refused install changed nothing"

	# Under a folder with no WICK_SVC_CMD, the scripts call no service at all.
	unset WICK_SVC_CMD
	wipe "$root"
	mkdir -p "$root"
	reset_calls
	sh "$b/install.sh" > /dev/null
	if ! grep -qv '^chown ' "$tmp/calls"; then ok "$1 install in a folder: no service was called"; else fail "$1 install in a folder: a service was called"; fi
	unset WICK_ROOT
}

# The boot-time user script on its own: run twice, one line.
check_user_script() {
	root="$tmp/root-user"
	wipe "$root"
	mkdir -p "$root"
	WICK_ROOT="$root" sh "$here/packaging/dd-wrt/wick-0-user.startup" start
	WICK_ROOT="$root" sh "$here/packaging/dd-wrt/wick-0-user.startup" start
	n=$(grep -c '^wick:' "$root/etc/passwd")
	if [ "$n" = 1 ]; then ok "wick-0-user.startup: one user line after two runs"; else fail "wick-0-user.startup: $n lines"; fi
	if [ "$(WICK_ROOT="$root" sh "$here/packaging/dd-wrt/wick-0-user.startup" status)" = present ]; then ok "wick-0-user.startup: status says present"; else fail "wick-0-user.startup: status"; fi
	# DD-WRT builds /etc/passwd again at boot: the account comes back with the same numbers.
	first=$(grep '^wick:' "$root/etc/passwd")
	printf 'root:x:0:0:root:/tmp/root:/bin/sh\nnobody:x:65534:65534:nobody:/var:/bin/false\n' > "$root/etc/passwd"
	printf 'root:x:0:\n' > "$root/etc/group"
	WICK_ROOT="$root" sh "$here/packaging/dd-wrt/wick-0-user.startup" start
	if [ "$(grep '^wick:' "$root/etc/passwd")" = "$first" ]; then ok "wick-0-user.startup: the account is the same after a rebuilt /etc/passwd"; else fail "wick-0-user.startup: the account changed after a rebuilt /etc/passwd"; fi
	# Another user with the saved number: it fails loudly, adds nothing.
	printf 'root:x:0:0:root:/tmp/root:/bin/sh\nother:x:1100:1100:o:/:/bin/false\n' > "$root/etc/passwd"
	if WICK_ROOT="$root" sh "$here/packaging/dd-wrt/wick-0-user.startup" start 2>/dev/null; then fail "wick-0-user.startup: a taken number should fail"; else ok "wick-0-user.startup: a taken number fails"; fi
	no_forbidden "wick-0-user.startup"
}

run_set() {
	folder="$1"
	label="$2"
	ipk=""
	for f in "$folder"/*.ipk; do [ -e "$f" ] && ipk="$f"; done
	dd=""
	for f in "$folder"/*dd-wrt*.tar.gz; do [ -e "$f" ] && dd="$f"; done
	[ -n "$ipk" ] || { fail "$label: no .ipk in $folder"; return; }
	[ -n "$dd" ] || { fail "$label: no DD-WRT bundle in $folder"; return; }
	echo "== $label: the OpenWrt package ($(basename "$ipk"))"
	check_ipk "$ipk" "$label-ipk"
	dry_run_ipk "$label-ipk"
	echo "== $label: the DD-WRT bundle ($(basename "$dd"))"
	check_ddwrt "$dd" "$label-dd"
	dry_run_ddwrt "$label-dd"
	if [ -f "$folder/SHA256SUMS" ]; then
		if (cd "$folder" && if command -v sha256sum >/dev/null 2>&1; then sha256sum -c SHA256SUMS; else shasum -a 256 -c SHA256SUMS; fi) > /dev/null 2>&1; then
			ok "$label: SHA256SUMS matches the files"
		else
			fail "$label: SHA256SUMS does not match the files"
		fi
	else
		fail "$label: no SHA256SUMS"
	fi
}

reset_calls
check_user_script
run_set "$tmp/build1" "made-up"
if [ -n "$real_folder" ]; then
	run_set "$real_folder" "built"
fi

if [ "$failures" -ne 0 ]; then
	echo "$failures check(s) failed." >&2
	exit 1
fi
echo "all package checks passed."
