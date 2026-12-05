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
	"$CONFIG/wick-0-user.startup" start
	service wick-helper start
	service wickd start
}

stop_all() {
	service wickd stop
	service wick-helper stop
}
