# Shared by the package's postinst, prerm and postrm (package.sh puts this file
# in front of each; in the apk they are post-install and post-upgrade, pre-deinstall,
# post-deinstall). BusyBox sh only.
#
# Roots and dry runs: the package manager (opkg, and OpenWrt's apk) sets IPKG_INSTROOT when it installs into
# a folder (an image build); a test sets WICK_ROOT. Every path below sits under
# that root. With a root and no WICK_SVC_CMD nothing is started or stopped, and
# "enable" is the rc.d link (what an image build needs). With WICK_SVC_CMD set,
# that program is called as `WICK_SVC_CMD <service> <action>` instead of
# /etc/init.d/<service> <action>, so a test can record the calls.

ROOT="${IPKG_INSTROOT:-${WICK_ROOT:-}}"
SERVICES="wick-helper wick-apply-kept wick-apply-kept-network wickd"
USER_NAME=wick

say() {
	echo "wick-router: $1"
}

# service NAME ACTION: ask the init system, or do nothing when there is no live system.
service() {
	if [ -n "${WICK_SVC_CMD:-}" ]; then
		"$WICK_SVC_CMD" "$1" "$2"
	elif [ -z "$ROOT" ]; then
		"/etc/init.d/$1" "$2"
	fi
}

# enable_service NAME: switch it on at boot.
enable_service() {
	if [ -n "${WICK_SVC_CMD:-}" ] || [ -z "$ROOT" ]; then
		service "$1" enable
		return
	fi
	# No live system: make the link `enable` makes, S<START>name, from the script's START=.
	start=$(sed -n 's/^START=\([0-9]*\).*/\1/p' "$ROOT/etc/init.d/$1" | head -1)
	[ -n "$start" ] || return 0
	mkdir -p "$ROOT/etc/rc.d"
	ln -sf "../init.d/$1" "$ROOT/etc/rc.d/S$start$1"
}

disable_service() {
	if [ -n "${WICK_SVC_CMD:-}" ] || [ -z "$ROOT" ]; then
		service "$1" disable
		return
	fi
	rm -f "$ROOT"/etc/rc.d/S[0-9]*"$1" "$ROOT"/etc/rc.d/K[0-9]*"$1"
}

# next_free_id: the first number from 1100 (users above 60000, like nobody, are ignored) that is neither a user id nor a group id.
next_free_id() {
	cat "$ROOT/etc/passwd" "$ROOT/etc/group" 2>/dev/null | awk -F: '
		$3 >= 1100 && $3 < 60000 && $3 + 1 > free { free = $3 + 1 }
		END { print (free ? free : 1100) }'
}

# ensure_user: the user and group wick, made when missing, left alone when there.
# The lines are written straight into the files (OpenWrt has no useradd in its base
# system, and this works under a root folder). The shell is /bin/false: wickd
# needs a user, not a login.
ensure_user() {
	mkdir -p "$ROOT/etc"
	touch "$ROOT/etc/passwd" "$ROOT/etc/group"
	id=$(next_free_id)
	if ! grep -q "^$USER_NAME:" "$ROOT/etc/group"; then
		echo "$USER_NAME:x:$id:" >> "$ROOT/etc/group"
		say "added the group $USER_NAME ($id)"
	fi
	if ! grep -q "^$USER_NAME:" "$ROOT/etc/passwd"; then
		gid=$(sed -n "s/^$USER_NAME:[^:]*:\\([0-9]*\\):.*/\\1/p" "$ROOT/etc/group" | head -1)
		echo "$USER_NAME:x:$id:$gid:wick-router:/var/empty:/bin/false" >> "$ROOT/etc/passwd"
		if [ -f "$ROOT/etc/shadow" ] && ! grep -q "^$USER_NAME:" "$ROOT/etc/shadow"; then
			echo "$USER_NAME:*:0:0:99999:7:::" >> "$ROOT/etc/shadow"
		fi
		say "added the user $USER_NAME ($id)"
	fi
}

# drop_user: only for a purge.
drop_user() {
	for f in passwd shadow group; do
		[ -f "$ROOT/etc/$f" ] || continue
		grep -v "^$USER_NAME:" "$ROOT/etc/$f" > "$ROOT/etc/$f.wick-new" || true
		cat "$ROOT/etc/$f.wick-new" > "$ROOT/etc/$f"
		rm -f "$ROOT/etc/$f.wick-new"
	done
}
