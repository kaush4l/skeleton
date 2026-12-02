//! The showcase board walked through with real jobs: what one job's kept
//! plan leaves on the simulated machine, the next job reads (round-4 UI-4,
//! round-5 UI-21). Here, not in `simulated.rs`, so the adapter names no job
//! (ARCH-4).

use wick_core::{Allow, Answer, Command, WayAbout};

use super::test_board::Board;
use super::Simulated;
use crate::machine::Machine;

/// A way that reads and writes what these tests ask, when a plan has none.
const TEST: WayAbout = WayAbout {
    job: "test",
    id: "test",
    title: "test",
    trade_off: "",
    needs: &[],
    source: "",
    reads: &[Allow::Program { program: "iw", args: &["dev"] }, Allow::Program { program: "ip", args: &["-j", "…"] }],
    changes: &[],
};

/// BB2-04: from outside, a door's field must lead to the check that
/// decides it. On the recorded board the home network is in
/// NetworkManager's shared mode, whose own table turns away every new
/// connection into it, so no door can open there (on the real board
/// too); the showcase's fixed address gets the door past "not a fixed
/// address" to that honest reason. The rule itself is drawn in
/// door_forwarding's own tests, on a board out of shared mode.
#[test]
fn on_the_showcase_a_door_to_the_printer_reaches_the_shared_mode_check() {
    let board = Board::on(Simulated::showcase());
    let doors = board.adopted(crate::jobs::door_forwarding::concept());
    let proposal = doors.propose(&[("doors".to_string(), "printer tcp 9100 10.77.0.150".to_string())]);
    let says: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
    assert!(says.iter().all(|s| !s.contains("not a fixed address")), "{says:?}");
    assert!(says.iter().any(|s| s.contains("shared mode")), "{says:?}");
}

/// Propose, apply on this board, keep: the concept then holds the new
/// settings and looks again, as wickd does after Keep.
fn kept(board: &Board, concept: crate::concept::Concept, typed: &[(&str, &str)]) -> crate::concept::Concept {
    let mut concept = board.adopted(concept);
    let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let proposal = concept.propose(&typed);
    assert!(proposal.is_ready(), "{:?}", proposal.problems());
    let way = proposal.way().copied().or(concept.way()).unwrap_or(TEST);
    let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
    crate::applier::apply(board, &journal, &pending, "p-test", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
    assert!(concept.load(proposal.settings()).is_ok());
    board.look_again(&mut concept);
    concept
}

fn page_words(concept: &crate::concept::Concept) -> String {
    concept.page().labels().join(" | ")
}

/// UI-4 (a): a kept gatekeeper runs on the showcase, so its page does
/// not say the table was changed by hand, and wickd's guard check (the
/// one that lets high-impact plans apply) sees it running.
#[test]
fn a_kept_gatekeeper_runs_on_the_showcase_and_nobody_changed_it_by_hand() {
    let board = Board::on(Simulated::showcase());
    let gatekeeper = kept(&board, crate::jobs::gatekeeper::concept(), &[("on", "on")]);
    let words = page_words(&gatekeeper);
    assert!(!words.contains("changed by hand") && !words.contains("not loaded"), "{words}");
    let way = gatekeeper.way().unwrap_or(TEST);
    let Answer::Text(text) = board.look(&way, &crate::programs::nft::ruleset()) else { panic!("no ruleset") };
    let ruleset = crate::programs::nft::parse_ruleset(&text).unwrap_or_default();
    assert!(crate::firewall::guards_inbound(&ruleset), "the guard's drop policies run");
    assert!(ruleset.has_table("ip", "nm-shared-br-wick"), "the recorded tables stay");
}

/// UI-4 (b): once the address pool lends with its own dnsmasq and
/// address sharing shares with wick's table, the home network's two
/// steps are done and it may leave shared mode.
#[test]
fn on_the_showcase_the_home_networks_shared_mode_steps_can_be_done() {
    let board = Board::on(Simulated::showcase());
    let pool = [("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "7200")];
    kept(&board, crate::jobs::address_pool::concept(), &pool);
    let sharing = kept(&board, crate::jobs::address_sharing::concept(), &[("way", "wick-table"), ("share", "on"), ("networks", "br-wick")]);
    assert!(!page_words(&sharing).contains("changed by hand"), "{}", page_words(&sharing));
    let home = board.adopted(crate::jobs::home_network::concept());
    let words = page_words(&home);
    assert_eq!(words.matches("| done |").count(), 2, "steps 1 and 2 are done: {words}");
    assert!(words.contains("Steps 1 and 2 run: it can be planned now"), "{words}");
    let routed = home.propose(&[("way".to_string(), "nm-routed".to_string())]);
    let says: Vec<&str> = routed.problems().iter().map(|p| p.says.as_str()).collect();
    assert!(says.iter().all(|s| !s.contains("Step 1 first") && !s.contains("Step 2 first")), "{says:?}");
}

/// UI-4 (c): with wickd's settings folder given, `/etc/wick` is that
/// folder, so the backup job finds the job files there.
#[test]
fn with_a_settings_folder_backup_finds_the_job_files_and_makes_a_plan() {
    let folder = std::env::temp_dir().join(format!("wick-simulated-settings-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&folder);
    let _ = std::fs::write(folder.join("system.json"), "{}\n");
    let board = Board::on(Simulated::showcase().with_settings(&folder));
    let backup = board.adopted(crate::jobs::backup::concept());
    let typed = [("task", "save"), ("name", "first"), ("passphrase", "a long enough passphrase for a test")];
    let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let proposal = backup.propose(&typed);
    let says: Vec<&str> = proposal.problems().iter().map(|p| p.says.as_str()).collect();
    assert!(says.iter().all(|s| !s.contains("No job settings files")), "{says:?}");
    let files = backup.metrics().into_iter().find(|m| m.id == "settings_files").map(|m| format!("{:?}", m.reading));
    let _ = std::fs::remove_dir_all(&folder);
    assert!(files.is_some_and(|f| f.contains('1')), "one job file found");
}

/// LN-6: `modinfo` was not recorded, so traffic shaping could not
/// tell whether the kernel has its queues; the showcase answers for
/// the modules a stock Ubuntu 24.04 kernel ships, and a plan is made.
#[test]
fn on_the_showcase_traffic_shaping_can_be_planned() {
    let board = Board::on(Simulated::showcase());
    let shaping = board.adopted(crate::jobs::traffic_shaping::concept());
    let proposal = shaping.propose(&[("upload_kbit".to_string(), "20000".to_string())]);
    assert!(proposal.is_ready() && !proposal.plan().is_empty(), "{:?}", proposal.problems());
    assert!(!page_words(&shaping).contains("could not tell"), "{}", page_words(&shaping));
}

#[test]
fn on_the_showcase_diagnostics_shows_the_tools_answer() {
    let board = Board::on(Simulated::showcase());
    let mut tools = crate::jobs::diagnostics::concept();
    tools.probe(&|thing| board.has(thing));
    tools.adopt(&mut |way, look| board.look(way, look));
    let proposal = tools.propose(&[("tool".to_string(), "ping".to_string()), ("target".to_string(), "9.9.9.9".to_string())]);
    assert!(proposal.is_ready(), "{:?}", proposal.problems());
    assert!(tools.load(proposal.settings()).is_ok());
    let answers = board.look_again(&mut tools);
    assert!(answers.iter().any(|(look, answer)| look.shown().starts_with("ping -n -c") && matches!(answer, Answer::Text(_))));
    assert!(tools.page().labels().iter().any(|l| l.contains("9.9.9.9")));
}

/// The owner's bug: turning ad block on took two rounds (a plan that only
/// downloaded, then a second check and Apply), and the first round's
/// downloads were undone when its keep window ran out. Now one Apply
/// downloads every chosen list, joins them and writes the hosts file
/// dnsmasq reads; after it, the same settings plan nothing more.
#[test]
fn on_the_showcase_one_apply_blocks_ads() {
    let board = Board::on(Simulated::showcase());
    let shield = kept(&board, crate::jobs::blocklist::concept(), &[("list_stevenblack", "on"), ("list_phishing_army", "on")]);
    let built = board.machine().file(crate::jobs::blocklist::build::HOSTS_FILE).unwrap_or_default();
    assert!(built.contains("ads.example.com"), "{built}");
    let words = page_words(&shield);
    assert!(words.contains("| on |") && !words.contains("not in use yet"), "{words}");
    let again = shield.propose(&typed(&[("list_stevenblack", "on"), ("list_phishing_army", "on")]));
    assert!(again.is_ready() && again.plan().is_empty(), "one Apply did it all: {:?}", again.plan());
}

/// A download that fails is skipped, the journal says why, and the rest
/// are used; when every download fails, nothing is changed.
#[test]
fn on_the_showcase_a_failed_download_is_skipped_and_all_failed_changes_nothing() {
    use crate::jobs::blocklist::{build::HOSTS_FILE, catalogue::PHISHING_ARMY};
    let board = Board::on(Simulated::showcase());
    board.machine().fail_when(PHISHING_ARMY.url);
    let concept = board.adopted(crate::jobs::blocklist::concept());
    let proposal = concept.propose(&typed(&[("list_stevenblack", "on"), ("list_phishing_army", "on")]));
    assert!(proposal.is_ready(), "{:?}", proposal.problems());
    let way = proposal.way().copied().unwrap_or(TEST);
    let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
    let applied = crate::applier::apply(&board, &journal, &pending, "p-part", &way, proposal.plan());
    assert!(applied.is_ok(), "one failed download does not fail the plan");
    let said = journal.recent(50).join("\n");
    assert!(said.contains("skipped, and the rest go on") && said.contains(PHISHING_ARMY.url), "{said}");
    let built = board.machine().file(HOSTS_FILE).unwrap_or_default();
    assert!(built.contains("ads.example.com"), "StevenBlack is used: {built}");
    assert!(board.machine().file(PHISHING_ARMY.download).is_none());

    let none = Board::on(Simulated::showcase());
    none.machine().fail_when("curl ");
    let concept = none.adopted(crate::jobs::blocklist::concept());
    let proposal = concept.propose(&typed(&[("list_stevenblack", "on"), ("list_phishing_army", "on")]));
    let failed = crate::applier::apply(&none, &journal, &pending, "p-none", &way, proposal.plan());
    let Err(failure) = failed else { panic!("with no list downloaded, the build fails") };
    assert!(failure.says.contains("No chosen list could be downloaded") && failure.undo.complete(), "{}", failure.says);
    assert!(none.machine().file(HOSTS_FILE).is_none(), "nothing is changed");
}

/// Undo (no Keep in time) puts the hosts file back as it was and keeps
/// the downloads: they are only a cache, and the next Apply uses them.
#[test]
fn on_the_showcase_undo_puts_the_hosts_file_back_and_keeps_the_downloads() {
    use crate::jobs::blocklist::{build::HOSTS_FILE, catalogue::STEVENBLACK};
    let board = Board::on(Simulated::showcase());
    let before = board.machine().file(HOSTS_FILE);
    let concept = board.adopted(crate::jobs::blocklist::concept());
    let proposal = concept.propose(&typed(&[("list_stevenblack", "on")]));
    let way = proposal.way().copied().unwrap_or(TEST);
    let (journal, pending) = (crate::journal::Journal::in_memory(), crate::applier::Pending::nowhere());
    let applied =
        crate::applier::apply(&board, &journal, &pending, "p-undo", &way, proposal.plan()).unwrap_or_else(|f| panic!("{}", f.says));
    assert!(board.machine().file(HOSTS_FILE).is_some_and(|t| t.contains("ads.example.com")));
    let report = crate::applier::undo(&board, &journal, &pending, applied, "no Keep in time");
    assert!(report.complete(), "{:?}", report.failures);
    assert_eq!(board.machine().file(HOSTS_FILE), before, "the old hosts file is back");
    assert!(board.machine().file(STEVENBLACK.download).is_some(), "the download stays");
}

fn typed(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// UI-21, backup: the sealed copy gpg writes is remembered, so the
/// list has it, and it opens with its passphrase only.
#[test]
fn on_the_showcase_a_backup_made_is_listed_and_opens() {
    let folder = std::env::temp_dir().join(format!("wick-simulated-backup-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&folder);
    let _ = std::fs::write(folder.join("system.json"), "{}\n");
    let board = Board::on(Simulated::showcase().with_settings(&folder));
    let phrase = "a long enough passphrase for a test";
    let typed = [("task", "save"), ("name", "first"), ("passphrase", phrase), ("passphrase_again", phrase)];
    kept(&board, crate::jobs::backup::concept(), &typed);
    let words = page_words(&board.adopted(crate::jobs::backup::concept()));
    let typed = [("task", "open"), ("name", "first"), ("passphrase", phrase), ("passphrase_again", phrase)];
    kept(&board, crate::jobs::backup::concept(), &typed);
    let opened = board.machine().file(crate::jobs::backup::OPENED);
    let _ = std::fs::remove_dir_all(&folder);
    assert!(words.contains("(1 of at most 10)"), "{words}");
    assert!(opened.is_some_and(|copy| copy.contains("wick-backup")), "the copy opens");
}

/// UI-21, a door: once the home network leaves NetworkManager's shared
/// mode (steps 1 to 3 kept), NetworkManager's table is gone and a door
/// to a fixed address is planned and kept.
#[test]
fn on_the_showcase_a_door_opens_after_the_three_shared_mode_steps() {
    let board = Board::on(Simulated::showcase());
    let pool = [("way", "dnsmasq"), ("first", "10.77.0.100"), ("last", "10.77.0.200"), ("lease_seconds", "7200")];
    kept(&board, crate::jobs::address_pool::concept(), &pool);
    kept(&board, crate::jobs::address_sharing::concept(), &[("way", "wick-table"), ("share", "on"), ("networks", "br-wick")]);
    kept(&board, crate::jobs::home_network::concept(), &[("way", "nm-routed")]);
    let home = board.adopted(crate::jobs::home_network::concept());
    assert_eq!(home.way().map(|w| w.id), Some("nm-routed"), "{}", page_words(&home));
    let doors = kept(&board, crate::jobs::door_forwarding::concept(), &[("doors", "game tcp 25565 10.77.0.150")]);
    assert!(page_words(&doors).contains("game"), "{}", page_words(&doors));
}

/// UI-21, the guest network: the bridge a plan adds is there with its
/// address and NetworkManager's shared table, so the guest page has
/// every part and the guest Wi-Fi is planned and kept.
#[test]
fn on_the_showcase_the_guest_network_can_be_made_to_the_end() {
    let board = Board::on(Simulated::showcase());
    kept(&board, crate::jobs::guest_network::concept(), &[("on", "on")]);
    kept(&board, crate::jobs::home_network::concept(), &[("networks", "guest 10.78.0.1/24")]);
    kept(&board, crate::jobs::gatekeeper::concept(), &[("on", "on"), ("guest", "br-guest")]);
    let wifi = [("guest_on", "on"), ("guest_name", "wick-guest"), ("guest_password", "a long guest password")];
    kept(&board, crate::jobs::wireless_network::concept(), &wifi);
    let words = page_words(&board.adopted(crate::jobs::guest_network::concept()));
    assert_eq!(words.matches("| there |").count(), 5, "every part is there: {words}");
    assert!(words.contains("10.78.0.1/24"), "{words}");
}

/// NET-24 on the showcase (the firewall lane's need): a road a kept
/// plan made is read back, so a network behind a home device is inside
/// for the jobs that read the roads, and a plan again has nothing to do.
#[test]
fn on_the_showcase_a_road_a_plan_made_is_read_back() {
    let board = Board::on(Simulated::showcase());
    // With its connection named: the kernel always names one, and road
    // map compares the whole road (a road without `out` is planned again
    // on the board too; written down for the road map's owner).
    let road = [("roads", "192.168.50.0/24 via 10.77.0.20 out br-wick")];
    kept(&board, crate::jobs::road_map::concept(), &road);
    let way = crate::jobs::road_map::concept().way().unwrap_or(TEST);
    let Answer::Text(text) = board.look(&way, &crate::programs::ip::routes_v4()) else { panic!("no roads") };
    let roads = crate::programs::ip::parse_routes(&text, false).unwrap_or_default();
    let made = roads.iter().find(|r| r.dst == "192.168.50.0/24");
    assert!(made.is_some_and(|r| r.dev.as_deref() == Some("br-wick") && r.protocol.as_deref() == Some("static")), "{text}");
    let again = board.adopted(crate::jobs::road_map::concept());
    let typed: Vec<(String, String)> = road.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let plan = again.propose(&typed);
    assert!(
        plan.plan().is_empty(),
        "{:?}",
        plan.plan().steps.iter().map(|s| s.commands.iter().map(Command::shown).collect::<Vec<_>>()).collect::<Vec<_>>()
    );
}

/// The home network out of NetworkManager's shared mode, as a door needs
/// it: the three handover plans kept on the showcase.
fn routed(board: &Board) {
    kept(board, crate::jobs::address_pool::concept(), &[("way", "dnsmasq")]);
    kept(board, crate::jobs::address_sharing::concept(), &[("way", "wick-table"), ("share", "on"), ("networks", "br-wick")]);
    kept(board, crate::jobs::home_network::concept(), &[("way", "nm-routed")]);
}

/// UI-31: after the routed handover, the pool's dnsmasq still lends only
/// (NetworkManager answered names); the home network names the step left,
/// and once the address pool is planned again, nothing is left.
#[test]
fn after_leaving_shared_mode_the_step_left_is_to_plan_the_address_pool_again() {
    let board = Board::on(Simulated::showcase());
    routed(&board);
    let home = board.adopted(crate::jobs::home_network::concept());
    assert!(home.next_step().is_some_and(|step| step.contains("Address pool")), "{:?}", home.next_step());
    let pool = board.adopted(crate::jobs::address_pool::concept());
    let typed: Vec<(String, String)> = pool.fields().into_iter().map(|f| (f.key, f.value)).collect();
    kept(&board, crate::jobs::address_pool::concept(), &typed.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect::<Vec<_>>());
    assert_eq!(board.adopted(crate::jobs::home_network::concept()).next_step(), None);
}

/// UI-35: with the home network routed and the pool answering names, ad
/// block is planned against the pool's own dnsmasq: fetched, used, and
/// the blocked names are in the folder that dnsmasq reads.
#[test]
fn with_the_home_network_routed_ad_block_still_blocks() {
    let board = Board::on(Simulated::showcase());
    routed(&board);
    kept(&board, crate::jobs::address_pool::concept(), &[("way", "dnsmasq")]);
    let conf = board.machine().file("/etc/wick-dnsmasq/br-wick.conf").unwrap_or_default();
    assert!(conf.contains("hostsdir=/etc/wick/dnsmasq/hosts.d") && !conf.contains("port=0"), "{conf}");
    let shield = kept(&board, crate::jobs::blocklist::concept(), &[("list_stevenblack", "on")]);
    let built = board.machine().file(crate::jobs::blocklist::build::HOSTS_FILE).unwrap_or_default();
    assert!(built.contains("ads.example.com"), "{built}");
    assert!(!page_words(&shield).contains("not in use yet"), "{}", page_words(&shield));
}
