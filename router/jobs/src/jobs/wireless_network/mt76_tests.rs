//! The hostapd way against an mt76 router, the Xiaomi Redmi AX6S: a 2.4 GHz
//! radio without HE (phy0, the SoC's) and a 5 GHz radio with HE and 160 MHz
//! (phy1, the MT7915E), OpenWrt 25.12 with `wpad`.
//!
//! **Every answer here is synthesized, none was recorded** on the unit: they
//! are in `fixtures/mt76/` (see its README for what was assumed and where
//! the real unit may differ), written from mt76's behaviour, `iw`'s format
//! and the kernel's regulatory database. The tests say what each ticket of
//! `docs/comparison/openwrt-ax6s.md` asks (AX6S-2 to AX6S-6, AX6S-12 and
//! AX6S-13) and fail when the code stops doing it.

use super::hostapd::WAY;
use crate::programs::hostapd as cli;
use crate::programs::iw;
use crate::simulated::test_board::Board;
use wick_core::{Answer, Command, Look, Proposal};

fn mt76(name: &str) -> String {
    let path = format!("{}/fixtures/mt76/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("fixture {path}: {e}"))
}

/// wick's own file for the 5 GHz radio, as an earlier plan wrote it (the
/// recorded board's template, moved to the mt76 radio, OpenWrt's bridge and
/// channel 36 at 80 MHz).
fn main_file() -> String {
    crate::programs::fixture("hostapd-wlp3s0.conf")
        .replace("interface=wlp3s0", "interface=phy1-ap0")
        .replace("br-wick", "br-lan")
        .replace("channel=149", "channel=36")
        .replace("seg0_idx=155", "seg0_idx=42")
}

/// The AX6S as `iw`, hostapd and the kernel would answer (synthesized).
fn ax6s(build: &str) -> Board {
    Board::recorded()
        .answer(iw::devices(), mt76("iw-dev.txt"))
        .answer(iw::radios(), mt76("iw-phy.txt"))
        .answer(iw::regulatory(), mt76("iw-reg-us.txt"))
        .answer(iw::channel_load("phy1-ap0"), mt76("iw-phy1-ap0-survey-dump.txt"))
        .answer(cli::version(), mt76("hostapd-cli-v.txt"))
        .answer(cli::daemon_version(), mt76("hostapd-v.txt"))
        .answer(cli::build(), mt76(build))
        .file("/etc/hostapd/phy1-ap0.conf", main_file())
}

fn adopted(board: Board) -> crate::concept::Concept {
    board.adopted(super::concept())
}

fn propose(concept: &crate::concept::Concept, typed: &[(&str, &str)]) -> Proposal {
    let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    concept.propose(&typed)
}

fn written(proposal: &Proposal, path: &str) -> String {
    proposal
        .plan()
        .steps
        .iter()
        .flat_map(|s| &s.commands)
        .find_map(|c| match c {
            Command::WriteFile { path: p, content, .. } if p == path => Some(content.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn says(proposal: &Proposal) -> Vec<String> {
    proposal.problems().iter().map(|p| p.says.clone()).collect()
}

fn shown(proposal: &Proposal) -> Vec<String> {
    proposal.plan().steps.iter().flat_map(|s| s.commands.iter().map(Command::shown)).collect()
}

// ------------------------------------------------------------- what iw says

#[test]
fn the_two_radios_read_apart_the_2_4_ghz_one_has_no_he_the_5_ghz_one_has_he_and_160() {
    let radios = iw::parse_radios(&mt76("iw-phy.txt"));
    let phy0 = radios.iter().find(|r| r.phy == "phy0").unwrap_or_else(|| panic!("phy0"));
    let phy1 = radios.iter().find(|r| r.phy == "phy1").unwrap_or_else(|| panic!("phy1"));
    assert!(phy0.abilities(false).is_some_and(|a| a.he_access_point.is_none() && a.vht.is_none() && a.ht.is_some()), "2.4 GHz: HT only");
    assert!(phy0.abilities(true).is_none(), "phy0 has no 5 GHz band");
    let five = phy1.abilities(true).unwrap_or_else(|| panic!("phy1 lists 5 GHz"));
    assert!(five.he_access_point.is_some_and(|he| he.su_beamformer && he.su_beamformee), "5 GHz: HE as an access point");
    assert!(phy1.abilities(false).is_none());
    assert_eq!(five.widths_mhz(), [20, 40, 80, 160], "iw phy says 160 (VHT supported channel width set)");
    assert_eq!(phy0.abilities(false).map(iw::BandAbilities::widths_mhz), Some(vec![20, 40]));
    let hardware = iw::parse_radio_hardware(&mt76("iw-phy.txt"));
    assert_eq!(hardware.iter().find(|r| r.phy == "phy1").map(|r| r.access_point_he_widths.clone()), Some(vec![vec![40, 80, 160]]));
    assert_eq!(hardware.iter().find(|r| r.phy == "phy0").map(|r| r.access_point_he_widths.clone()), Some(vec![Vec::<u32>::new()]));
    assert_eq!(phy1.most_access_points, Some(16));
    assert_eq!(phy0.most_access_points, Some(8));
}

#[test]
fn mt76_lists_radar_by_channel_with_its_wait_and_the_widths_it_can_listen_at() {
    let phy1 = iw::parse_radios(&mt76("iw-phy.txt")).into_iter().find(|r| r.phy == "phy1").unwrap_or_else(|| panic!("phy1"));
    assert_eq!(phy1.radar_widths_mhz, [20, 40, 80, 160]);
    let rule = |n: u32| phy1.channel(n, true).copied().unwrap_or_else(|| panic!("listed"));
    assert!(!rule(36).radar && rule(36).radar_wait_ms.is_none());
    assert!(rule(52).radar && rule(100).radar && rule(144).radar && !rule(149).radar);
    assert_eq!(rule(100).radar_wait_ms, Some(60_000), "DFS CAC time: 60000 ms under the channel");
    assert_eq!(rule(149).most_power_mbm, Some(3000));
    let phy0 = iw::parse_radios(&mt76("iw-phy.txt")).into_iter().find(|r| r.phy == "phy0").unwrap_or_else(|| panic!("phy0"));
    assert!(phy0.radar_widths_mhz.is_empty(), "2.4 GHz has no radar");
    assert!(phy0.channel(12, false).is_some_and(|c| c.disabled), "US: channels 12 and 13 are disabled");
}

#[test]
fn before_the_country_is_set_every_5_ghz_channel_is_no_initiating_radiation() {
    let world = iw::parse_radios(&mt76("iw-phy-world.txt")).into_iter().find(|r| r.phy == "phy1").unwrap_or_else(|| panic!("phy1"));
    assert!(world.channel(36, true).is_some_and(|c| c.no_ir), "world rules: nothing may start a network");
    assert!(world.channel(149, true).is_some_and(|c| c.no_ir));
    let us = iw::parse_radios(&mt76("iw-phy.txt")).into_iter().find(|r| r.phy == "phy1").unwrap_or_else(|| panic!("phy1"));
    assert!(us.channel(36, true).is_some_and(|c| !c.no_ir));
    let reg = |text: String| iw::parse_regulatory(&text).into_iter().map(|r| (r.country, r.radar_rules)).collect::<Vec<_>>();
    assert_eq!(reg(mt76("iw-reg-world.txt")), [("00".to_string(), None)]);
    assert_eq!(reg(mt76("iw-reg-us.txt")), [("US".to_string(), Some("DFS-FCC".to_string()))]);
}

#[test]
fn mt76_counts_noise_only_where_it_is_and_the_channel_ranking_reads_what_it_has() {
    let loads = iw::parse_channel_load(&mt76("iw-phy1-ap0-survey-dump.txt"));
    assert_eq!(loads.len(), 25);
    assert_eq!(loads.iter().filter(|l| l.noise_dbm.is_some()).count(), 1, "noise on the channel in use only");
    assert!(loads.iter().all(|l| l.busy_per_mille().is_some()), "the times are counted everywhere");
    let board = ax6s("hostapd-build-full.txt").answer(iw::channel_load("phy1-ap0"), mt76("iw-phy1-ap0-survey-dump.txt"));
    let page = adopted(board).page().labels().join("\n");
    assert!(page.contains("phy1-ap0"), "the page reads the radio: {page}");
}

// ------------------------------------------------- AX6S-12, AX6S-13: hostapd

#[test]
fn the_version_of_an_openwrt_snapshot_is_read_whatever_follows_its_numbers() {
    let v = |text: &str| cli::parse_version(text).map(|v| v.to_string());
    assert_eq!(v(&mt76("hostapd-cli-v.txt")).as_deref(), Some("2.12"));
    assert_eq!(v(&mt76("hostapd-v.txt")).as_deref(), Some("2.12"), "the daemon's own line reads too");
    for (line, version) in [
        ("hostapd_cli v2.12-devel-2025.08.26~ca266cc2\n", "2.12"),
        ("hostapd_cli v2.11-devel-hostap_2_10-2793-g0a1b2c3\n", "2.11"),
        ("hostapd_cli v2.11\r\nCopyright (c) 2004-2024\n", "2.11"),
        ("hostapd_cli v2.10-rc1\n", "2.10"),
        ("  hostapd v2.10.1\n", "2.10"),
    ] {
        assert_eq!(v(line).as_deref(), Some(version), "{line:?}");
    }
    assert_eq!(v("hostapd_cli: not found\n"), None);
    assert_eq!(v("usage: hostapd_cli\n"), None);
}

#[test]
fn without_hostapd_cli_the_page_says_where_it_comes_from_and_the_version_comes_from_the_daemon() {
    let board = ax6s("hostapd-build-full.txt").answer_with(cli::version(), Answer::Failed("sh: hostapd_cli: not found".into()));
    let concept = adopted(board);
    let page = concept.page().labels().join("\n");
    assert!(page.contains("hostapd_cli is not installed") && page.contains("hostapd-utils"), "{page}");
    assert!(
        page.contains("Read from: iw, because hostapd's control interface could not be asked"),
        "the reads fall back to iw, and say so"
    );
    assert!(!page.contains("version could not be read"), "hostapd -v still gave 2.12: {page}");
    assert!(propose(&concept, &[("channel", "40")]).is_ready(), "WPA3 is still offered: the version is known");
    let neither = adopted(
        ax6s("hostapd-build-full.txt")
            .answer_with(cli::version(), Answer::Failed("sh: hostapd_cli: not found".into()))
            .answer_with(cli::daemon_version(), Answer::Failed("sh: hostapd: not found".into())),
    );
    let page = neither.page().labels().join("\n");
    assert!(page.contains("hostapd's version could not be read either"), "{page}");
}

// --------------------------------------------------------- AX6S-3: 160 MHz

#[test]
fn a_160_mhz_network_on_the_5_ghz_radio_is_written_for_hostapd() {
    let concept = adopted(ax6s("hostapd-build-full.txt"));
    let proposal = propose(&concept, &[("channel", "36"), ("width", "160")]);
    assert!(proposal.is_ready(), "{:?}", says(&proposal));
    let file = written(&proposal, "/etc/hostapd/phy1-ap0.conf");
    for line in [
        "interface=phy1-ap0\n",
        "bridge=br-lan\n",
        "hw_mode=a\n",
        "channel=36\n",
        "ht_capab=[HT40+]",
        "vht_oper_chwidth=2\n",
        "vht_oper_centr_freq_seg0_idx=50\n",
        "he_oper_chwidth=2\n",
        "he_oper_centr_freq_seg0_idx=50\n",
        "ieee80211h=1\n",
    ] {
        assert!(file.contains(line), "{line:?} in {file}");
    }
    let capab = file.lines().find(|l| l.starts_with("vht_capab=")).unwrap_or_default();
    assert!(capab.contains("[VHT160]") && capab.contains("[SHORT-GI-160]"), "the radio's own 160 bits, written: {capab}");
    let eighty = written(&propose(&concept, &[("channel", "44"), ("width", "80")]), "/etc/hostapd/phy1-ap0.conf");
    assert!(!eighty.contains("VHT160") && eighty.contains("vht_oper_chwidth=1\n"), "an 80 MHz file is as before");
    let second = written(&propose(&concept, &[("channel", "100"), ("width", "160")]), "/etc/hostapd/phy1-ap0.conf");
    assert!(second.contains("vht_oper_centr_freq_seg0_idx=114\n") && second.contains("he_oper_centr_freq_seg0_idx=114\n"), "{second}");
    assert!(second.contains("ieee80211h=1\n"), "channels 100 to 128 are radar channels: hostapd listens first");
}

#[test]
fn one_hundred_sixty_mhz_is_refused_where_the_radio_does_not_list_it_or_the_channel_has_no_block() {
    let concept = adopted(ax6s("hostapd-build-full.txt"));
    let off_block = propose(&concept, &[("channel", "149"), ("width", "160")]);
    assert!(says(&off_block).iter().any(|s| s.contains("in no 160 MHz block")), "{:?}", says(&off_block));
    assert!(says(&propose(&concept, &[("channel", "165"), ("width", "160")])).iter().any(|s| s.contains("only be 20 MHz")));
    let auto = propose(&concept, &[("channel", "auto"), ("width", "160")]);
    assert!(says(&auto).iter().any(|s| s.contains("160 MHz needs a channel you pick yourself")), "{:?}", says(&auto));
    let no_160 = mt76("iw-phy.txt").replace("VHT Capabilities (0x038019f6)", "VHT Capabilities (0x038019f2)");
    let narrow = adopted(ax6s("hostapd-build-full.txt").answer(iw::radios(), no_160));
    let refused = propose(&narrow, &[("channel", "36"), ("width", "160")]);
    assert!(says(&refused).iter().any(|s| s.contains("does not list 160 MHz")), "{:?}", says(&refused));
    assert!(propose(&narrow, &[("channel", "36"), ("width", "80")]).is_ready(), "80 MHz is still offered");
    let on_2_4 = propose(&concept, &[("band", "2.4"), ("channel", "6"), ("width", "160")]);
    assert!(says(&on_2_4).iter().any(|s| s.contains("160 MHz only exists on 5 GHz")));
}

#[test]
fn a_160_mhz_block_with_radar_needs_a_radio_that_listens_for_radar_at_160() {
    let no_160_radar = mt76("iw-phy.txt").replace("80 MHz, 160 MHz }", "80 MHz }");
    let concept = adopted(ax6s("hostapd-build-full.txt").answer(iw::radios(), no_160_radar));
    let refused = propose(&concept, &[("channel", "36"), ("width", "160")]);
    assert!(says(&refused).iter().any(|s| s.contains("cannot listen for radar as an access point at 160 MHz")), "{:?}", says(&refused));
}

// ------------------------------------------------------- AX6S-2: two radios

#[test]
fn a_radio_without_the_band_is_refused_and_an_unreadable_iw_phy_is_never_a_template() {
    let concept = adopted(ax6s("hostapd-build-full.txt"));
    let wrong_band = propose(&concept, &[("band", "2.4"), ("channel", "6"), ("width", "20")]);
    assert!(says(&wrong_band).iter().any(|s| s.contains("lists no 2.4 GHz band")), "{:?}", says(&wrong_band));
    let unread = adopted(ax6s("hostapd-build-full.txt").answer_with(iw::radios(), Answer::Failed("iw: not found".into())));
    let refused = propose(&unread, &[("channel", "40")]);
    assert!(says(&refused).iter().any(|s| s.contains("abilities (iw phy) could not be read")), "{:?}", says(&refused));
    assert!(refused.plan().is_empty());
}

#[test]
fn the_same_network_goes_on_the_other_radio_with_that_radios_own_lines() {
    let concept = adopted(ax6s("hostapd-build-full.txt"));
    let proposal = propose(&concept, &[("also_other_radio", "on")]);
    assert!(proposal.is_ready(), "{:?}", says(&proposal));
    let five = written(&proposal, "/etc/hostapd/phy1-ap0.conf");
    assert!(five.is_empty(), "the 5 GHz file is as it was: nothing to write");
    let two = written(&proposal, "/etc/hostapd/phy0-ap0.conf");
    for line in ["interface=phy0-ap0\n", "bridge=br-lan\n", "hw_mode=g\n", "channel=1\n", "ieee80211n=1\n", "ssid=Wick\n"] {
        assert!(two.contains(line), "{line:?} in {two}");
    }
    for never in ["ieee80211ax", "ieee80211ac", "vht_", "he_", "ieee80211h", "VHT160"] {
        assert!(!two.contains(never), "the 2.4 GHz radio has no {never}: {two}");
    }
    assert!(!two.contains("[HT40"), "20 MHz on channel 1");
    assert!(shown(&proposal).iter().any(|c| c == "systemctl restart hostapd@phy0-ap0.service"), "{:?}", shown(&proposal));
    assert!(!shown(&proposal).iter().any(|c| c.contains("phy1-ap0")), "the 5 GHz access point is not restarted: {:?}", shown(&proposal));
    assert!(two.contains("wpa_passphrase=example-passphrase\n"), "its password is the network's");
    let step = &proposal.plan().steps[0];
    assert!(step.notice.as_deref().is_some_and(|n| n.contains("2.4 GHz") && n.contains("channel 1 at 20 MHz")), "{:?}", step.notice);
    assert_eq!(step.impact(), wick_core::Impact::High);
}

#[test]
fn the_other_radios_channel_is_checked_against_that_radios_rules() {
    // A file wick wrote for the 2.4 GHz radio on channel 13, which the US
    // rules disable: the second network is adopted from it and refused.
    let second = main_file()
        .replace("interface=phy1-ap0", "interface=phy0-ap0")
        .replace("hw_mode=a", "hw_mode=g")
        .replace("channel=36", "channel=13")
        .replace("vht_oper_chwidth=1", "vht_oper_chwidth=0");
    let concept = adopted(ax6s("hostapd-build-full.txt").file("/etc/hostapd/phy0-ap0.conf", second));
    let refused = propose(&concept, &[("name", "Wick home")]);
    let reasons = says(&refused);
    assert!(
        reasons.iter().any(|s| s.contains("The other radio (phy0-ap0, 2.4 GHz): Channel 13 is not allowed under US's rules")),
        "{reasons:?}"
    );
    assert!(refused.plan().is_empty());
}

#[test]
fn a_machine_with_one_radio_cannot_put_the_network_on_another() {
    let one = Board::recorded().adopted(super::concept());
    let proposal = propose(&one, &[("also_other_radio", "on")]);
    assert!(says(&proposal).iter().any(|s| s.contains("no other radio that is an access point")), "{:?}", says(&proposal));
}

#[test]
fn switching_the_wifi_off_stops_both_radios() {
    let concept = adopted(ax6s("hostapd-build-full.txt"));
    let on = propose(&concept, &[("also_other_radio", "on")]);
    assert!(on.is_ready());
    let both = adopted(ax6s("hostapd-build-full.txt").file("/etc/hostapd/phy0-ap0.conf", written(&on, "/etc/hostapd/phy0-ap0.conf")));
    assert!(propose(&both, &[("on", "on")]).plan().is_empty(), "the second network is adopted from its file: nothing to do");
    let off = propose(&both, &[("on", "off")]);
    assert_eq!(shown(&off), ["systemctl stop hostapd@phy1-ap0.service", "systemctl stop hostapd@phy0-ap0.service"]);
}

// ----------------------------------------------- AX6S-4: what the build runs

#[test]
fn a_build_without_802_11v_leaves_its_line_out_and_says_so() {
    let basic = adopted(ax6s("hostapd-build-basic.txt"));
    let proposal = propose(&basic, &[("transition_help", "on"), ("neighbour_report", "on")]);
    assert!(proposal.is_ready(), "{:?}", says(&proposal));
    let file = written(&proposal, "/etc/hostapd/phy1-ap0.conf");
    assert!(!file.contains("bss_transition"), "hostapd would stop on it: {file}");
    assert!(file.contains("rrm_neighbor_report=1\n"), "802.11k is in every build");
    let full = adopted(ax6s("hostapd-build-full.txt"));
    assert!(written(&propose(&full, &[("transition_help", "on")]), "/etc/hostapd/phy1-ap0.conf").contains("bss_transition=1\n"));
}

#[test]
fn the_page_warns_when_a_saved_setting_asks_for_what_the_build_cannot_run() {
    let file = main_file() + "bss_transition=1\n";
    let basic = adopted(ax6s("hostapd-build-basic.txt").file("/etc/hostapd/phy1-ap0.conf", file));
    let page = basic.page().labels().join("\n");
    assert!(page.contains("built without 802.11v (bss_transition)") && page.contains("wpad-mbedtls"), "{page}");
    let full = adopted(ax6s("hostapd-build-full.txt").file("/etc/hostapd/phy1-ap0.conf", main_file() + "bss_transition=1\n"));
    assert!(!full.page().labels().join("\n").contains("built without"));
}

#[test]
fn enterprise_is_refused_with_a_reason_on_a_build_without_the_radius_client() {
    let enterprise = [("security", "enterprise"), ("radius_server", "192.168.1.5"), ("radius_secret", "a-long-shared-secret-0123456789")];
    let basic = propose(&adopted(ax6s("hostapd-build-basic.txt")), &enterprise);
    let reasons = says(&basic);
    assert!(
        reasons
            .iter()
            .any(|s| s.contains("without the RADIUS client (auth_server_addr)") && s.contains("wpad-mbedtls") && s.contains("go down")),
        "{reasons:?}"
    );
    assert!(basic.plan().is_empty(), "nothing is written for a refused plan");
    let full = propose(&adopted(ax6s("hostapd-build-full.txt")), &enterprise);
    assert!(full.is_ready(), "{:?}", says(&full));
    assert!(written(&full, "/etc/hostapd/phy1-ap0.conf").contains("auth_server_addr=192.168.1.5\n"));
}

#[test]
fn a_build_that_cannot_be_read_writes_the_lines_it_always_wrote_and_says_it_could_not_tell() {
    let unread = adopted(
        ax6s("hostapd-build-full.txt")
            .answer_with(cli::build(), Answer::Failed("grep: /usr/sbin/hostapd: No such file or directory".into())),
    );
    let page = unread.page().labels().join("\n");
    assert!(page.contains("could not be read (grep of /usr/sbin/hostapd)"), "{page}");
    assert!(written(&propose(&unread, &[("transition_help", "on")]), "/etc/hostapd/phy1-ap0.conf").contains("bss_transition=1\n"));
}

#[test]
fn the_build_probe_reads_keys_the_binary_holds_and_nothing_else() {
    let basic = cli::Build::parse(&mt76("hostapd-build-basic.txt"));
    assert!(basic.has_wpa3() && basic.has_fast_roaming() && !basic.has_roaming_help() && !basic.has_enterprise());
    let full = cli::Build::parse(&mt76("hostapd-build-full.txt"));
    assert!(full.has_wpa3() && full.has_fast_roaming() && full.has_roaming_help() && full.has_enterprise());
    assert!(!cli::Build::parse("bss_transition_mgmt\nthe bss_transition key\n").has_roaming_help(), "whole lines only");
    assert!(WAY.reads.contains(&cli::READ_BUILD) && WAY.reads.contains(&cli::READ_DAEMON_VERSION));
    assert!(cli::missing("sh: hostapd_cli: not found") && cli::missing("No such file or directory") && !cli::missing("permission denied"));
}

// ------------------------------------------------- AX6S-5: country goes first

#[test]
fn the_country_is_set_on_the_radio_before_hostapd_reads_its_channel_rules() {
    let world =
        ax6s("hostapd-build-full.txt").answer(iw::radios(), mt76("iw-phy-world.txt")).answer(iw::regulatory(), mt76("iw-reg-world.txt"));
    let concept = adopted(world);
    let page = concept.page().labels().join("\n");
    assert!(page.contains("the radio follows 00"), "the page says which rules the list is for: {page}");
    let same = propose(&concept, &[("name", "Wick")]);
    assert!(same.is_ready(), "{:?}", says(&same));
    let steps = &same.plan().steps;
    assert_eq!(steps.len(), 1, "the file is as it was: only the country, and the restart that reads it");
    assert_eq!(shown(&same), ["iw reg set US", "systemctl restart hostapd@phy1-ap0.service"]);
    assert_eq!(
        steps[0].undo.iter().map(Command::shown).collect::<Vec<_>>(),
        ["iw reg set 00", "systemctl restart hostapd@phy1-ap0.service"]
    );
    assert_eq!(steps[0].impact(), wick_core::Impact::High);
    let channel = propose(&concept, &[("channel", "40")]);
    assert!(
        says(&channel).iter().any(|s| s.contains("follows 00's rules") && s.contains("Apply the country on its own first")),
        "{:?}",
        says(&channel)
    );
    assert!(channel.plan().is_empty());
    let moved = propose(&concept, &[("country", "de")]);
    assert!(moved.is_ready(), "{:?}", says(&moved));
    let order = shown(&moved);
    let reg = order.iter().position(|c| c == "iw reg set DE").unwrap_or_else(|| panic!("country step"));
    let write = order.iter().position(|c| c.starts_with("write /etc/hostapd/phy1-ap0.conf")).unwrap_or_else(|| panic!("file"));
    let restart = order.iter().position(|c| c == "systemctl restart hostapd@phy1-ap0.service").unwrap_or_else(|| panic!("restart"));
    assert!(reg < write && write < restart, "{order:?}");
}

#[test]
fn once_the_radio_follows_the_country_there_is_no_country_step() {
    let concept = adopted(ax6s("hostapd-build-full.txt"));
    assert!(propose(&concept, &[("name", "Wick")]).plan().is_empty(), "US is followed: nothing to do");
    let channel = propose(&concept, &[("channel", "40")]);
    assert!(channel.is_ready() && !shown(&channel).iter().any(|c| c.starts_with("iw reg set")), "{:?}", shown(&channel));
}

#[test]
fn a_radio_that_keeps_its_own_country_gets_no_iw_reg_set() {
    // The recorded Raspberry Pi's radio is self-managed: it ignores `iw reg set`.
    let board = adopted(Board::recorded());
    let plan = propose(&board, &[("country", "de")]);
    assert!(!shown(&plan).iter().any(|c| c.starts_with("iw reg set")), "{:?}", shown(&plan));
}

// ------------------------------------------ AX6S-8: the home bridge is br-lan

#[test]
fn a_fresh_adoption_takes_the_bridge_the_machine_has_not_a_name_of_wicks() {
    // The recorded board's bridge, named as netifd names it (synthesized).
    let board = |bridge: &'static str| {
        let board = ax6s("hostapd-build-full.txt").changing(crate::programs::ip::addresses(), move |text| text.replace("br-wick", bridge));
        adopted(board.answer_with(Look::file("/etc/hostapd/phy1-ap0.conf"), Answer::NoSuchFile))
    };
    // No file of wick's yet (the board's file is said missing): adopted from the radio.
    let settings = board("br-lan").settings();
    assert!(settings.contains("\"bridge\": \"br-lan\""), "OpenWrt's bridge, from the machine: {settings}");
    assert!(board("br-wick").settings().contains("\"bridge\": \"br-wick\""), "wick's own where the machine has it");
}
