# Parity sources: what DD-WRT and OpenWrt LuCI offer

Research date: 2026-11-30. Purpose: a sourced map of every menu item in the DD-WRT web UI and the
OpenWrt LuCI web UI (core plus common `luci-app-*` packages), each tied to a plain-language
concept, so wick-router can build a parity list. Section 3 is the cross-map; section 4 is what we
know (and do not know) about which features people use.

Contents

0. Sources and method
1. DD-WRT web UI tree
2. OpenWrt LuCI tree
3. Cross-map table (concept → both firmwares → Linux mechanism)
4. Usage reality and tiers
5. Gaps and surprises
6. Reference links

---

## 0. Sources and method

### 0.1 What could and could not be read

| Source | Result | Consequence |
|---|---|---|
| wiki.dd-wrt.com (and `secure.dd-wrt.com/wiki`, which redirects there) | Every fetch returned a bot-protection "Access Denied" page (Anubis), e.g. [dd-wiki-webif]. A mirror on DeviWiki has an empty menu map dated 2016 ([deviwiki]). | DD-WRT tree is taken from the firmware's own source instead (below). Wiki URLs are listed only where a search result showed them; their content was not read. |
| openwrt.org docs | Same bot wall for every path tried (e.g. the SQM page). | OpenWrt tree is taken from the LuCI source, which defines the menus. openwrt.org pages are cited only when a search snippet surfaced them, marked "(search snippet)". |
| DD-WRT source: GitHub mirror of the DD-WRT Subversion trunk ([dd-repo], description "DD-WRT Subversion mirror"), commit `4590aab` of 2026-11-30 | Read. | Authoritative for current v3.0 builds: the menu array, English labels, every page's fieldset titles, and the modules that pages pull in. DD-WRT builds are betas of v3.0 named by SVN revision ([dd-wiki-features], search snippet). |
| LuCI source ([luci-repo]): branches `openwrt-24.10` (commit `aa4865e`), `openwrt-25.12` (`a3a5e96`), `master` (`50e4585`) | Read. | `menu.d/*.json` files are the menu definitions; view JS files give tabs/sections; `Makefile` `LUCI_DEPENDS` names the program doing the work. |
| OpenWrt Attended Sysupgrade (ASU) server stats API ([asu-api], code [asu-code]) | Read (live JSON, last 30 days). | Only public package-level numbers found for OpenWrt; see section 4. |

### 0.2 How the DD-WRT tree was extracted

- Top tabs and sub-tabs: the `menu_t` (page files) and `menuname_t` (label keys) arrays in
  [dd-menu]; label keys resolved to English via `bmenu.*` entries in [dd-en].
- Settings groups: every `<legend>` and `<h2>` `tran("…")` key in each page's `.asp` file in
  `src/router/kromo/dd-wrt/`, resolved through [dd-en]. Where a page calls C renderers
  (`show_*`), the labels in those C files under `src/router/httpd/visuals/` were resolved the same
  way. Where a page calls `show_modules(".webservices")` (or `.webvpn`, `.webnas`, `.webusb`,
  `.webhotspot`, `.webproxy`, `.webconfig`, `.webalive`, `.websecurity`, `.ipv6config`), the module
  files were located in `src/router/*/` and their legends resolved.
- Visibility: [dd-menu] hides items by build flag or hardware (listed per item). A given router's
  menu is therefore a subset of the tree below.

### 0.3 How the LuCI tree was extracted

- Menu paths: `root/usr/share/luci/menu.d/*.json` in each module or app (key = path, `title`,
  `order`, `depends`).
- Settings groups: `form.Map` titles, `section(...)` titles and `.tab(...)` names in the app's view
  JS.
- Engine: `LUCI_DEPENDS` in the app `Makefile`.
- Top level ([l-base]): Status (order 10), System (20), Services (40), Network (50), VPN (70),
  Log out. `luci-app-statistics` adds its own top-level "Statistics". The optional
  `luci-mod-dashboard` adds "Dashboard" ([l-dashboard]).

Notation: **(unverified)** = not confirmed in a source read for this file. Reference-style links
(`[name]`) resolve in section 6.

---

## 1. DD-WRT web UI tree (v3.0 trunk)

Eight top tabs, in this order, from [dd-menu]: **Setup, Wireless, Services, Security, Access
Restrictions, NAT / QoS, Administration, Status** (labels from [dd-en]). There are no other top tabs
in the generic build; OEM builds (`HAVE_ERC`, `HAVE_IPR`, `HAVE_ANTAIRA_MINI`, `HAVE_CORENET`) show
reduced menus ([dd-menu]).

### 1.1 Setup

| Sub-tab (label) | Page | Settings groups (legends) and notable settings | Shown when | Source |
|---|---|---|---|---|
| Basic Setup | `index.asp` | **WAN Connection Type** (Disabled, Static IP, Automatic DHCP, DHCP Authentication, PPPoE, PPPoE Dual/MLPPP, PPTP, L2TP, PPPoA, DSL Modem Bridge, Heartbeat Signal, iPhone/Android tethering, Mobile Broadband); **Optional Settings** (Router Name, Hostname, Domain Name, MTU, STP, Shortcut Forwarding Engine / Flow Acceleration / QCA NSS offload); **Router IP** (Local IP, Gateway, Local DNS, Try DHCP on LAN); **DHCP** (DHCP Type server/forwarder, Start IP, Maximum DHCP Users, Lease Expiration, Static DNS, Use dnsmasq for DNS, DHCP-Authoritative, Recursive DNS via Unbound, Forced DNS Redirection incl. DoT, Block ads using DNS); **NTP Client Settings** (enable, Time Zone, server, update interval) | always | [dd-index], [dd-dhcp-c], [dd-ddwrt-c], index_*.asp files in [dd-kromo] |
| IPv6 | `IPV6.asp` | **IPv6** (enable, type, prefix length, assigned/routed prefix, tunnel endpoint fields, MTU, static DNS); **DHCPv6 Client Daemon**; **DHCPv6 Server Daemon**; **Router Advertisement Daemon (radvd)**; Dnsmasq IPv6 settings | `HAVE_IPV6` | [dd-ipv6] |
| DDNS | `DDNS.asp` | **DDNS Configuration** (service, hostname, wildcard, IPv6, username/password, custom server/path); **Options** (external IP check, SSL, forced update interval); **Service Status** | always | [dd-ddns], engine inadyn [dd-ddns-svc] |
| MAC Address Clone | `WanMAC.asp` | **MAC Clone** (clone WAN MAC, clone wireless MAC) | always | [dd-wanmac] |
| Advanced Routing | `Routing.asp` | **Operating Mode** (Gateway, Router, RIP2/OSPF/OLSR router); **OSPF Routing**; **BGP Settings**; **RIP2 Routing**; **Zebra Configuration**; **Dynamic Routing**; **Routing Tables** (static routes: destination, gateway, metric, interface, NAT, table, MTU); **Routing Policies** (policy rules: from/to, priority, ToS, fwmark, in/out interface, NAT address) | always | [dd-routing], [dd-ddwrt-c] |
| Switch Config | `Vlan.asp` | **VLAN Configuration** (port-to-VLAN matrix, switch LEDs off) | hardware with a configurable switch | [dd-vlan], [dd-menu] |
| Networking | `Networking.asp` | **VLAN Tagging** (802.1q / 802.1ad sub-interfaces); **Bridging** (create bridge, assign to bridge, current bridging table); **Port Setup** (WAN Port Assignment; per interface: bridged/unbridged, IP, MTU, multicast, masquerade, Net Isolation, forced DNS redirection, wired 802.1X); **Bonding**; **Multiple DHCP Servers** (per-interface DHCP); **IP Virtual Server** (IPVS load balancer) | `HAVE_VLANTAGGING` | [dd-networking], [dd-portsetup], [dd-bonding], [dd-mdhcp], [dd-ipvs], [dd-vlantag] |
| Tunnels | `eop-tunnel.asp` | Tunnel list; protocol type **EoIP (RFC 3378 / Mikrotik), WireGuard, VXLAN**; WireGuard keys, listen port, peers (allowed IPs, endpoint, keepalive, PSK, export peer config), kill switch, firewall inbound, **Source Routing (PBR)**, **Split DNS**, destination routing, ipset domains, **Failover Member**, **Watchdog** | `HAVE_EOP_TUNNEL` | [dd-eop] |

### 1.2 Wireless

| Sub-tab | Page | Settings groups and notable settings | Shown when | Source |
|---|---|---|---|---|
| Basic Settings | `Wireless_Basic.asp` (C-rendered) | Per physical radio and per **Virtual Interface**: Radio Mode (AP, AP+WDS, Station/Client, Station Bridge, Repeater, Repeater Bridge, Ad-Hoc, **Mesh / 802.11s**), Network Mode (b/g/n/ac/ax/be mixes), channel, channel width, SSID, SSID Broadcast, TX power, regulatory domain, airtime policy, multicast-to-unicast, **Network Configuration: Bridged / Unbridged** (with IP, masquerade, isolation when unbridged). The page also calls the advanced-options renderer, which is how mac80211 builds show advanced radio settings (they have no separate Advanced tab, see below) | wireless present | [dd-wlbasic], [dd-ddwrt-c] |
| SuperChannel | `SuperChannel.asp` | SuperChannel activation (licensed extended channels) | `HAVE_SUPERCHANNEL` | [dd-menu], [dd-en] |
| WiMAX | `WiMAX.asp` | WiMAX radio | `HAVE_WAVESAT` | [dd-menu] |
| RADIUS | `Wireless_radauth.asp` | **RADIUS** MAC authentication (server, port, secret, max unauthenticated users) | Broadcom builds only; always hidden on `HAVE_MADWIFI` (mac80211) builds | [dd-radauth], [dd-menu] |
| Wireless Security | `WL_WPATable.asp` | Per interface: Security Mode (WPA2/WPA3 Personal/SAE, WPA/WPA2/WPA3 Enterprise variants, OWE, 802.1X/WEP), ciphers (CCMP/GCMP/TKIP), shared key, RADIUS server/accounting, key renewal, 802.11w MFP | wireless present | [dd-wpa], [dd-ddwrt-c], [dd-wireless-c] |
| Roaming | `Roaming.asp` | **802.11r (FT)**, **802.11v**, **802.11k**, **Multiband Operation (MBO)**, **Band-Steering** (usteer thresholds: SNR, load kick, prefer 5/6 GHz) | mac80211 builds with `HAVE_USTEER` and wireless; never on Broadcom builds | [dd-roaming], [dd-menu], engine [dd-usteer-svc] |
| MAC Filter | `Wireless_MAC.asp` | **MAC Filter** per interface: enable, mode (block listed / allow only listed), edit list | wireless present | [dd-wlmac], [dd-macfilter] |
| Advanced Settings | `Wireless_Advanced-wlN.asp` (one tab per radio when there are several) | **Advanced Settings** (beacon, DTIM, RTS/fragmentation, max clients, AP isolation, antennas, preamble, TX power, Afterburner, Bluetooth coexistence); **Radio Time Restrictions** (radio scheduling); **Wireless Multimedia Support** (WMM) | Broadcom builds only; always hidden on mac80211 builds | [dd-wladv], [dd-menu] |
| WDS | `Wireless_WDS-wlanN.asp` (mac80211) or `Wireless_WDS-wlN.asp` (Broadcom), one tab per radio | **WDS Settings** (peer MACs, lazy WDS, WDS subnet); **Extra Options** | wireless present, not client-only | [dd-wds], [dd-menu] |

Wireless daemons: hostapd and wpa_supplicant on mac80211 chipsets ([dd-mac80211]); Broadcom builds
use their own path (`brcm_80211x.c`) **(unverified which daemon)**.

### 1.3 Services

| Sub-tab | Page | Settings groups (each is a module; present only if built in) | Source |
|---|---|---|---|
| Services | `Services.asp` → `.webservices` modules | **DHCP Client**; **DHCP Server Setup** (static leases: MAC, hostname, IP, lease; lease DB on JFFS2/NVRAM); **SmartDNS Resolver**; **Dnsmasq Infrastructure** (cache, DNSSEC, encrypt DNS, rebind protection, strict order); **Dnsmasq IPv6** (RA, DHCPv6 range/mode); **mDNS / Avahi**; **Secure Shell (SSH)** + **Key Handling**; **Telnet**; **System Log** (remote syslog); **WAN Traffic Counter** (ttraff); **Bandwidth Monitoring** (rstats); **RFlow / MACupd**; **SNMP**; **Zabbix**; **Chronyd NTP Server**; **The Onion Router (Tor)**; **SMCRouted multicast router**; **PPPoE Relay**; **PPTP** client; **Hardware Monitoring** (fans/temps); **Lighttpd Web Server**; **irqbalance**; **ARPd Caching**; **Mikrotik MAC Telnet**; **IP over DNS Tunneling** (nstx); **VNC repeater**; **LLTD**; **SES/AOSS/WPS button** function | [dd-services], [dd-mod-dhcpd], [dd-mod-sshd], [dd-mod-syslog], [dd-mod-telnet], [dd-mod-ttraff], [dd-mod-rstats], [dd-mod-rflow], [dd-mod-snmp], [dd-mod-zabbix], [dd-mod-chrony], [dd-mod-tor], [dd-mod-smcroute], [dd-mod-pppoerelay], [dd-mod-pptp], [dd-mod-hwmon], [dd-mod-lighttpd], [dd-mod-irqbalance], [dd-mod-arpd], [dd-mod-mactelnet], [dd-mod-nstx], [dd-mod-vnc], [dd-mod-lltd], [dd-mod-ses] |
| FreeRADIUS | `FreeRadius.asp` | **FreeRADIUS Server**, Basic Settings, **Server Certificate**, Certificate Status, **Clients**, **Users** (`HAVE_FREERADIUS`) | [dd-freeradius] |
| PPPoE Server | `PPPoE_Server.asp` | **RP-PPPoE Server** + options, **RADIUS Authentication**, **Local User Management (CHAP-Secrets)** (`HAVE_PPPOESERVER`) | [dd-pppoesrv] |
| VPN | `PPTP.asp` → `.webvpn` modules | **PPTP Server** (+CHAP secrets, RADIUS), **PPTP Client**, **OpenVPN Server** (GUI or text config, pool, ciphers, TLS keys, user/pass, export client config), **OpenVPN Client** (servers, ciphers, kill switch, **watchdog**, **Source Routing (PBR)**, split DNS, import config), **SoftEther VPN** | [dd-pptp], [dd-mod-ovpn], [dd-mod-ovpncl], [dd-mod-softether] |
| USB | `USB.asp` → `.webusb` | **USB Support** (core, printer, storage, USB over IP, automount, mount points, mount to /jffs or /opt); **Disk Info** (`HAVE_USB`) | [dd-mod-usb], [dd-mod-advusb] |
| NAS | `NAS.asp` → `.webnas` | **Samba Server**; **FTP (ProFTPD)**; **DLNA (MiniDLNA)**; **NFS**; **rsync**; **Transmission (Torrent)**; **Plex Media Server**; **File Sharing / Share Configuration**; RAID manager (`HAVE_NAS_SERVER`) | [dd-mod-samba4], [dd-mod-ftp], [dd-mod-minidlna], [dd-mod-nfs], [dd-mod-rsync], [dd-mod-transmission], [dd-mod-plex], [dd-mod-filesharing] |
| Hotspot | `Hotspot.asp` → `.webhotspot` | **CoovaChilli** (+local users), **NoDogSplash**, **WiFiDog**, **HTTP Redirect**, **SMTP Redirect**, plus variants (FON, 3HotSS, iRadius, NoCat, Shat zero-IP, Sputnik) | [dd-hotspot], [dd-mod-chilli], [dd-mod-nodog], [dd-mod-wifidog], [dd-mod-httpredir], [dd-mod-smtpredir] |
| Nintendo | `Nintendo.asp` | SpotPass (`HAVE_SPOTPASS`) **(groups unverified)** | [dd-menu] |
| (Milkfish) | `Milkfish.asp` | SIP service (`HAVE_MILKFISH`); English label missing from [dd-en] **(unverified)** | [dd-menu] |
| Ad Blocking | `Privoxy.asp` → `.webproxy` | **Privoxy filtering proxy** (enable, PAC, transparent mode, max clients, exclude IPs, whitelist, custom config) (`HAVE_PRIVOXY`) | [dd-mod-privoxy], [dd-en] |
| SpeedChecker | `Speedchecker.asp` | SpeedChecker service toggle (`HAVE_SPEEDCHECKER`) | [dd-speedchecker] |

### 1.4 Security

| Sub-tab | Page | Settings groups | Source |
|---|---|---|---|
| Firewall | `Firewall.asp` | **Firewall Protection** (SPI firewall); **Additional filters** (proxy, cookies, Java, ActiveX, ToS/DSCP, ARP spoofing, invalid packets); **Block WAN requests** (ping, port-scan detection, tarpit, SYN/UDP/ICMP flood filters, multicast, WAN NAT redirection, IDENT, WAN SNMP, **Country Blacklist/Whitelist**); **Impede WAN DoS / bruteforce** (limit SSH/Telnet/PPTP/FTP); **Log** (level; log dropped/rejected/accepted); module **Connection Warning Notifier** (email when connection count exceeds limit) | [dd-firewall], [dd-mod-notifier] |
| VPN Passthrough | `VPN.asp` | **VPN Passthrough** (IPsec, PPTP, L2TP) | [dd-vpnpass] |

Engine: `firewall.c` generates an `iptables-restore` file (`/tmp/.ipt`), with layer7/nDPI matches for
P2P filtering ([dd-fw-c]).

### 1.5 Access Restrictions

| Sub-tab | Page | Settings groups | Source |
|---|---|---|---|
| WAN Access | `Filters.asp` | **Access Policy** (numbered policies, per policy: interface, list of clients by MAC/IP/range); **Day(s)**; **Time Period**; **Blocked Services** (port/protocol, catch-all P2P); **Website Blocking by URL**; **Website Blocking by Keyword**; **Server Blocking by Country** | [dd-filters] |

### 1.6 NAT / QoS

| Sub-tab | Page | Settings groups | Source |
|---|---|---|---|
| Port Forwarding | `ForwardSpec.asp` | **Forwards** (single-port DNAT rules) | [dd-fwdspec] |
| Port Range Forwarding | `Forward.asp` | **Forwards** (port ranges) | [dd-fwd] |
| IP Forwarding (1:1 NAT) | `ForwardIP.asp` | **Forwards** (public IP ↔ private IP) | [dd-fwdip] |
| Port Triggering | `Triggering.asp` | **Forwards** (trigger ports open forward ports) | [dd-trig] |
| UPnP | `UPnP.asp` | **Active Port Forwards**; **UPnP Configuration** (UPnP IGD service) | [dd-upnp], engine `upnpd` [dd-upnp-svc] |
| DMZ | `DMZ.asp` | **Perimeter Network** (enable, DMZ host IP) | [dd-dmz] |
| QoS | `QoS.asp` | **QoS Settings** (start, port, packet scheduler, queueing discipline, downlink/uplink); **TCP-Packet Priority**; **Services Priority**; **Interface Priority**; **Netmask Priority**; **MAC Priority**; **Ethernet Port Priority**; **Default Bandwidth Level** (per-user limits) | [dd-qos]; qdiscs in [dd-qos-c] include HTB/HFSC with fq_codel, cake, pie, sfq, codel |
| P2P | `P2P.asp` | **CTorrent** BitTorrent client (`HAVE_CTORRENT`) | [dd-p2p], [dd-mod-ctorrent] |

### 1.7 Administration

| Sub-tab | Page | Settings groups | Source |
|---|---|---|---|
| Management | `Management.asp` → `.webconfig` | **Login Credentials** (username, password); **Web Access** (HTTP/HTTPS, auto-refresh, auto-logoff, info site + password/MAC masking); **Remote Access** (web UI, SSH, Telnet from WAN; port; allowed remote IP range); **POE Switch**; **Boot Time Recovery** (boot wait); **Cron** (enable, extra jobs); **Reset Button**; **Bootfail Handling**; **Units**; modules: **Network Stack Tuning** (max connections, TCP/UDP timeouts), **JFFS2 Support**, **Language Selection**, **Web UI Styles**, **Display New Features**, **CIFS automount**, **MMC/SD Card Support**, **Overclocking**, **Boot Configuration (Grub)** on x86 | [dd-mgmt], [dd-base], [dd-mod-netset], [dd-mod-jffs2], [dd-mod-lang], [dd-mod-style], [dd-mod-shownf], [dd-mod-cifs], [dd-mod-mmc], [dd-mod-oc], [dd-mod-boot] |
| Keep Alive | `Alive.asp` → `.webalive` | **Schedule Reboot** (interval or set time/day); **WDS / Connection Watchdog** (ping IPs, reboot on loss); **Proxy / Connection Watchdog** | [dd-alive], [dd-mod-sched], [dd-mod-wdswd], [dd-mod-proxywd] |
| Sysctl | `Sysctl.asp` | Kernel sysctl editor (`HAVE_SYSCTL_EDIT`) | [dd-sysctl], [dd-menu] |
| Commands | `Diagnostics.asp` | **Command Shell** (run commands); saved scripts: **Startup**, **Shutdown**, **Firewall**, **USB Script**, **Custom Script** | [dd-diag] |
| WOL | `Wol.asp` | **Available Hosts**; **WOL Addresses**; **Manual WOL**; **WOL Daemon** (automatic, interval, SecureOn password) (`HAVE_WOL`) | [dd-wol] |
| Factory Defaults | `Factory_Defaults.asp` | **NVRAM Settings** (restore factory defaults) | [dd-factory] |
| Firmware Upgrade | `Upgrade.asp` | **Firmware Upgrade and Reset** (after flashing: keep or reset settings; select file) | [dd-upgrade] |
| Backup | `config.asp` | **Backup Settings**; **Restore Settings** (ignore model check, keep router IP, keep existing settings) | [dd-backup] |

### 1.8 Status

| Sub-tab | Page | Settings groups / content | Shown when | Source |
|---|---|---|---|---|
| Router | `Status_Router.asp` | **System**, **System Details** (CPU, temperature, voltage), **Memory**, **NVRAM / CIFS / JFFS2 Usage**, **Network** | always | [dd-st-router] |
| WAN | `Status_Internet.asp` | **Configuration Type** (WAN status, DNS); **Speedtest**; **Total Traffic**; **Traffic by Month**; **Data Administration** (traffic data backup) | always | [dd-st-inet] |
| LAN | `Status_Lan.asp` | **LAN Status**; **Active Clients**; **DHCP Status**; **DHCP Clients**; connected PPTP / PPPoE clients | always | [dd-st-lan] |
| Wireless | `Status_Wireless.asp` | **Wireless Status**; **Wireless Packet Info**; **Wireless Nodes** (clients, WDS nodes), channel busy/ACK timing | wireless present | [dd-st-wl] |
| Sputnik | `Status_SputnikAPD.asp` | Sputnik agent status | Sputnik enabled | [dd-menu] |
| OpenVPN | `Status_OpenVPN.asp` | OpenVPN server/client status | OpenVPN enabled | [dd-st-ovpn], [dd-menu] |
| Bandwidth | `Status_Bandwidth.asp` | **Bandwidth Monitoring**: live graphs per interface (LAN, WAN, wireless) | always | [dd-st-bw], [dd-bw-c] |
| Syslog | `Syslog.asp` | System log viewer | always | [dd-syslog], [dd-en] |
| Crashlog | `Crashlog.asp` | Crash log viewer | always | [dd-crashlog] |
| Sys Info | `Info.htm` | Read-only summary page (can be shown without login, see Management > Web Access) | always | [dd-menu], [dd-base] |
| Activate | `register.asp` | Licence activation **(unverified)** | `HAVE_REGISTER` | [dd-menu] |
| My Page | `MyPage.asp` | User-defined status pages **(unverified)** | build-dependent | [dd-menu] |
| GPIO I/O | `Gpio.asp` | **GPIO Outputs**; **GPIO Inputs** | build-dependent | [dd-gpio] |
| CWMP | `Status_CWMP.asp` | TR-069 client status **(unverified)** | build-dependent | [dd-menu] |

---

## 2. OpenWrt LuCI tree (24.10, 25.12, master)

### 2.1 Version differences that matter

| Change | 24.10 | 25.12 | master (after 25.12) | Source |
|---|---|---|---|---|
| Package manager behind System > Software | opkg (APK marked "BROKEN") | apk by default | apk | [ow-config-2410], [ow-config-2512] |
| DHCP and DNS page | one page "DHCP and DNS" | split: Network > **DHCP** and Network > **DNS** | split | [l-network-2410], [l-network-2512] |
| System > Administration | Router Password, SSH Access, SSH-Keys, HTTP(S) Access, Repo Public Keys | same | adds **Password Policy**; System gains **Plugins** | [l-system-2410], [l-system-master] |
| Network > Switch/VLAN config | absent | absent | added (bridge VLAN filtering devices) | [l-network-master] |
| OpenVPN | app at VPN > OpenVPN | same | app removed; `luci-proto-openvpn` (an Interfaces protocol) instead | [a-openvpn], [l-tree-master] |
| QoS apps | `luci-app-qos`, `luci-app-nft-qos` | — | `luci-app-qos-legacy`, `luci-app-qosify`; nft-qos removed | [l-tree-master] |
| New apps | — | ACME gains Configure and Log View pages | AdGuard Home, LibreSpeed, Tailscale, Station History (wifihistory), SFP Info | [a-acme-2512], [l-tree-master] |
| App count (`applications/luci-app-*`) | 102 | — | 24.10 minus 10 removed plus 12 added | [l-tree-2410], [l-tree-master] |

What ships by default: the `luci` meta-package = `luci-light` + `luci-app-package-manager`;
`luci-light` = `luci-app-firewall`, `luci-mod-admin-full` (status + system + network modules),
`luci-proto-ipv6`, `luci-proto-ppp`, the bootstrap theme, and uhttpd ([l-collections]). Every
other app below is an add-on.

### 2.2 Status (core, `luci-mod-status`)

| Item | Path | Content | Shown when | Source |
|---|---|---|---|---|
| Overview | admin/status/overview | Widgets: System, Memory, Storage, Port status, Network (WAN), **active DHCP leases**, DSL, **Wireless + associated stations**; apps add widgets (DDNS, UPnP, mwan3, PBR, adblock-fast, keepalived, minidlna, HTTPS DNS proxy, upgrades) | always | [l-status-2410], [l-status-include] |
| Routing | admin/status/routes | Live ARP/neighbour and route tables (JSON variant when `ip-full`/`ip-tiny` present) | always | [l-status-2410] |
| Firewall | admin/status/nftables (or iptables) | Live ruleset view | always | [l-status-2410] |
| System Log / Kernel Log | admin/status/logs/syslog, …/dmesg | Log viewers | always | [l-status-2410] |
| Processes | admin/status/processes | Process list, signals | always | [l-status-2410] |
| Channel Analysis | admin/status/channel_analysis | Wi-Fi scan per channel | a wifi-device exists | [l-status-2410] |
| Realtime Graphs | admin/status/realtime/{load,bandwidth,wireless,connections} | Load, per-interface bandwidth, wireless signal/rate, connections | always (wireless tab if Wi-Fi) | [l-status-2410] |
| xDSL | admin/status/dsl/{stats,spectrum} | DSL line stats and spectrum | `luci-mod-dsl` | [l-dsl] |

### 2.3 System (core, `luci-mod-system`)

| Item | Path | Settings groups | Source |
|---|---|---|---|
| System | admin/system/system | **System Properties**: General Settings (hostname, description, notes, timezone), Logging (external log server, log level), Time Synchronization (NTP client, provide NTP server, server candidates), Language and Style, ZRam Settings | [l-system-2410], [l-v-system] |
| Administration | admin/system/admin/{password, dropbear, sshkeys, uhttpd, repokeys} | Router Password; SSH Access (Dropbear instances); SSH-Keys; HTTP(S) Access (redirect to HTTPS); Repo Public Keys | [l-system-2410], [l-v-dropbear], [l-v-uhttpd-sys] |
| Software | admin/system/package-manager | Install/remove packages, update lists, upload package (opkg on 24.10, apk on 25.12) | [a-package-manager], [ow-config-2512] |
| Startup | admin/system/startup | Init scripts enable/disable/start/stop; local startup script | [l-system-2410] |
| Scheduled Tasks | admin/system/crontab | crontab editor | [l-system-2410] |
| Mount Points | admin/system/mounts | Global Settings; Mount Points (General/Advanced); SWAP (needs `block`) | [l-v-mounts] |
| LED Configuration | admin/system/leds | LED trigger rules (needs `/sys/class/leds`) | [l-system-2410] |
| Backup / Flash Firmware | admin/system/flash | **Backup** (generate archive), **Restore** (upload archive), **Perform reset**, **Save mtdblock contents**, **Flash new firmware image** (keep settings option), **Configuration** (backup file list) | [l-v-flash] |
| Reboot | admin/system/reboot | Reboot button | [l-system-2410] |

### 2.4 Network (core, `luci-mod-network`, plus default `luci-app-firewall`)

| Item | Path | Settings groups | Engine | Source |
|---|---|---|---|---|
| Interfaces | admin/network/network | **Interfaces** grid; per interface: General Settings (protocol, bring up on boot, protocol fields), Advanced Settings (use default gateway, gateway metric, custom DNS servers, IPv4 routing table override), Physical Settings (device/bridge), **Firewall Settings** (create/assign zone), **DHCP Server** (General: ignore, start, limit, lease time; Advanced; **IPv6 Settings**; **IPv6 RA Settings**); **Devices** grid (bridge, VLAN 802.1q/802.1ad, MAC VLAN, veth; MAC address, MTU, bridge ports, Bridge VLAN filtering); **Global network options** (IPv6 ULA prefix, packet steering); DSL; ATM Bridges | netifd; dnsmasq/odhcpd for the DHCP tab | [l-v-interfaces], [l-tools-network] |
| Wireless | admin/network/wireless | **Wireless Overview** per radio (General: channel, width, TX power, country; Advanced); per network: **General Setup** (mode AP/Client/Ad-Hoc/Mesh/Monitor, ESSID, mesh ID, network, hide ESSID, WMM), **Wireless Security** (encryption, ciphers, key, PPSK, RADIUS, EAP, WPS pushbutton), **MAC-Filter**, **Advanced Settings** (isolate clients, multicast-to-unicast, DTIM, RTS, short preamble…), **WLAN roaming** (802.11r FT, 802.11k, 802.11v BSS transition, WNM, proxy ARP); Scan / Join Network | hostapd / wpad, wpa_supplicant; `rpcd-mod-iwinfo` | [l-v-wireless], [l-network-2410] |
| Switch | admin/network/switch | VLAN table per swconfig switch (only on non-DSA devices) | swconfig | [l-network-2410], [l-v-switch] |
| Routing | admin/network/routes | **Static IPv4 Routes**, **Static IPv6 Routes**, **IPv4 Rules**, **IPv6 Rules** | netifd (`ip route` / `ip rule`) | [l-v-routes] |
| DHCP and DNS (24.10) | admin/network/dhcp | Tabs: General, Cache, Devices & Ports, DNS Records, DNSSEC, Filter, Forwards, Limits, Log, Resolv & Hosts Files, **Static Leases**, IP Sets, Relay, PXE/TFTP, Hostnames, SRV, MX, CNAME, DNS-RR | dnsmasq, odhcpd | [l-v-dhcp-2410] |
| DHCP (25.12+) | admin/network/dhcp | dnsmasq: General, Devices & Ports, Log, Files, Relay, Tags, PXE/TFTP; odhcpd: General, PXE over IPv6; **Leases** | dnsmasq, odhcpd | [l-v-dhcp-2512] |
| DNS (25.12+) | admin/network/dns | General, Cache, Devices & Ports, DNS Records, DNSSEC, Filter, Forwards, Limits, Log, Resolv & Hosts Files, IP Sets, Hostnames, SRV, MX, CNAME, DNS-RR | dnsmasq | [l-v-dns-2512] |
| Diagnostics | admin/network/diagnostics | Ping, Traceroute, Nslookup, Arp-scan (Arp-scan needs a package **(unverified)**) | busybox/iputils tools | [l-v-diag] |
| Firewall | admin/network/firewall/{zones, forwards, rules, snats, ipsets, custom} | **General Settings** (defaults; Routing/NAT Offloading; **Zones** with General/Advanced/Conntrack tabs); **Port Forwards**; **Traffic Rules** (with **Time Restrictions** tab); **NAT Rules** (with Time Restrictions); **IP Sets**; **Custom Rules** | firewall4 (nftables), which provides `uci-firewall` | [a-firewall], [l-fw-views], [ow-fw4] |

Interface protocols available as LuCI packages on 24.10 (`protocols/luci-proto-*`): 3g, autoip,
batman-adv, external, gre, hnet, ipip, ipv6 (6in4/6rd/6to4/DS-Lite/MAP), mbim, modemmanager, ncm,
nebula, openconnect, openfortivpn, ppp (PPPoE/PPPoA/L2TP/PPTP), pppossh, qmi, relay, sstp, unet,
vpnc, vti, vxlan, wireguard, xfrm, yggdrasil; static/DHCP/none are built into luci-base
([l-protocols-2410]).

### 2.5 Add-on apps (requested set)

All on 24.10 unless noted. "Engine" is from the app's `LUCI_DEPENDS`.

| Package | Menu path(s) | Settings groups | Engine | Source |
|---|---|---|---|---|
| luci-app-sqm | Network > SQM QoS | **Queues** per interface: Basic Settings (interface, down/up rate), Queue Discipline (default `cake` + `piece_of_cake.qos`, ECN, limits, latency targets), Link Layer Adaptation (overhead) | sqm-scripts (tc, cake / fq_codel) | [a-sqm] |
| luci-app-mwan3 | Network > MultiWAN Manager (Globals, Interface, Member, Policy, Rule, Notify); Status > MultiWAN Manager (Overview, Status, Diagnostics, Troubleshooting) | Interface: tracking hosts, method, reliability, ping count/size/timeout/interval, failure/recovery thresholds, flush conntrack; Member: interface, metric, weight; Policy: members, last resort; Rule: protocol, src/dst address and port, sticky, ipset, policy; Notify: editor for the `/etc/mwan3.user` script | mwan3 (ip rules + nftables marks **(unverified mechanism)**) | [a-mwan3] |
| luci-app-adblock | Services > Adblock (Overview, Edit Allowlist, Edit Blocklist, Custom Feed Editor, DNS Report, Log View) | Overview tabs: General, Additional, Advanced DNS, Advanced Report, Advanced E-Mail, Feed Selection | adblock (DNS blocklists for the resolver) | [a-adblock] |
| luci-app-adblock-fast | Services > AdBlock Fast | single page | adblock-fast | [a-adblock-fast] |
| luci-app-banip | Services > banIP (Overview, Edit Allowlist, Edit Blocklist, Custom Feed Editor, Set Reporting, Firewall Log, Processing Log) | Overview tabs: General, Advanced, Table/Chain, Feed/Set, Log, E-Mail, Feed Selection | banip (nftables sets) | [a-banip] |
| WireGuard (`luci-proto-wireguard`; no `luci-app-wireguard` on 24.10+) | Network > Interfaces, protocol "WireGuard VPN"; Status > WireGuard | General: private/public key, listen port, IP addresses, no host routes, import configuration; Advanced: MTU, firewall mark; **Peers** (with QR/config export) | wireguard-tools + kernel module, via netifd | [l-wg], [l-tree-2410] |
| luci-app-openvpn (24.10, 25.12) | VPN > OpenVPN | Instance list (enable, start/stop, port, protocol); per instance Basic and Advanced (categories Service, Networking, VPN, Cryptography); upload `.ovpn` | openvpn (installed separately) | [a-openvpn] |
| luci-app-ddns | Services > Dynamic DNS | Information; Global Settings; **Services** grid, per service: Basic, Advanced, Timer Settings, Log File Viewer | ddns-scripts | [a-ddns] |
| luci-app-upnp | Services > UPnP IGD & PCP | Active port maps; Service Setup; Advanced Settings; Service Access Control List | miniupnpd | [a-upnp] |
| luci-app-statistics | top-level Statistics > Graphs, Setup | Collectd Settings; General plugins, Network plugins, Output plugins (plugins include cpu, memory, load, interface, iwinfo, ping, dns, conntrack, thermal, sensors, openvpn, nut, apcups, snmp6, rrdtool, csv, network, mqtt…) | collectd + rrdtool | [a-statistics] |
| luci-app-nlbwmon | Services > Bandwidth Monitor (Display, Configuration, Backup) | General, Advanced, Protocol Mapping | nlbwmon (per-host accounting via netlink/conntrack) | [a-nlbwmon] |
| luci-app-acme | Services > ACME certificates (25.12 adds Configure, Log View) | ACME global config; Certificate config: General, Webroot Challenge Validation, DNS Challenge Validation, Advanced | acme (acme.sh) | [a-acme], [a-acme-2512] |
| luci-app-uhttpd | Services > uHTTPd | General Settings, Full Web Server Settings, Advanced; self-signed certificate parameters | uhttpd | [a-uhttpd] |
| luci-app-attendedsysupgrade | System > Attended Sysupgrade (Overview, Configuration) | Server; Client | attendedsysupgrade-common, server sysupgrade.openwrt.org | [a-asu] |
| luci-app-watchcat | Services > Watchcat | General Settings: mode (Ping Reboot, Periodic Reboot, Restart Interface, Run Script), host to check, period, ping size, interface, force-reboot delay, modem-band unlock | watchcat | [a-watchcat] |
| luci-app-pbr | Services > Policy Routing | Basic Configuration, Advanced Configuration, Web UI Configuration; **Policies** (local/remote addresses, ports, protocol, interface); **DNS Policies** | pbr (nftables + ip rules) | [a-pbr] |
| luci-app-package-manager | System > Software | (see 2.3) | opkg / apk | [a-package-manager] |

### 2.6 Other add-on apps relevant to the concept list

Menu paths read from each app's `menu.d` on 24.10 (master-only marked):

- Network: Usteer (`usteer` roaming daemon) [a-usteer]; DAWN (+ Status > DAWN) [a-dawn]; QoS (`qos-scripts`) [a-qos]; EoIP tunnel [l-tree-2410]; qosify, LibreSpeed (master) [l-tree-master].
- Services: Network Shares (samba4 or ksmbd) [a-samba4], [a-ksmbd]; Travelmate (Overview, Wireless Stations, Log View) [a-travelmate]; HTTPS DNS Proxy [a-https-dns-proxy]; wifischedule [a-wifischedule]; Wake on LAN (etherwake) [a-wol]; Terminal (ttyd) [a-ttyd]; HDD Idle [a-hd-idle]; CoovaChilli; miniDLNA; Transmission; p910nd printer server; SNMPD; SmartDNS; NextDNS; Tor; Chrony; VRRP (keepalived); LLDP; RP PPPoE Server/Relay; frp client/server; NATMap; PageKite; udpxy; omcproxy; Squid; Tinyproxy; Network UPS Tools ([l-menus-2410] for all of these); AdGuard Home (master) [l-tree-master].
- Status: Traffic Monitor (vnstat2: Graphs, Configuration) [a-vnstat2]; strongSwan IPsec; SoftEther status; Station History (master).
- System: Custom Commands [a-commands]; ACL Settings (LuCI logins with per-group access levels) [l-menus-2410]; Advanced Reboot; File Browser / File Manager.
- VPN: Cloudflare Zero Trust Tunnel; Libreswan IPSec; strongSwan IPsec (swanctl) [l-menus-2410]; Tailscale (master) [l-tree-master].
- Firewall sub-page: BCP38 at Network > Firewall > BCP38 [a-bcp38].

---

## 3. Cross-map table

Concept names are plain words. "—" means no menu item was found in the sources read (absence of a
page, not proof the feature cannot be done by hand). Tier (section 4.3) is shown in the Notes
column as T1/T2/T3.

| Concept (plain words) | Expert term | DD-WRT location | OpenWrt location | Linux mechanism | Notes |
|---|---|---|---|---|---|
| Wireless network | Access point, SSID, WPA2/WPA3 | Wireless > Basic Settings; Wireless > Wireless Security [dd-wlbasic] [dd-wpa] | Network > Wireless (General Setup, Wireless Security) [l-v-wireless] | hostapd (wpad) via netifd wireless; mac80211 | T1. Both support several SSIDs per radio (DD-WRT "Virtual Interfaces"). |
| Wi-Fi radio tuning | Channel, width, TX power, country, beacon/DTIM/RTS | Wireless > Basic Settings (all builds; includes advanced options on mac80211); Wireless > Advanced Settings (Broadcom only) [dd-wlbasic] [dd-wladv] [dd-menu] | Network > Wireless (device General/Advanced; network Advanced) [l-v-wireless] | mac80211/cfg80211, regulatory db | T2 (channel/width); T3 (beacon, DTIM, RTS, antennas). |
| Wi-Fi neighbourhood scan | Site survey, channel analysis | Status > Wireless (site survey files exist: `Site_Survey.asp`, `Channel_Survey.asp`; placement **(unverified)**) [dd-kromo] | Status > Channel Analysis; Network > Wireless > Scan [l-status-2410] [l-v-wireless] | nl80211 scan (iwinfo) | T2. |
| Home network | LAN bridge, router IP, subnet | Setup > Basic Setup > Router IP [dd-index] | Network > Interfaces (lan, br-lan device) [l-v-interfaces] | Linux bridge, netifd | T2 (changing the router IP/subnet). |
| Uplink | WAN connection type (DHCP, static, PPPoE, PPTP/L2TP, LTE) | Setup > Basic Setup > WAN Connection Type [dd-index] [dd-ddwrt-c] | Network > Interfaces > wan, protocol [l-v-interfaces] [l-protocols-2410] | netifd protocol handlers, udhcpc, pppd, ModemManager/uqmi | T1 (initial setup). |
| Mobile data and DSL uplink | LTE/5G modem, tethering, xDSL | WAN types Mobile Broadband, iPhone/Android tethering, PPPoA, DSL Modem Bridge [dd-ddwrt-c] | Interfaces protocols 3g/qmi/mbim/ncm/modemmanager; Status > xDSL [l-protocols-2410] [l-dsl] | cdc/qmi drivers, ModemManager, DSL firmware | T3. |
| Borrowed MAC | MAC address clone | Setup > MAC Address Clone [dd-wanmac] | Network > Interfaces > Devices > MAC address [l-tools-network] | `ip link set address` | T3. |
| Address pool | DHCP server range and lease time | Setup > Basic Setup > DHCP [dd-dhcp-c]; Setup > Networking > Multiple DHCP Servers [dd-mdhcp] | Network > Interfaces > (iface) > DHCP Server [l-v-interfaces] | dnsmasq (IPv4), odhcpd (IPv6) | T2. |
| Fixed addresses | Static DHCP leases / reservations | Services > Services > DHCP Server Setup > Static Leases [dd-mod-dhcpd] | Network > DHCP and DNS > Static Leases (24.10); Network > DHCP > Leases (25.12) [l-v-dhcp-2410] [l-v-dhcp-2512] | dnsmasq `dhcp-host` | T2 (high). Google's app notes reservations are needed before port forwarding [google-reservation]. |
| Name lookup | DNS forwarder/cache, upstream servers, local names | Setup > Basic Setup (Static DNS, Use dnsmasq); Services > Services > Dnsmasq Infrastructure, SmartDNS [dd-dhcp-c] [dd-mod-dhcpd] | Network > DHCP and DNS (24.10) or Network > DNS (25.12); Interfaces > Advanced > custom DNS [l-v-dhcp-2410] [l-v-dns-2512] | dnsmasq; optional unbound/smartdns | T2. |
| Private name lookup | DNS over HTTPS/TLS, DNSSEC, recursive resolver | Dnsmasq "Encrypt DNS" and DNSSEC; Unbound option; Forced DNS Redirection (incl. DoT) [dd-mod-dhcpd] [dd-dhcp-c] | DNS > DNSSEC tab; Services > HTTPS DNS Proxy; SmartDNS, NextDNS, unbound apps [l-v-dns-2512] [a-https-dns-proxy] | dnsmasq, https-dns-proxy, stubby/unbound | T3. |
| Blocklist | DNS ad/tracker blocking | Setup > Basic Setup "Block ads using DNS"; Services > Ad Blocking (Privoxy proxy) [dd-dhcp-c] [dd-mod-privoxy] | Services > Adblock, AdBlock Fast; AdGuard Home (master) [a-adblock] [a-adblock-fast] | resolver blocklists (dnsmasq/unbound), Privoxy | T2. DD-WRT's "Ad Blocking" tab is a filtering proxy, not DNS. |
| Bad-address blocklist | IP/country blocklists, brute-force ban | Security > Firewall (Country Blacklist/Whitelist, limit SSH/Telnet) [dd-firewall] | Services > banIP [a-banip] | nftables sets (banIP), iptables (DD-WRT) | T3. |
| Road map | Routing table, static routes | Setup > Advanced Routing > Routing Tables [dd-routing] | Network > Routing > Static IPv4/IPv6 Routes; Status > Routing [l-v-routes] [l-status-2410] | kernel FIB, `ip route` | T3. |
| Rules for roads | Policy-based routing | Setup > Advanced Routing > Routing Policies; OpenVPN/WireGuard "Source Routing (PBR)" [dd-routing] [dd-eop] [dd-mod-ovpncl] | Network > Routing > IPv4/IPv6 Rules; Services > Policy Routing [l-v-routes] [a-pbr] | `ip rule`, fwmark, nftables | T3. Common reason: send one device through a VPN. |
| Road-map sharing | Dynamic routing (OSPF, BGP, RIP, OLSR, Babel) | Setup > Advanced Routing (OSPF, BGP, RIP2, Zebra, OLSR) [dd-routing] | add-ons: babeld, OLSR, bmx7 apps [l-menus-2410] | Quagga/FRR/Bird (DD-WRT), babeld/olsrd | T3. |
| Gatekeeper | Firewall zones and rules | Security > Firewall [dd-firewall] | Network > Firewall > General Settings (zones), Traffic Rules [l-fw-views] | firewall4 → nftables (OpenWrt); iptables-restore (DD-WRT) [dd-fw-c] [ow-fw4] | T3 for rules; T2 for "is it on". |
| Attack shields | SYN/flood limits, port-scan block, invalid packets | Security > Firewall > Block WAN requests, Impede WAN DoS [dd-firewall] | Firewall > General Settings (SYN-flood protection, drop invalid) **(option labels unverified)** [l-fw-views] | netfilter rate limits | T3. |
| Address sharing | NAT / masquerade | implicit; per-interface "Masquerade / NAT" in Port Setup [dd-portsetup] | Firewall zone "Masquerading"; Firewall > NAT Rules (SNAT) [l-fw-views] | nftables/iptables masquerade, SNAT | T3 (on by default). |
| Door forwarding | Port forwarding (DNAT) | NAT / QoS > Port Forwarding, Port Range Forwarding [dd-fwdspec] [dd-fwd] | Network > Firewall > Port Forwards [l-fw-views] | DNAT | T1 among people who open the UI (judgement; see 4.3). |
| Open-to-all host | DMZ host | NAT / QoS > DMZ [dd-dmz] | — (done as a forward of all ports) | DNAT of everything | T2. |
| One-to-one address | 1:1 NAT | NAT / QoS > IP Forwarding (1:1 NAT) [dd-fwdip] | Firewall > NAT Rules plus Port Forwards (manual) [l-fw-views] | SNAT+DNAT pair | T3. |
| Knock-to-open | Port triggering | NAT / QoS > Port Triggering [dd-trig] | — | conntrack-driven temporary DNAT | T3. No LuCI page. |
| Automatic door opening | UPnP IGD, NAT-PMP, PCP | NAT / QoS > UPnP [dd-upnp] | Services > UPnP IGD & PCP [a-upnp] | miniupnpd (OpenWrt); `upnpd` (DD-WRT) [dd-upnp-svc] | T2. |
| VPN pass-through | Conntrack/NAT helpers for PPTP/IPsec/L2TP | Security > VPN Passthrough [dd-vpnpass] | Firewall zone > Conntrack Settings (helpers) [l-fw-views] | nf_conntrack helpers | T3. |
| Tunnel (WireGuard) | WireGuard VPN | Setup > Tunnels (protocol WireGuard) [dd-eop] | Network > Interfaces, protocol WireGuard; Status > WireGuard [l-wg] | kernel wireguard + wireguard-tools | T2. DD-WRT puts it under Setup, not Services > VPN. |
| Tunnel (other VPN) | OpenVPN, PPTP, SoftEther, IPsec, Tailscale, Cloudflare tunnel | Services > VPN (PPTP server/client, OpenVPN server/client, SoftEther) [dd-pptp] [dd-mod-ovpn] [dd-mod-ovpncl] [dd-mod-softether] | VPN > OpenVPN (to 25.12; Interfaces protocol on master); VPN > strongSwan/Libreswan, Cloudflare, Tailscale (master) [a-openvpn] [l-menus-2410] [l-tree-master] | openvpn, pppd/pptpd, strongSwan, tailscaled | T2 (OpenVPN client); T3 (servers, IPsec). |
| Network-in-a-pipe | EoIP, GRE, VXLAN, IPIP, 6in4 tunnels | Setup > Tunnels (EoIP, VXLAN) [dd-eop] | Interfaces protocols gre, vxlan, ipip, ipv6 tunnels; Network > EoIP tunnel [l-protocols-2410] | kernel tunnel drivers | T3. |
| Traffic shaping | QoS, SQM (bufferbloat control) | NAT / QoS > QoS (HTB/HFSC + fq_codel/cake/pie; priorities by service, IP, MAC, port) [dd-qos] [dd-qos-c] | Network > SQM QoS; Network > QoS (legacy), qosify (master) [a-sqm] [a-qos] | tc qdiscs (cake, fq_codel), IFB for ingress | T2. |
| Fair share per device | Per-user bandwidth limits | NAT / QoS > QoS > Default Bandwidth Level (per-user limits) [dd-qos] | — (cake per-host isolation via SQM advanced options **(unverified)**) | tc classes / cake host isolation | T3. |
| Load balancing | Multi-WAN load balance and failover | — (only PPPoE Dual/MLPPP WAN type, bonding, VPN "Failover Member") [dd-ddwrt-c] [dd-eop] | Network > MultiWAN Manager; Status > MultiWAN Manager [a-mwan3] | mwan3: ip rules, fwmarks, health pings | T3. Notable DD-WRT gap. |
| Health checks | Connectivity watchdog, auto-reboot, interface restart | Administration > Keep Alive (WDS/Connection Watchdog, Proxy Watchdog); VPN client watchdog [dd-alive] [dd-mod-wdswd] | Services > Watchcat [a-watchcat]; mwan3 tracking [a-mwan3] | ping loop → reboot / ifup / script | T3. |
| Scheduled reboot | Timed reboot | Administration > Keep Alive > Schedule Reboot [dd-mod-sched] | Services > Watchcat (Periodic Reboot); System > Scheduled Tasks [a-watchcat] [l-system-2410] | cron / watchcat | T2. |
| Name for my home | Dynamic DNS | Setup > DDNS [dd-ddns] | Services > Dynamic DNS [a-ddns] | inadyn (DD-WRT) [dd-ddns-svc]; ddns-scripts (OpenWrt) | T2. |
| Padlock certificate | ACME / Let's Encrypt certificates | — | Services > ACME certificates [a-acme] | acme.sh | T3. |
| Hosting | Local web server, reverse proxy, inbound tunnels | Services > Services > Lighttpd Web Server [dd-mod-lighttpd] | Services > uHTTPd; frp client/server, Reverse proxy (xfrpc), PageKite, NATMap, Cloudflare tunnel [a-uhttpd] [l-menus-2410] | uhttpd, lighttpd, frp, cloudflared | T3. No nginx/Caddy reverse-proxy page found in either. |
| Router web page access | Admin UI over HTTP/HTTPS, remote admin | Administration > Management > Web Access, Remote Access [dd-base] | System > Administration > HTTP(S) Access; Services > uHTTPd [l-system-2410] [a-uhttpd] | httpd (DD-WRT), uhttpd (OpenWrt) | T2. |
| Devices | Connected clients (DHCP leases, Wi-Fi stations, ARP) | Status > LAN (Active Clients, DHCP Clients); Status > Wireless (clients) [dd-st-lan] [dd-st-wl] | Status > Overview (DHCP leases, associated stations); Station History (master) [l-status-include] [l-tree-master] | dnsmasq leases, `iw station dump`, neighbour table | T1. Google's app puts devices on the main Wi-Fi screen [9to5]. |
| Usage | Bandwidth per device | — (RFlow/MACupd export to an external collector) [dd-mod-rflow] | Services > Bandwidth Monitor (nlbwmon) [a-nlbwmon] | conntrack accounting via netlink | T2 (wanted, judgement + [chetty]). DD-WRT gap. |
| Traffic history | Per-interface live and monthly traffic | Status > Bandwidth (live); Status > WAN > Traffic by Month (ttraff) [dd-st-bw] [dd-st-inet] | Status > Realtime Graphs; Status > Traffic Monitor (vnstat2); Statistics (collectd) [l-status-2410] [a-vnstat2] [a-statistics] | /proc/net/dev counters, vnstat, collectd | T2. |
| Long-term monitoring | Metrics export (collectd, SNMP, Zabbix) | Services > Services > SNMP, Zabbix [dd-mod-snmp] [dd-mod-zabbix] | Statistics (collectd plugins); Services > SNMPD [a-statistics] [l-menus-2410] | collectd, snmpd, zabbix agent | T3. |
| Speed test | WAN throughput test | Status > WAN > Speedtest; Services > SpeedChecker [dd-st-inet] [dd-speedchecker] | Network > LibreSpeed (master) [l-tree-master] | speedtest client | T2. |
| Schedules | Cron jobs | Administration > Management > Cron [dd-base] | System > Scheduled Tasks [l-system-2410] | crond | T3. |
| Allowed hours | Access restriction schedules (per-device internet time) | Access Restrictions > WAN Access (policy, clients, days, time) [dd-filters] | Network > Firewall > Traffic Rules > Time Restrictions [l-fw-views] | firewall time matches | T2. Parental-control use. |
| Website blocking | URL / keyword / service / country blocking per device | Access Restrictions > WAN Access (URL, keyword, services, country) [dd-filters] | — (adblock allow/block lists apply to all devices; no per-device URL rules page found) [a-adblock] | string/layer7 match (DD-WRT); DNS blocklists | T2. LuCI gap for per-device website rules. |
| Wi-Fi off hours | Radio scheduling | Wireless > Advanced Settings > Radio Time Restrictions on Broadcom builds; [dd-en] also has a Basic Settings legend of that name, so on mac80211 it is likely in Basic Settings **(unverified)** [dd-wladv] [dd-en] | Services > wifischedule [a-wifischedule] | cron + `wifi down/up` | T3. |
| Diagnostics | Ping, traceroute, nslookup, ARP scan | Administration > Commands (shell) [dd-diag] | Network > Diagnostics [l-v-diag] | ping, traceroute, nslookup | T2. DD-WRT has no point-and-click ping page in its menu. |
| Live system status | Uptime, load, memory, CPU temperature, processes, connections | Status > Router [dd-st-router] | Status > Overview, Processes, Realtime Graphs (Load, Connections) [l-status-2410] | /proc, ubus system info | T1 (overview); T3 (processes). |
| System name and clock | Hostname, time zone, NTP client/server | Setup > Basic Setup (Router Name, Hostname, NTP Client); Services > Chronyd NTP Server [dd-index] [dd-mod-chrony] | System > System (General Settings, Time Synchronization incl. "Provide NTP server") [l-v-system] | sysntpd (busybox ntpd), chronyd | T2 (time zone); T3 (NTP server). |
| Logs | System/kernel log, remote syslog, crash log | Status > Syslog, Crashlog; Services > Services > System Log (remote) [dd-mod-syslog] [dd-crashlog] | Status > System Log, Kernel Log; System > System > Logging [l-status-2410] [l-v-system] | logd/logread, syslogd | T2. |
| Save and restore | Backup/restore config, factory reset | Administration > Backup; Factory Defaults [dd-backup] [dd-factory] | System > Backup / Flash Firmware (Backup, Restore, Perform reset) [l-v-flash] | sysupgrade -b, NVRAM (DD-WRT) | T2. |
| Firmware upgrade | Flash new image, keep settings | Administration > Firmware Upgrade [dd-upgrade] | System > Backup / Flash Firmware; System > Attended Sysupgrade [l-v-flash] [a-asu] | sysupgrade | T1 (in OpenWrt image-builder data; evidence [asu-api]). |
| Reboot | Restart router | Administration (reboot button on Management **(unverified)**); Keep Alive scheduled reboot | System > Reboot [l-system-2410] | reboot | T1. |
| Admin password | Login credentials, password policy | Administration > Management > Login Credentials [dd-base] | System > Administration > Router Password (+ Password Policy on master) [l-system-2410] [l-system-master] | /etc/shadow (OpenWrt), NVRAM (DD-WRT) | T1 by importance; only 14% of UK ISP-router users ever change it [ibm-86]. |
| More admin users | Multiple logins / ACL | — (single admin login) [dd-base] | System > ACL Settings (luci-app-acl) [l-menus-2410] | rpcd ACLs | T3. |
| Remote shell | SSH/Telnet server, keys | Services > Services > Secure Shell, Telnet; Management > Remote Access [dd-mod-sshd] [dd-mod-telnet] [dd-base] | System > Administration > SSH Access, SSH-Keys; Services > Terminal (ttyd) [l-v-dropbear] [a-ttyd] | dropbear, telnetd, ttyd | T2. |
| Custom scripts | Startup/shutdown/firewall scripts, command runner | Administration > Commands (Startup, Shutdown, Firewall, USB, Custom scripts) [dd-diag] | System > Startup (local startup); System > Custom Commands [l-system-2410] [a-commands] | rc.local, procd init | T3. |
| Add-on software | Package manager | — (no package page in menu.c) [dd-menu] | System > Software [a-package-manager] | opkg (24.10), apk (25.12+) | T2 for OpenWrt users (default in `luci`). |
| Wi-Fi allow/deny list | Wireless MAC filter | Wireless > MAC Filter [dd-macfilter] | Network > Wireless > MAC-Filter [l-v-wireless] | hostapd `macaddr_acl` | T2. |
| Guest network | Isolated SSID on its own subnet/VLAN | Wireless > Basic Settings > Virtual Interface, Unbridged + Net Isolation; Setup > Networking (bridges, Multiple DHCP) [dd-wlbasic] [dd-portsetup] [dd-mdhcp] | Composite: new interface (Interfaces) + SSID + firewall zone + DHCP; "Isolate Clients" in Wireless Advanced [l-v-interfaces] [l-v-wireless] | separate bridge/subnet + firewall zone | T2. Neither firmware has a one-click "Guest network" page. |
| Wireless bridge / repeater | Client, repeater bridge, WDS, relay | Wireless > Basic Settings (Station, Repeater, Repeater Bridge); Wireless > WDS [dd-wlbasic] [dd-wds] | Network > Wireless (Client mode, WDS option **(unverified label)**); relay protocol (relayd); Services > Travelmate [l-v-wireless] [l-protocols-2410] [a-travelmate] | 4-address mode, relayd | T2. |
| Mesh | 802.11s mesh, batman-adv | Radio Mode "Mesh / 802.11s" [dd-ddwrt-c] | Network > Wireless mode Mesh (Mesh Id, mesh forwarding); batman-adv protocol [l-v-wireless] [l-protocols-2410] | mac80211 mesh, batman-adv | T3. |
| Roaming help | 802.11r/k/v, band steering | Wireless > Roaming (FT, 802.11k/v, MBO, Band-Steering) [dd-roaming] | Network > Wireless > WLAN roaming tab; Network > Usteer; DAWN [l-v-wireless] [a-usteer] [a-dawn] | hostapd FT/RRM/BTM, usteer, DAWN | T3. |
| One-button pairing | WPS push button | Services > Services > SES/AOSS/EZ-SETUP/WPS Button [dd-mod-ses] | Wireless Security: "Enable WPS pushbutton" [l-v-wireless] | hostapd WPS | T3. |
| Company-style Wi-Fi login | WPA-Enterprise, RADIUS, 802.1X | Wireless Security (Enterprise modes); Wireless > RADIUS; Services > FreeRADIUS; Port Setup wired 802.1X [dd-wpa] [dd-radauth] [dd-freeradius] [dd-portsetup] | Wireless Security (EAP, RADIUS fields, dynamic VLAN) [l-v-wireless] | hostapd + external/local RADIUS (FreeRADIUS) | T3. |
| Port groups | VLANs, switch port config | Setup > Switch Config; Setup > Networking > VLAN Tagging [dd-vlan] [dd-vlantag] | Network > Switch (swconfig); Interfaces > Devices (Bridge VLAN filtering, DSA); Switch/VLAN config (master) [l-v-switch] [l-tools-network] [l-network-master] | DSA bridge VLANs or swconfig | T3. |
| Joined cables | Bridges, bonding/link aggregation, port isolation | Setup > Networking (Bridging, Bonding, Port Setup) [dd-networking] [dd-bonding] | Interfaces > Devices (bridge); bonding: no LuCI protocol in 24.10 list [l-tools-network] [l-protocols-2410] | Linux bridge, bonding driver | T3. |
| Next-generation addresses | IPv6: prefix delegation, RA, DHCPv6, ULA, 6in4 | Setup > IPv6 (DHCPv6 client/server, radvd); Dnsmasq IPv6 [dd-ipv6] [dd-mod-dhcpd] | Interfaces (DHCPv6 client, Delegate IPv6 prefixes, IPv6 assignment length, IPv6 Settings / RA tabs, ULA prefix) [l-v-interfaces] | odhcp6c, odhcpd (OpenWrt); dhcp6c/radvd/dnsmasq (DD-WRT) | T2. |
| Wake a computer | Wake-on-LAN | Administration > WOL (manual + daemon) [dd-wol] | Services > Wake on LAN [a-wol] | etherwake / magic packet | T3. |
| USB drive | USB storage, mounting, swap, zram | Services > USB; Management > JFFS2, MMC/SD, CIFS automount [dd-mod-usb] [dd-mod-jffs2] [dd-mod-cifs] | System > Mount Points (incl. SWAP); System > System > ZRam; Services > HDD Idle [l-v-mounts] [l-v-system] [a-hd-idle] | block-mount, kernel USB storage | T2. |
| File sharing | SMB, NFS, FTP, rsync | Services > NAS (Samba, FTP, NFS, rsync) [dd-mod-samba4] [dd-mod-ftp] [dd-mod-nfs] [dd-mod-rsync] | Services > Network Shares (samba4 / ksmbd) [a-samba4] [a-ksmbd] | samba, ksmbd, nfsd, proftpd | T2. |
| Media and downloads | DLNA, Plex, BitTorrent | Services > NAS (DLNA, Plex, Transmission); NAT / QoS > P2P (CTorrent) [dd-mod-minidlna] [dd-mod-plex] [dd-mod-transmission] [dd-p2p] | Services > miniDLNA, Transmission, Aria2 [l-menus-2410] | minidlna, transmission | T3. |
| Printer sharing | USB print server | Services > USB > USB Printer Support [dd-mod-usb] | Services > p910nd [l-menus-2410] | p910nd | T3. |
| Hotspot login page | Captive portal | Services > Hotspot (CoovaChilli, NoDogSplash, WiFiDog, redirects) [dd-hotspot] | Services > CoovaChilli (24.10) [l-menus-2410] | coova-chilli, nodogsplash/openNDS | T3. |
| Dial-in server | PPPoE server / relay | Services > PPPoE Server; Services > Services > PPPoE Relay [dd-pppoesrv] [dd-mod-pppoerelay] | Services > RP PPPoE Server / Relay [l-menus-2410] | rp-pppoe | T3. |
| Lights and pins | LEDs, GPIO | Setup > Switch Config (switch LEDs off); Status > GPIO I/O [dd-vlan] [dd-gpio] | System > LED Configuration [l-system-2410] | /sys/class/leds, GPIO sysfs | T3. |
| Kernel knobs | sysctl, connection limits, IRQ balance, overclocking, offload | Administration > Sysctl; Management > Network Stack Tuning, Overclocking; Services > irqbalance; Basic Setup offload (SFE/NSS) [dd-sysctl] [dd-mod-netset] [dd-mod-oc] [dd-mod-irqbalance] [dd-index] | Firewall > Routing/NAT Offloading; Global network options > Packet Steering; Services > irqbalance [l-fw-views] [l-v-interfaces] [l-menus-2410] | sysctl, nf flowtable, RPS/XPS | T3. |
| Look and language | UI theme, language | Management > Language Selection, Web UI Styles [dd-mod-lang] [dd-mod-style] | System > System > Language and Style [l-v-system] | — | T3. |
| Anonymity and proxies | Tor, HTTP proxy | Services > Services > Tor; Services > Ad Blocking (Privoxy) [dd-mod-tor] [dd-mod-privoxy] | Services > Tor, Squid, Tinyproxy, Privoxy [l-menus-2410] | tor, squid, privoxy | T3. |
| Group TV | Multicast routing, IGMP proxy, IPTV | Services > Services > SMCRouted; per-interface Multicast Forwarding [dd-mod-smcroute] [dd-portsetup] | Services > omcproxy, udpxy [l-menus-2410] | smcroute, omcproxy, igmpproxy | T3. |
| Spare router | VRRP high availability | — | Services > VRRP (keepalived) [l-menus-2410] | keepalived | T3. |
| Neighbour discovery | LLDP / LLTD, mDNS | Services > Services > LLTD, mDNS/Avahi [dd-mod-lltd] [dd-services] | Services > LLDP [l-menus-2410] | lldpd, lld2d, avahi/umdns | T3. |
| Alerts | Email/hotplug notifications | Security > Connection Warning Notifier [dd-mod-notifier] | adblock/banIP E-Mail tabs; mwan3 Notify [a-adblock] [a-banip] [a-mwan3] | msmtp/sendmail, hotplug scripts | T3. |
| Extra servers | Load balancer (IPVS), containers, ISP management | Setup > Networking > IP Virtual Server; Status > CWMP [dd-ipvs] [dd-menu] | Docker/LXC apps (dockerman, lxc) **(menu paths unverified)** [l-tree-2410] | IPVS, docker/lxc, TR-069 | T3. |

Concept rows: 83.

---

## 4. Usage reality

### 4.1 Evidence found

| # | Evidence | What it shows | Caveats | Source |
|---|---|---|---|---|
| E1 | Broadband Genie survey of UK broadband users (2024 round 3,045 respondents, Jan–Apr 2024, per search summary), as reported by IBM Security Intelligence: 86% never changed the router admin password; 52% never adjusted any factory setting; 89% never updated firmware; 89% never changed the default network name; 72% never changed the Wi-Fi password. | The general public barely opens the router UI. Among the four actions measured, changing the Wi-Fi password (28% ever did) is the most common, then admin password (14%), then SSID and firmware (11% each). | ISP routers, UK, self-reported. Primary page returned HTTP 403, so figures come via IBM's article; IBM's attribution of years is loose. | [ibm-86], [bg-research] (403), [bg-2022] (403) |
| E2 | Google Home app (Nest Wifi / Google Wifi) exposes, besides the device list with per-device pause, only these "Advanced networking" items: DNS, WAN, LAN, UPnP, IPv6, DHCP IP reservations, Port management, Network mode. | What a mass-market vendor chose as the whole configurable surface: a revealed-preference proxy for Tier 1–2. | Vendor curation, not measured use. 2020 article. | [9to5], [google-reservation] |
| E3 | ASU server "top packages" over the last 30 days (fetched 2026-11-30): `luci` 84,424 requests; `luci-app-attendedsysupgrade` 76,026; `luci-ssl` 53,804; `luci-app-firewall` 40,927; `luci-app-package-manager` 40,658; `luci-proto-ipv6` 40,037; `luci-proto-ppp` 39,885. No optional add-on (SQM, WireGuard, adblock, DDNS, UPnP, statistics, mwan3, nlbwmon, banIP…) is in the top 100; the 100th entry has 26,080. | Among people who build custom OpenWrt images, every add-on concept appears in fewer requests than 26,080, i.e. under about 31% of the `luci` count. The web UI, HTTPS admin and upgrades are near-universal for this group. | Counts are package occurrences across build requests, default packages included; the API caps at 100 rows ([asu-code]); ASU users are self-selected (they installed the ASU client), which inflates `luci-app-attendedsysupgrade`. Not runtime usage. | [asu-api], [asu-code], [asu-stats] |
| E4 | OpenWrt has no runtime telemetry or package popularity data: a 2021 forum request for "most popular packages" got the answer that OpenWrt has none; a June 2026 openwrt-devel RFC proposes server-side aggregate counters precisely because none exist. | There is no public evidence base for feature-level usage of OpenWrt beyond E3. | — | [ow-pop-thread], [ow-rfc] |
| E5 | Field study (CHI 2010, 6 households, 24 people) of a tool that showed bandwidth use per machine: visibility changed how households understood and negotiated bandwidth. | Per-device usage is something households engage with once shown. | Tiny sample; Windows tool, not a router. | [chetty] |

Not usable as evidence: GitHub issue/PR counts per LuCI app (e.g. 326 titled `luci-app-adblock`
vs 25 for `luci-app-sqm`) mostly track how often a maintainer pushes updates, not how many people
use the app. No DD-WRT forum poll on feature use was found ([search-ddwrt-poll]); the DD-WRT wiki
and forum could not be read.

### 4.2 What this means for the owner's belief

Partly evidence-backed: for the general public, E1 shows about half never change a single setting
and only 11–28% ever touch even the most basic items. For DD-WRT/OpenWrt users specifically, there is
no measurement of how much of the UI they touch; E3 only shows that no single add-on reaches a third
of OpenWrt image builds. "Under 10% of DD-WRT" is plausible (the DD-WRT tree in section 1 has 50+
sub-pages and well over 100 settings groups) but is not measured anywhere found.

### 4.3 Tiers

Basis: **E** = supported by evidence above (cited); **J** = my judgement from the menu structure,
defaults and vendor curation. Most of this ranking is J.

**Tier 1 — nearly everyone who opens the UI**

| Concept | Basis |
|---|---|
| Wireless network (name, password, security) | E1 (most-changed of measured items), E2 |
| Devices (connected clients) | E2 (main screen in Google's app) |
| Uplink (connection type at setup) | E2 (WAN in vendor set); J |
| Admin password | E1 (measured, low uptake but first-line security); J |
| Firmware upgrade | E1 (measured), E3 (ASU in 76k of OpenWrt build requests) |
| Live system status (overview page) | J (landing page in both UIs) |
| Reboot | J |
| Door forwarding (port forward) | E2 (vendor exposes it); tier placement J |

**Tier 2 — common power-user**

Fixed addresses (E2), Name lookup / custom DNS (E2), Automatic door opening / UPnP (E2),
Next-generation addresses / IPv6 (E2), Home network / router IP and Address pool (E2 "LAN"),
Wireless bridge/repeater (E2 "network mode"; J), Guest network (J), Blocklist / DNS ad blocking (J),
Traffic shaping / SQM (J), Tunnel: WireGuard and OpenVPN client (J), Name for my home / DDNS (J),
Usage per device (J, E5), Traffic history (J), Allowed hours and Website blocking (J), Wi-Fi radio
tuning: channel/width (J), Wi-Fi allow/deny list (J), Open-to-all host / DMZ (J), Diagnostics (J),
Logs (J), Save and restore (J), Scheduled reboot (J), Remote shell / SSH (J), Router web page access
/ HTTPS (E3 `luci-ssl` 53.8k; J), USB drive and File sharing (J), Speed test (J), System name and
clock (J), Add-on software (E3 for OpenWrt; J).

**Tier 3 — rare / expert**

Everything else in section 3: policy routing, load balancing, health checks, dynamic routing, other
tunnels, VPN servers and IPsec, firewall rules/zones beyond defaults, attack shields, NAT rules and
1:1 NAT, port triggering, VPN pass-through, VLANs/switch, bridges/bonding, mesh, roaming help, WPS,
enterprise Wi-Fi/RADIUS, captive portal, PPPoE server, private DNS (DoH/DNSSEC), IP/country
blocklists, certificates, hosting/reverse proxy, monitoring/SNMP, cron, custom scripts, kernel
knobs, look and language, more admin users, media/downloads, printer, LEDs/GPIO, Wi-Fi off hours,
Wake-on-LAN, multicast/IPTV, VRRP, neighbour discovery, alerts, extra servers, mobile data/DSL
specifics, borrowed MAC, fair share per device. All J; E3 says only that none of the OpenWrt add-ons
among them reaches a third of build requests.

---

## 5. Gaps and surprises

- **Both wikis are behind bot walls.** wiki.dd-wrt.com and openwrt.org returned an Anubis "Access
  Denied" page to every automated fetch. The trees above come from source, which is closer to what
  ships than the wikis are, but any wiki-only explanations (e.g. recommended values) were not read.
- **WireGuard placement differs.** DD-WRT: Setup > Tunnels (with EoIP/VXLAN), not Services > VPN.
  OpenWrt: a protocol in Network > Interfaces; there is no `luci-app-wireguard` in 24.10 or later.
- **OpenVPN is moving.** LuCI master removed `luci-app-openvpn` in favour of an Interfaces protocol
  (`luci-proto-openvpn`). 24.10 and 25.12 still have VPN > OpenVPN.
- **25.12 splits DHCP and DNS** into two Network pages, and switches System > Software to apk.
- **No "Guest network" page in either firmware.** DD-WRT composes it from a virtual SSID set to
  Unbridged with Net Isolation; LuCI from an interface, an SSID, a firewall zone and a DHCP pool.
  A single concept page would be a usability win.
- **DD-WRT has no multi-WAN, no per-device usage, no package manager, no ACME page.** OpenWrt
  covers these with add-ons (mwan3, nlbwmon, Software, acme).
- **LuCI has no DMZ, port triggering, VPN-passthrough or per-device website/keyword blocking page.**
  DD-WRT has all four. LuCI's nearest for parental schedules is the Time Restrictions tab on firewall
  Traffic Rules.
- **DD-WRT's "Ad Blocking" tab is Privoxy** (an HTTP filtering proxy); its DNS ad blocking is a
  single checkbox in Basic Setup > DHCP.
- **DD-WRT's "Commands" page is a shell**, so DD-WRT has no point-and-click ping/traceroute page.
- **DD-WRT menus vary by build flag and hardware** (section 1 "Shown when"). The biggest split is
  the chipset: mac80211 (`HAVE_MADWIFI`) builds have no Wireless > Advanced Settings or RADIUS tab
  (advanced radio options sit inside Basic Settings) but can have Roaming; Broadcom builds have
  per-radio Advanced and RADIUS tabs and never Roaming. Parity should target the mac80211 build.
- **Some DD-WRT page files are not in `kromo/dd-wrt/`** (`eop-tunnel.asp`, `Nintendo.asp`,
  `Milkfish.asp`, `MyPage.asp`, `Info.htm`, `Status_CWMP.asp`); their groups are taken from the C
  renderers where found, otherwise marked unverified.
- **OpenWrt doc URLs could not be verified** for this file; only openwrt.org pages surfaced by
  search are linked ([ow-luci-essentials], [ow-managing-packages], [ow-25-12-5]).

---

## 6. Reference links

DD-WRT source, pinned to mirror commit `4590aabbd4605bcf98d131efc28621f8d6af46e7` (2026-11-30).

[dd-repo]: https://github.com/mirror/dd-wrt
[dd-menu]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/menu.c
[dd-en]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/lang_pack/english.js
[dd-kromo]: https://github.com/mirror/dd-wrt/tree/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt
[dd-index]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/index.asp
[dd-dhcp-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/dhcp.c
[dd-ddwrt-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/dd-wrt.c
[dd-wireless-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/wireless.c
[dd-ipv6]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/ipv6/ipv6.ipv6config
[dd-ddns]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/DDNS.asp
[dd-wanmac]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/WanMAC.asp
[dd-routing]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Routing.asp
[dd-vlan]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Vlan.asp
[dd-networking]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Networking.asp
[dd-portsetup]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/portsetup.c
[dd-bonding]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/bonding.c
[dd-mdhcp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/mdhcp.c
[dd-ipvs]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/ipvs.c
[dd-vlantag]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/vlantagging.c
[dd-eop]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/eoptunnel.c
[dd-wlbasic]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_Basic.asp
[dd-radauth]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_radauth.asp
[dd-wpa]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/WL_WPATable.asp
[dd-roaming]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/roaming.c
[dd-wlmac]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_MAC.asp
[dd-macfilter]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/macfilter.c
[dd-wladv]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_Advanced.asp
[dd-wds]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wireless_WDS.asp
[dd-mac80211]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/networking/wifi/mac80211.c
[dd-services]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Services.asp
[dd-mod-dhcpd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/udhcpd/config/dhcpd.webservices
[dd-mod-sshd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/dropbear/config/sshd.webservices
[dd-mod-syslog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/syslog/syslog.webservices
[dd-mod-telnet]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/telnet/telnet.webservices
[dd-mod-ttraff]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/ttraff/ttraff.webservices
[dd-mod-rstats]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rstats/config/rstats.webservices
[dd-mod-rflow]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rflow/config/rflow.webservices
[dd-mod-snmp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/snmp/config/snmp.webservices
[dd-mod-zabbix]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/zabbix/config/zabbix.webservices
[dd-mod-chrony]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/chrony/config/chronyd.webservices
[dd-mod-tor]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/tor/config/tor.webservices
[dd-mod-smcroute]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/smcroute/config/smcrouted.webservices
[dd-mod-pppoerelay]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rp-pppoe/config/pppoe-relay.webservices
[dd-mod-pptp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/pptpd/config/pptp.webservices
[dd-mod-hwmon]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/hwmon/hwmon.webservices
[dd-mod-lighttpd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/lighttpd/configs/lighttpd.webservices
[dd-mod-irqbalance]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/irqbalance/config/irqbalance.webservices
[dd-mod-arpd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/iptools/config/arpd.webservices
[dd-mod-mactelnet]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/mactelnet/config/mactelnet.webservices
[dd-mod-nstx]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/nstx/nstx.webservices
[dd-mod-vnc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/vncrepeater/config/vncrepeater.webservices
[dd-mod-lltd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/lltd/config/lltd.webservices
[dd-mod-ses]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/ses/config/ses.webservices
[dd-freeradius]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/FreeRadius.asp
[dd-pppoesrv]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/PPPoE_Server.asp
[dd-pptp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/PPTP.asp
[dd-mod-ovpn]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/openvpn/config/openvpn.webvpn
[dd-mod-ovpncl]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/openvpn/config/openvpncl.webvpn
[dd-mod-softether]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/softether/config/softether.webvpn
[dd-mod-usb]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/usb/usb.webusb
[dd-mod-advusb]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/usb/adv_usb.webusb
[dd-mod-samba4]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/samba4/config/samba4.webnas
[dd-mod-ftp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/proftpd/config/ftp.webnas
[dd-mod-minidlna]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/minidlna/config/minidlna.webnas
[dd-mod-nfs]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/nfs-utils/config/nfs.webnas
[dd-mod-rsync]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/rsync/config/rsync.webnas
[dd-mod-transmission]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/transmission/configs/transmission.webnas
[dd-mod-plex]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/plex/configs/plex.webnas
[dd-mod-filesharing]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/filesharing/config/zfilesharing.webnas
[dd-hotspot]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Hotspot.asp
[dd-mod-chilli]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/coova-chilli/config/chillispot.webhotspot
[dd-mod-nodog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/nodogsplash/config/nodog.webhotspot
[dd-mod-wifidog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/wifidog/config/5wifidog.webhotspot
[dd-mod-httpredir]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/http-redirect/http-redirect.webhotspot
[dd-mod-smtpredir]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/smtp-redirect/smtp-redirect.webhotspot
[dd-mod-privoxy]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/privoxy/configs/privoxy.webproxy
[dd-speedchecker]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Speedchecker.asp
[dd-firewall]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Firewall.asp
[dd-mod-notifier]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/conntrack/notifier.websecurity
[dd-vpnpass]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/VPN.asp
[dd-fw-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/networking/generic/firewall.c
[dd-filters]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Filters.asp
[dd-fwdspec]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/ForwardSpec.asp
[dd-fwd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Forward.asp
[dd-fwdip]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/ForwardIP.asp
[dd-trig]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Triggering.asp
[dd-upnp]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/UPnP.asp
[dd-upnp-svc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/services/upnp.c
[dd-ddns-svc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/services/ddns.c
[dd-usteer-svc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/services/usteer.c
[dd-dmz]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/DMZ.asp
[dd-qos]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/QoS.asp
[dd-qos-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/services/networking/generic/qos.c
[dd-p2p]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/P2P.asp
[dd-mod-ctorrent]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/ctorrent/config/ctorrent.p2pwebconfig
[dd-mgmt]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Management.asp
[dd-base]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/opt/etc/config/base.webconfig
[dd-mod-netset]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/networksettings/networksettings.webconfig
[dd-mod-jffs2]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/jffs2/jffs2.webconfig
[dd-mod-lang]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/language/language.webconfig
[dd-mod-style]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/routerstyle/routerstyle.webconfig
[dd-mod-shownf]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/shownf/configs/shownf.webconfig
[dd-mod-cifs]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/samba/config/sambafs.webconfig
[dd-mod-mmc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/mmc/config/mmc.webconfig
[dd-mod-oc]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/overclocking/overclocking.webconfig
[dd-mod-boot]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/bootconfig/bootconfig.webconfig
[dd-alive]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Alive.asp
[dd-mod-sched]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/scheduler/schedulerb.webalive
[dd-mod-wdswd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/wdswatchdog/wdswatchdog.webalive
[dd-mod-proxywd]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/proxywatchdog/proxywatchdog.webalive
[dd-sysctl]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Sysctl.asp
[dd-diag]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Diagnostics.asp
[dd-wol]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Wol.asp
[dd-factory]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Factory_Defaults.asp
[dd-upgrade]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Upgrade.asp
[dd-backup]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/config.asp
[dd-st-router]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Router.asp
[dd-st-inet]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Internet.asp
[dd-st-lan]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Lan.asp
[dd-st-wl]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Wireless.asp
[dd-st-ovpn]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_OpenVPN.asp
[dd-st-bw]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Status_Bandwidth.asp
[dd-bw-c]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/httpd/visuals/bandwidth.c
[dd-syslog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Syslog.asp
[dd-crashlog]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Crashlog.asp
[dd-gpio]: https://github.com/mirror/dd-wrt/blob/4590aabbd4605bcf98d131efc28621f8d6af46e7/src/router/kromo/dd-wrt/Gpio.asp

DD-WRT wiki (not readable; bot wall) and mirrors:

[dd-wiki-webif]: https://wiki.dd-wrt.com/wiki/index.php/Web_interface
[dd-wiki-features]: https://dd-wrt.com/wiki/index.php/Features
[deviwiki]: https://deviwiki.com/wiki/DeviWiki:DD-WRT/Web_Interface
[search-ddwrt-poll]: https://hardforum.com/threads/ddwrt-features.1808695/

LuCI source. 24.10 pinned to `aa4865e8e6472d6ba68e541688065fc2235bbd83`, 25.12 to
`a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2`, master to `50e4585f1064f27edb054f7469d6751e3b5fef1b`.

[luci-repo]: https://github.com/openwrt/luci
[l-base]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-base/root/usr/share/luci/menu.d/luci-base.json
[l-dashboard]: https://github.com/openwrt/luci/blob/50e4585f1064f27edb054f7469d6751e3b5fef1b/modules/luci-mod-dashboard/root/usr/share/luci/menu.d/luci-mod-dashboard.json
[l-status-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-status/root/usr/share/luci/menu.d/luci-mod-status.json
[l-status-include]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-status/htdocs/luci-static/resources/view/status/include
[l-dsl]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-dsl/root/usr/share/luci/menu.d/luci-mod-dsl.json
[l-system-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/root/usr/share/luci/menu.d/luci-mod-system.json
[l-system-master]: https://github.com/openwrt/luci/blob/50e4585f1064f27edb054f7469d6751e3b5fef1b/modules/luci-mod-system/root/usr/share/luci/menu.d/luci-mod-system.json
[l-network-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/root/usr/share/luci/menu.d/luci-mod-network.json
[l-network-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/modules/luci-mod-network/root/usr/share/luci/menu.d/luci-mod-network.json
[l-network-master]: https://github.com/openwrt/luci/blob/50e4585f1064f27edb054f7469d6751e3b5fef1b/modules/luci-mod-network/root/usr/share/luci/menu.d/luci-mod-network.json
[l-v-system]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/system.js
[l-v-flash]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/flash.js
[l-v-mounts]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/mounts.js
[l-v-dropbear]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/dropbear.js
[l-v-uhttpd-sys]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-system/htdocs/luci-static/resources/view/system/uhttpd.js
[l-v-interfaces]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/interfaces.js
[l-tools-network]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/tools/network.js
[l-v-wireless]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/wireless.js
[l-v-switch]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/switch.js
[l-v-routes]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/routes.js
[l-v-dhcp-2410]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/dhcp.js
[l-v-dhcp-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/modules/luci-mod-network/htdocs/luci-static/resources/view/network/dhcp.js
[l-v-dns-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/modules/luci-mod-network/htdocs/luci-static/resources/view/network/dns.js
[l-v-diag]: https://github.com/openwrt/luci/blob/aa4865e8e6472d6ba68e541688065fc2235bbd83/modules/luci-mod-network/htdocs/luci-static/resources/view/network/diagnostics.js
[l-protocols-2410]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/protocols
[l-wg]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/protocols/luci-proto-wireguard
[l-collections]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/collections
[l-tree-2410]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications
[l-tree-master]: https://github.com/openwrt/luci/tree/50e4585f1064f27edb054f7469d6751e3b5fef1b/applications
[l-menus-2410]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications
[l-fw-views]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-firewall/htdocs/luci-static/resources/view/firewall
[a-firewall]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-firewall
[a-sqm]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-sqm
[a-mwan3]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-mwan3
[a-adblock]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-adblock
[a-adblock-fast]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-adblock-fast
[a-banip]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-banip
[a-openvpn]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-openvpn
[a-ddns]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-ddns
[a-upnp]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-upnp
[a-statistics]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-statistics
[a-nlbwmon]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-nlbwmon
[a-acme]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-acme
[a-acme-2512]: https://github.com/openwrt/luci/blob/a3a5e96149f527eebdb40e7ef50d7f78ce27e2f2/applications/luci-app-acme/root/usr/share/luci/menu.d/luci-app-acme.json
[a-uhttpd]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-uhttpd
[a-asu]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-attendedsysupgrade
[a-watchcat]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-watchcat
[a-pbr]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-pbr
[a-package-manager]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-package-manager
[a-wol]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-wol
[a-samba4]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-samba4
[a-ksmbd]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-ksmbd
[a-travelmate]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-travelmate
[a-usteer]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-usteer
[a-dawn]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-dawn
[a-vnstat2]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-vnstat2
[a-https-dns-proxy]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-https-dns-proxy
[a-wifischedule]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-wifischedule
[a-ttyd]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-ttyd
[a-qos]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-qos
[a-hd-idle]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-hd-idle
[a-commands]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-commands
[a-bcp38]: https://github.com/openwrt/luci/tree/aa4865e8e6472d6ba68e541688065fc2235bbd83/applications/luci-app-bcp38

OpenWrt build system:

[ow-fw4]: https://github.com/openwrt/openwrt/blob/openwrt-24.10/package/network/config/firewall4/Makefile
[ow-config-2410]: https://github.com/openwrt/openwrt/blob/openwrt-24.10/config/Config-build.in
[ow-config-2512]: https://github.com/openwrt/openwrt/blob/openwrt-25.12/config/Config-build.in

openwrt.org pages surfaced by search (content not fetched; bot wall):

[ow-luci-essentials]: https://openwrt.org/docs/guide-user/luci/luci.essentials
[ow-managing-packages]: https://openwrt.org/docs/guide-user/additional-software/managing_packages
[ow-25-12-5]: https://openwrt.org/releases/25.12/notes-25.12.5

Usage evidence:

[asu-api]: https://sysupgrade.openwrt.org/api/v1/top-packages?n=100
[asu-stats]: https://sysupgrade.openwrt.org/stats
[asu-code]: https://github.com/openwrt/asu/blob/de08b1dd64e4ed9ebc8413cd67e9459892708213/asu/routers/stats.py
[ow-pop-thread]: https://forum.openwrt.org/t/popularity-package-results/108208
[ow-rfc]: https://lists.openwrt.org/pipermail/openwrt-devel/2026-June/044908.html
[ibm-86]: https://www.ibm.com/think/insights/router-reality-check-86-percent-default-passwords-have-never-been-changed
[bg-research]: https://broadband.co.uk/broadband/help/router-security-research
[bg-2022]: https://broadband.co.uk/blog/20220106-router-security-survey-2022
[9to5]: https://9to5google.com/2020/08/10/google-home-wifi-settings/
[google-reservation]: https://support.google.com/googlehome/answer/6274660?hl=en
[chetty]: https://www.microsoft.com/en-us/research/?p=158773
