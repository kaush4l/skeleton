
# After the files are gone. By default the owner's settings (/etc/wick), the state
# (/var/lib/wick, /var/lib/wick-helper) and the user wick stay, so putting wick back
# finds the router as it was. WICK_PURGE=1 in the environment erases them too:
#   WICK_PURGE=1 opkg remove wick-router
[ "${IPKG_NO_SCRIPT:-}" = "1" ] && exit 0
[ "${1:-remove}" = "upgrade" ] && exit 0
# apk: OpenWrt marks an upgrade with PKG_UPGRADE=1 (its package-pack.mk); apk passes versions, not "upgrade".
[ "${PKG_UPGRADE:-}" = "1" ] && exit 0

rmdir "$ROOT/usr/local/bin" "$ROOT/usr/local" 2>/dev/null || true
if [ "${WICK_PURGE:-0}" = "1" ]; then
	rm -rf "$ROOT/etc/wick" "$ROOT/var/lib/wick" "$ROOT/var/lib/wick-helper" "$ROOT/run/wick"
	drop_user
	say "erased the settings, the state and the user"
else
	say "kept /etc/wick and /var/lib/wick (WICK_PURGE=1 erases them)"
fi
exit 0
