
# Before the files go. On an upgrade ($1 is "upgrade") nothing is stopped here: the
# new package's postinst starts the new program again. On a remove, wickd is stopped
# first, then the helper it asks, and nothing starts at boot any more. The settings,
# the journal and the backups stay (postrm says how to erase them).
[ "${IPKG_NO_SCRIPT:-}" = "1" ] && exit 0
[ "${1:-remove}" = "upgrade" ] && exit 0
# apk: OpenWrt marks an upgrade with PKG_UPGRADE=1 (its package-pack.mk); apk passes versions, not "upgrade".
[ "${PKG_UPGRADE:-}" = "1" ] && exit 0

service wickd stop
service wick-helper stop
for s in $SERVICES; do
	disable_service "$s"
done
exit 0
