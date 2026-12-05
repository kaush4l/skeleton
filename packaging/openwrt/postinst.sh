
# After the files are laid down: install and upgrade both come here, and do the same.
# The user is made if missing, every service is switched on at boot, and the helper
# and wickd are started (or started again, so an upgrade runs the new program).
# The owner's settings and state are not touched.
[ "${IPKG_NO_SCRIPT:-}" = "1" ] && exit 0

ensure_user
mkdir -p "$ROOT/etc/wick" "$ROOT/var/lib/wick" "$ROOT/var/lib/wick-helper"
chmod 0700 "$ROOT/var/lib/wick-helper"
chown "$USER_NAME" "$ROOT/etc/wick" "$ROOT/var/lib/wick" 2>/dev/null || say "could not give /etc/wick and /var/lib/wick to $USER_NAME"

for s in $SERVICES; do
	enable_service "$s"
done
# The two boot stages run at boot, not now. The helper first: wickd waits for its socket.
service wick-helper restart
service wickd restart
say "installed; wickd starts in observe mode (docs/install.md)"
exit 0
