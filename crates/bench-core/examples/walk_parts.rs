//! Worked example: three parts and one build, shown at each step from text to bench.
//! Run: cargo run --offline -p bench-core --example walk_parts

use bench_core::bench::resolve;
use bench_core::build::parse_build;
use bench_core::library::Library;
use bench_core::part::parse_part;

// `include_str!` is a macro that pastes a file's text into the program when it is compiled (Java: a resource baked in);
// the core still does no I/O at run time, and these are the real files, not copies.

const SUPPLY: &str = include_str!("../../../parts/usb-c-5v-supply/part.toml");

const VENTUNO: &str = include_str!("../../../parts/ventuno-q/part.toml");

const CABLE: &str = include_str!("../../../parts/usb-c-cable-3a/part.toml");

const BUILD: &str = include_str!("../../../examples/boot-5v/build.toml");

fn main() {
  println!("== 1. parts, as read ==");
  let mut parts = Vec::new();
  // `{part:#?}` prints a value's Debug form, indented (Java: a reflective toString); `expect` panics with this message on Err.
  for text in [SUPPLY, VENTUNO, CABLE] {
    let part = parse_part(text).expect("part file");
    println!("{part:#?}");
    parts.push(part);
  }

  println!("\n== 2. library ids ==");
  let library = Library::new(parts).expect("library");
  for id in library.parts.keys() {
    println!("{id}");
  }

  println!("\n== 3. build, as read ==");
  let build = parse_build(BUILD).expect("build file");
  println!("{build:#?}");

  println!("\n== 4. bench, resolved ==");
  let bench = resolve(&build, &library).expect("resolve");
  for placed in &bench.placed {
    println!("placed {} = {}", placed.name, placed.part.id);
  }
  // `enumerate` pairs each item with its index, like a Java loop counter.
  for (i, join) in bench.joins.iter().enumerate() {
    println!("join {i}: {} — {} via {}", bench.label(join.a), bench.label(join.b), join.link.id);
  }
}
