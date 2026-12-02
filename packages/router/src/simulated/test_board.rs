//! A board for a test: the recorded board, with a few answers and files
//! said by name, and a job as wickd first meets it there, in one line.
//!
//! In plain words: most tests want the board exactly as it was recorded;
//! some want it a little different (a guest network beside the home one,
//! a file wick wrote last time, a program that answers "permission
//! denied"). Say the difference, then hand it the job:
//!
//! ```ignore
//! let concept = Board::recorded().answer(ip::rules_v4(), RULES).adopted(super::super::concept());
//! ```
//!
//! [`adopted`] is the same on the recorded board as it is: the job's ways
//! probed, the way that runs adopted with the settings it runs with, then
//! one look, as the job's page would make. Every answer a test says is
//! synthetic: the test says so in a comment.
//!
//! What it does not pretend: an answer said here does not change when a
//! plan runs (the simulated machine's own memory does: files, tables,
//! units, profiles, roads). It checks every look against the asking way's
//! declaration, as the simulated machine does.
//!
//! Expert terms: a test double over the [`Machine`] seam (A10); the
//! recordings are `programs::RECORDINGS` (ARCH-4).

use wick_core::{Answer, Answers, Command, Look, Thing, WayAbout};

use super::{lock, Simulated};
use crate::concept::Concept;
use crate::machine::{admit_look, Machine};
use crate::programs::{ip, iw, nmcli};

/// What a test said about one look.
enum Said {
    /// This answer, whatever the board recorded.
    Answer(Answer),
    /// The board's own text, changed by the test.
    Changed(Box<dyn Fn(&str) -> String + Send + Sync>),
}

/// The pretend board of one test: the simulated machine, and what the test
/// said differently.
pub struct Board {
    machine: Simulated,
    said: Vec<(Look, Said)>,
}

impl Board {
    /// The board as recorded (`fixtures/board/`).
    pub fn recorded() -> Board {
        Board { machine: Simulated::new(), said: Vec::new() }
    }

    /// This simulated machine as a test's board: the showcase the
    /// server's `--machine simulated` serves, say, with a settings folder.
    pub fn on(machine: Simulated) -> Board {
        Board { machine, said: Vec::new() }
    }

    /// Answer this look with this text (synthetic).
    pub fn answer(self, look: Look, text: impl Into<String>) -> Board {
        self.answer_with(look, Answer::Text(text.into()))
    }

    /// Answer this look so: a failure, or no such file (synthetic).
    pub fn answer_with(mut self, look: Look, answer: Answer) -> Board {
        self.said.push((look, Said::Answer(answer)));
        self
    }

    /// The board's own answer to this look, changed (synthetic). Said
    /// again for the same look, the changes follow each other.
    pub fn changing(mut self, look: Look, change: impl Fn(&str) -> String + Send + Sync + 'static) -> Board {
        self.said.push((look, Said::Changed(Box::new(change))));
        self
    }

    /// These items first in the JSON list the board answers this look
    /// with (`ip -j addr`, `ip -j -4 route …`): `items` is written as the
    /// list holds them, each with its comma after it (synthetic).
    pub fn listing_first(self, look: Look, items: &str) -> Board {
        let items = items.to_string();
        self.changing(look, move |text| text.replacen('[', &format!("[{items}"), 1))
    }

    /// A file on the board, as if a plan had written it: read back, listed
    /// in its folder, given a time by `stat`, and changed by plans.
    pub fn file(self, path: &str, text: impl Into<String>) -> Board {
        lock(&self.machine.files).insert(path.to_string(), text.into());
        self
    }

    /// The board without this program or file installed.
    pub fn without(self, thing: Thing) -> Board {
        Board { machine: self.machine.without(thing), ..self }
    }

    /// A guest network beside the home one, as the home network job and
    /// the wireless network job leave it: `wick-net-guest` up on
    /// `br-guest` (10.78.0.1/24), with the radio's guest name
    /// `wlp3s0-guest` in it (synthetic).
    pub fn with_guest_network(self) -> Board {
        self.with_network(&GUEST)
    }

    /// Three networks: home, guest ([`Board::with_guest_network`]) and
    /// `iot` on `br-iot` (10.79.0.1/24) with `wlp3s0-iot` (synthetic).
    pub fn with_three_networks(self) -> Board {
        self.with_network(&GUEST).with_network(&IOT)
    }

    /// One more shared network made by wick: its profile in NetworkManager's
    /// list, its bridge and Wi-Fi name in `ip -j addr`, the Wi-Fi name on
    /// the radio in `iw dev`.
    fn with_network(self, network: &Network) -> Board {
        let Network { name, number, address, ssid } = *network;
        let profile = format!(
            "wick-net-{name}:00000000-0000-4000-8000-0000000000{number}:bridge:br-{name}:yes:/etc/NetworkManager/system-connections/wick-net-{name}.nmconnection\n"
        );
        let index = 40 + 2 * (number - 21);
        let interfaces = format!(
            r#"{{"ifindex":{index},"ifname":"br-{name}","flags":["UP"],"operstate":"UP","link_type":"ether","address":"02:00:00:00:00:{bridge_mac}","addr_info":[{{"family":"inet","local":"{address}","prefixlen":24}}]}},{{"ifindex":{ap},"ifname":"wlp3s0-{name}","flags":["UP"],"master":"br-{name}","operstate":"UP","link_type":"ether","address":"06:00:00:00:00:{ap_mac:02}","addr_info":[]}},"#,
            bridge_mac = number - 1,
            ap = index + 1,
            ap_mac = number - 17,
        );
        // phy#0 is the recording's last radio: a guest interface goes after wlp3s0.
        let radio = format!(
            "\tInterface wlp3s0-{name}\n\t\tifindex {ap}\n\t\twdev 0x{wdev}\n\t\taddr 06:00:00:00:00:{ap_mac:02}\n\t\tssid {ssid}\n\t\ttype AP\n",
            ap = index + 1,
            wdev = number - 19,
            ap_mac = number - 17,
        );
        self.changing(nmcli::list(), move |text| format!("{text}{profile}"))
            .listing_first(ip::addresses(), &interfaces)
            .changing(iw::devices(), move |text| format!("{text}{radio}"))
    }

    /// The job as wickd first meets it on this board: its ways probed, the
    /// way that runs adopted, then one look.
    pub fn adopted(&self, concept: Concept) -> Concept {
        adopted_on(self, concept)
    }

    /// One more look of the job, as its page makes on every visit.
    pub fn look_again(&self, concept: &mut Concept) -> Answers {
        concept.look(&mut |way, look| self.look(way, look))
    }

    /// The simulated machine underneath: what it ran, the files it keeps.
    pub fn machine(&self) -> &Simulated {
        &self.machine
    }
}

/// A shared network wick made, beside the home one (synthetic).
#[derive(Clone, Copy)]
struct Network {
    /// Its short name: profile `wick-net-<name>`, bridge `br-<name>`.
    name: &'static str,
    /// Its place in the made-up numbers (profile id, interface index, MAC).
    number: u32,
    /// The bridge's address, a /24.
    address: &'static str,
    /// Its Wi-Fi name.
    ssid: &'static str,
}

const GUEST: Network = Network { name: "guest", number: 21, address: "10.78.0.1", ssid: "Wick Guest" };
const IOT: Network = Network { name: "iot", number: 22, address: "10.79.0.1", ssid: "Wick IoT" };

/// The job as wickd first meets it on the recorded board.
pub fn adopted(concept: Concept) -> Concept {
    Board::recorded().adopted(concept)
}

/// The job as wickd first meets it on any machine: a simulated one a test
/// shares between jobs and runs plans on, say.
pub fn adopted_on(machine: &impl Machine, mut concept: Concept) -> Concept {
    concept.probe(&|thing| machine.has(thing));
    concept.adopt(&mut |way, look| machine.look(way, look));
    concept.look(&mut |way, look| machine.look(way, look));
    concept
}

/// The numbers a job measures on the recorded board, to ask by key:
/// `let on_board = on_the_board(concept()); on_board("internet")`.
pub fn on_the_board(concept: Concept) -> impl Fn(&str) -> Option<wick_core::Reading> {
    let metrics = adopted(concept).metrics();
    move |id| metrics.iter().find(|m| m.id == id).map(|m| m.reading.clone())
}

impl Machine for Board {
    fn name(&self) -> &'static str {
        "simulated"
    }

    fn look(&self, asking: &WayAbout, look: &Look) -> Answer {
        if let Err(refused) = admit_look(asking, look) {
            return Answer::Failed(refused);
        }
        let mut answer = self.machine.look(asking, look);
        for (_, what) in self.said.iter().filter(|(asked, _)| asked == look) {
            answer = match (what, answer) {
                (Said::Answer(given), _) => given.clone(),
                (Said::Changed(change), Answer::Text(text)) => Answer::Text(change(&text)),
                (Said::Changed(_), other) => other,
            };
        }
        answer
    }

    fn run(&self, asking: &WayAbout, command: &Command) -> Result<String, String> {
        self.machine.run(asking, command)
    }

    fn has(&self, thing: &Thing) -> bool {
        self.machine.has(thing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A way that reads what these tests ask.
    const WAY: WayAbout = WayAbout {
        job: "test",
        id: "test",
        title: "test",
        trade_off: "",
        needs: &[],
        source: "",
        reads: &[
            ip::READ_ADDRESSES,
            ip::READ_RULES_V4,
            iw::READ_DEVICES,
            nmcli::READ_LIST,
            wick_core::Allow::File { path: "/etc/wick-test/*" },
        ],
        changes: &[],
    };

    fn text(answer: Answer) -> String {
        match answer {
            Answer::Text(text) => text,
            other => panic!("not a text: {other:?}"),
        }
    }

    #[test]
    fn the_recorded_board_answers_as_the_simulated_machine() {
        let board = Board::recorded();
        assert_eq!(board.look(&WAY, &ip::addresses()), Simulated::new().look(&WAY, &ip::addresses()));
    }

    #[test]
    fn an_answer_said_by_name_is_given_and_the_rest_is_recorded() {
        let board = Board::recorded().answer(ip::rules_v4(), "[]");
        assert_eq!(text(board.look(&WAY, &ip::rules_v4())), "[]");
        assert!(text(board.look(&WAY, &iw::devices())).contains("Interface wlp3s0"));
        let failing = Board::recorded().answer_with(ip::rules_v4(), Answer::Failed("Operation not permitted".into()));
        assert_eq!(failing.look(&WAY, &ip::rules_v4()), Answer::Failed("Operation not permitted".into()));
    }

    #[test]
    fn changes_follow_each_other_and_items_go_first_in_a_list() {
        let board = Board::recorded()
            .listing_first(ip::addresses(), r#"{"ifname":"br-one"},"#)
            .listing_first(ip::addresses(), r#"{"ifname":"br-two"},"#)
            .changing(iw::devices(), |text| format!("{text}more\n"));
        let addresses = text(board.look(&WAY, &ip::addresses()));
        assert!(addresses.starts_with(r#"[{"ifname":"br-two"},{"ifname":"br-one"},"#), "{addresses}");
        assert!(text(board.look(&WAY, &iw::devices())).ends_with("more\n"));
    }

    #[test]
    fn a_file_put_on_the_board_is_read_and_listed() {
        let board = Board::recorded().file("/etc/wick-test/a.conf", "x\n");
        assert_eq!(board.look(&WAY, &Look::file("/etc/wick-test/a.conf")), Answer::Text("x\n".into()));
        assert_eq!(board.machine().file("/etc/wick-test/a.conf").as_deref(), Some("x\n"));
    }

    #[test]
    fn a_look_the_way_did_not_declare_is_refused_even_when_said() {
        let board = Board::recorded().answer(Look::file("/etc/shadow"), "secret");
        assert!(matches!(board.look(&WAY, &Look::file("/etc/shadow")), Answer::Failed(_)));
    }

    #[test]
    fn a_job_is_probed_adopted_and_looked_at_in_one_line() {
        let concept = adopted(crate::jobs::uplink::concept());
        assert!(concept.way().is_some(), "a way runs");
        assert!(!concept.page().labels().is_empty(), "it looked: the page has words");
        let without = Board::recorded().without(Thing::Program("nmcli")).adopted(crate::jobs::uplink::concept());
        assert!(without.ways().iter().all(|w| !w.missing.is_empty()), "nothing runs without nmcli");
    }

    /// ARCH-1's left-over: on a board with three networks (home, guest,
    /// iot), every page that lists the networks lists all three. The pages
    /// that name another network on the guest board are these four (the
    /// guest network's own page names only its bridge).
    #[test]
    fn on_three_networks_every_page_that_lists_networks_lists_three() {
        let board = Board::recorded().with_three_networks();
        let jobs = [
            crate::jobs::home_network::concept(),
            crate::jobs::name_lookup::concept(),
            crate::jobs::gatekeeper::concept(),
            crate::jobs::admin_access::concept(),
        ];
        for concept in jobs {
            let id = concept.about().id;
            let page = board.adopted(concept).page().labels().join("\n");
            for bridge in ["br-wick", "br-guest", "br-iot"] {
                assert!(page.contains(bridge), "{id}'s page does not list {bridge}:\n{page}");
            }
        }
    }
}
