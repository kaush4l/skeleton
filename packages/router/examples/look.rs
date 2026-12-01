//! wick-router as a library, without the server.
//!
//! Looks at the simulated router board through every built job, prints what
//! each one sees, then proposes a new Wi-Fi channel and prints the plan.
//! Nothing runs: proposing never changes the machine.
//!
//!     cargo run -p wick-router --example look

use wick_router::machine::Machine;
use wick_router::registry;
use wick_router::simulated::Simulated;

fn main() {
    let board = Simulated::new();

    for mut concept in registry::built() {
        // Once at start: which ways can run here, and what is running now.
        concept.probe(&|thing| board.has(thing));
        concept.adopt(&mut |way, look| board.look(way, look));
        // Every time: a fresh look, then the page's facts.
        let answers = concept.look(&mut |way, look| board.look(way, look));
        let about = concept.about();
        let way = concept.way().map_or("no way can run here", |w| w.title);
        println!("== {} ({way}): {} things read", about.title, answers.iter().count());
        for line in concept.page().labels().into_iter().take(8) {
            println!("   {line}");
        }
    }

    let mut wifi = wick_router::concepts::wireless_network::concept();
    wifi.probe(&|thing| board.has(thing));
    wifi.adopt(&mut |way, look| board.look(way, look));
    wifi.look(&mut |way, look| board.look(way, look));
    let proposal = wifi.propose(&[("channel".to_string(), "36".to_string())]);
    println!("== Plan for channel 36 ({})", proposal.plan().impact().says());
    for problem in proposal.problems() {
        println!("   problem: {}", problem.says);
    }
    for step in &proposal.plan().steps {
        println!("   {}", step.says);
        for command in &step.commands {
            println!("     runs: {}", command.short());
        }
    }
}
