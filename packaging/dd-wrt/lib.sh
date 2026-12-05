# Shared by install.sh, upgrade.sh and uninstall.sh, which source it from their own
# folder. BusyBox sh only.
#
# WICK_ROOT puts every path under a folder (a test, or a router mounted somewhere);
# with it and no WICK_SVC_CMD nothing is started or stopped. WICK_SVC_CMD is a program
# called as `WICK_SVC_CMD <service> <start|stop>`, so a test can record the calls;
# without it the service's own script in /jffs/etc/config is run.

ROOT="${WICK_ROOT:-}"
CONFIG="$ROOT/jffs/etc/config"
BIN="$ROOT/jffs/usr/local/bin/wickd"
# In the order they start; stopping goes the other way round.
STARTUPS="wick-0-user.startup wick-helper.startup wickd.startup"
STAGES="wick-apply-kept.firewall wick-apply-kept-network.wanup"

say() {
	echo "wick-router: $1"
}

die() {
	echo "wick-router: $1" >&2
	exit 1
}

# Where this bundle's files are.
bundle_folder() {
	cd "$(dirname "$1")" && pwd
}

# service NAME ACTION: NAME is a script name from CONFIG without its ending.
service() {
	if [ -n "${WICK_SVC_CMD:-}" ]; then
		"$WICK_SVC_CMD" "$1" "$2"
		return
	fi
	[ -z "$ROOT" ] || return 0
	for f in "$CONFIG/$1".*; do
		[ -x "$f" ] && "$f" "$2"
	done
}

# lay_down BUNDLE: copy the files in, each by a new name first so a half-copied
# program never sits at the real name.
lay_down() {
	mkdir -p "$ROOT/jffs/usr/local/bin" "$CONFIG"
	cp "$1/files/jffs/usr/local/bin/wickd" "$BIN.new" || die "could not copy wickd (is /jffs full?)"
	chmod 0755 "$BIN.new"
	mv "$BIN.new" "$BIN"
	for f in $STARTUPS $STAGES; do
		cp "$1/files/jffs/etc/config/$f" "$CONFIG/$f.new" || die "could not copy $f"
		chmod 0755 "$CONFIG/$f.new"
		mv "$CONFIG/$f.new" "$CONFIG/$f"
	done
	# Settings and state live under /jffs/wick; wick-helper.startup links /etc/wick to it.
	mkdir -p "$ROOT/jffs/wick/settings"
}

# start_all: the user first, then the helper (wickd waits for its socket), then wickd.
# The two stages run when DD-WRT builds its firewall and brings the connection up.
start_all() {
	"$CONFIG/wick-0-user.startup" start || die "the user wick could not be added (see the message above)"
	# The settings: 0700, owned by wick (wick-helper.startup does the same at each boot).
	if ! chown wick:wick "$ROOT/jffs/wick/settings"; then
		# Under a folder on another machine the account may not exist there.
		[ -n "$ROOT" ] || die "could not give the settings folder to wick"
		say "could not give the settings folder to wick (a trial run under $ROOT)"
	fi
	chmod 0700 "$ROOT/jffs/wick/settings"
	service wick-helper start
	service wickd start
}

stop_all() {
	service wickd stop
	service wick-helper stop
}

# verify_release: the hook for a signed release (docs/install.md, docs/release-signing.md).
# With WICK_SIGNATURE=<file> and WICK_PACKAGE=<the bundle .tar.gz that was signed>, the wickd
# already installed here checks it, with the key built into that wickd:
#   wickd verify-release PACKAGE SIGNATURE --installed <its version> --target <this bundle's>
# and the script stops if it says no. A first install has no installed wickd to ask, so it
# refuses (check the bundle on a laptop first). Without WICK_SIGNATURE it says plainly that
# nothing was checked: no release key is built into wickd yet.
verify_release() {
	if [ -z "${WICK_SIGNATURE:-}" ]; then
		say "NOT VERIFIED: no signature was given (WICK_SIGNATURE), and no release key is built into wickd yet"
		return 0
	fi
	[ -n "${WICK_PACKAGE:-}" ] || die "WICK_SIGNATURE is set but WICK_PACKAGE (the signed .tar.gz) is not"
	[ -x "$BIN" ] || die "a first install has no installed wickd to check the signature with: check the bundle on another machine, then install without WICK_SIGNATURE"
	installed=$("$BIN" --version | sed -n 's/^wickd \([0-9][0-9.]*\).*/\1/p' | head -1)
	[ -n "$installed" ] || die "could not read the installed version from $BIN --version"
	target=$(sed -n 3p "$1/VERSION")
	[ -n "$target" ] || die "this bundle's VERSION file names no target"
	"$BIN" verify-release "$WICK_PACKAGE" "$WICK_SIGNATURE" --installed "$installed" --target "$target" ||
		die "the release did not verify: nothing was changed"
}
