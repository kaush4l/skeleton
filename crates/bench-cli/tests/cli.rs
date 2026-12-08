//! Runs the real `wick-bench` binary against small libraries written into the temp folder.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const CABLE: &str = "id = \"cable\"\nname = \"Cable\"\nkind = \"link\"\n\
    ends = [{ plug = \"usb-c\" }, { plug = \"usb-c\" }]\n";

const WIRE: &str = "id = \"wire\"\nname = \"Wire\"\nkind = \"link\"\n\
    ends = [{ plug = \"bare\" }, { plug = \"bare\" }]\n";

const GIVER: &str = "id = \"giver\"\nname = \"Giver\"\nkind = \"device\"\n\
    [[sources]]\nid = \"s\"\nurl = \"https://example.test/giver\"\n\
    [[pins]]\nname = \"out\"\nkind = \"logic-out\"\n\
    [pins.gives]\nvolts = 3.3\nfidelity = \"verified\"\nsource = \"s\"\n";

const TAKER: &str = "id = \"taker\"\nname = \"Taker\"\nkind = \"device\"\n\
    [[sources]]\nid = \"s\"\nurl = \"https://example.test/taker\"\n\
    [[pins]]\nname = \"inp\"\nkind = \"logic-in\"\n\
    [pins.accepts]\nmin_volts = 3.0\nmax_volts = 3.6\nfidelity = \"verified\"\nsource = \"s\"\n";

const WIRE_BUILD: &str = "name = \"w\"\nlibrary = \"lib\"\n\
    [[place]]\nname = \"giver\"\npart = \"giver\"\n\
    [[place]]\nname = \"taker\"\npart = \"taker\"\n\
    [[connect]]\na = \"giver.out\"\nb = \"taker.inp\"\nlink = \"wire\"\n";

fn supply(id: &str, volts: &str) -> String {
  format!(
    "id = \"{id}\"\nname = \"{id}\"\nkind = \"pd-source\"\n\
         [[sources]]\nid = \"s\"\nurl = \"https://example.test/{id}\"\n\
         [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"source\"\n\
         [pins.pd_offers]\noffers = [{{ volts = {volts}, amps = 3.0 }}]\nfidelity = \"derived\"\nsource = \"s\"\n"
  )
}

fn sink(fidelity: &str) -> String {
  format!(
    "id = \"sink\"\nname = \"Sink\"\nkind = \"device\"\n\
         [[sources]]\nid = \"s\"\nurl = \"https://example.test/sink\"\n\
         [[pins]]\nname = \"usb_c\"\nkind = \"usb-c\"\nsocket = \"usb-c\"\npower = \"sink\"\n\
         [pins.accepts]\nmin_volts = 9.0\nmax_volts = 20.0\nfidelity = \"{fidelity}\"\nsource = \"s\"\n"
  )
}

const BUILD: &str = "name = \"b\"\nlibrary = \"lib\"\n\
    [[place]]\nname = \"supply\"\npart = \"supply\"\n\
    [[place]]\nname = \"sink\"\npart = \"sink\"\n\
    [[connect]]\na = \"supply.usb_c\"\nb = \"sink.usb_c\"\nlink = \"cable\"\n";

/// A fresh folder for one test, under the system temp folder.
fn test_dir(test_name: &str) -> PathBuf {
  let dir = std::env::temp_dir().join(format!("wick-bench-test-{}-{}", std::process::id(), test_name));
  let _ = fs::remove_dir_all(&dir);
  fs::create_dir_all(&dir).unwrap();
  dir
}

fn write_part(dir: &Path, folder: &str, text: &str) {
  let part_dir = dir.join("lib").join(folder);
  fs::create_dir_all(&part_dir).unwrap();
  fs::write(part_dir.join("part.toml"), text).unwrap();
}

/// Writes the library (cable, supply of `volts`, sink) and the build.
fn write_world(dir: &Path, volts: &str, sink_fidelity: &str) {
  write_part(dir, "cable", CABLE);
  write_part(dir, "supply", &supply("supply", volts));
  write_part(dir, "sink", &sink(sink_fidelity));
  fs::write(dir.join("build.toml"), BUILD).unwrap();
}

fn run(args: &[&str]) -> Output {
  Command::new(env!("CARGO_BIN_EXE_wick-bench")).args(args).output().unwrap()
}

fn run_check(dir: &Path, extra: &[&str]) -> Output {
  let mut args = vec!["check", dir.to_str().unwrap()];
  args.extend_from_slice(extra);
  run(&args)
}

fn stdout(out: &Output) -> String {
  String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr(out: &Output) -> String {
  String::from_utf8_lossy(&out.stderr).to_string()
}

#[test]
fn clean_build_exits_0() {
  let dir = test_dir("clean");
  write_part(&dir, "wire", WIRE);
  write_part(&dir, "giver", GIVER);
  write_part(&dir, "taker", TAKER);
  fs::write(dir.join("build.toml"), WIRE_BUILD).unwrap();
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
  assert_eq!(stdout(&out), "0 problems, 0 warnings, 0 notes\n");
}

#[test]
fn fitting_pd_build_exits_0_with_note() {
  let dir = test_dir("pdnote");
  write_world(&dir, "20.0", "verified");
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
  assert!(stdout(&out).starts_with("NOTE power/pd-contract: "), "{}", stdout(&out));
  assert!(stdout(&out).trim_end().ends_with("0 problems, 0 warnings, 1 note"), "{}", stdout(&out));
}

#[test]
fn problem_build_exits_1() {
  let dir = test_dir("problem");
  write_world(&dir, "5.0", "verified");
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(1), "{}", stderr(&out));
  assert!(stdout(&out).starts_with("PROBLEM power/pd-contract: "), "{}", stdout(&out));
  assert!(stdout(&out).trim_end().ends_with("1 problem, 0 warnings, 0 notes"), "{}", stdout(&out));
}

#[test]
fn missing_build_dir_exits_2() {
  let dir = test_dir("missing").join("nowhere");
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(dir.parent().unwrap()).unwrap();
  assert_eq!(out.status.code(), Some(2));
  assert!(stderr(&out).starts_with("ERROR "), "{}", stderr(&out));
  assert!(stderr(&out).contains("nowhere"), "{}", stderr(&out));
}

#[test]
fn bad_part_file_exits_2_and_names_file() {
  let dir = test_dir("badpart");
  write_world(&dir, "20.0", "verifed");
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(2));
  assert!(stderr(&out).contains("part.toml"), "{}", stderr(&out));
  assert!(stderr(&out).contains("verifed"), "{}", stderr(&out));
}

#[test]
fn part_id_must_match_folder() {
  let dir = test_dir("idmatch");
  write_world(&dir, "20.0", "verified");
  write_part(&dir, "other-folder", &supply("supply-two", "20.0"));
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(2));
  assert!(stderr(&out).contains("other-folder"), "{}", stderr(&out));
  assert!(stderr(&out).contains("supply-two"), "{}", stderr(&out));
}

#[test]
fn no_args_prints_usage_exits_2() {
  let out = run(&[]);
  assert_eq!(out.status.code(), Some(2));
  assert!(stderr(&out).contains("usage: wick-bench check <build-dir> [--dump]"), "{}", stderr(&out));
}

#[test]
fn dump_prints_json_with_bench_and_report() {
  let dir = test_dir("dump");
  write_world(&dir, "20.0", "verified");
  let out = run_check(&dir, &["--dump"]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(0), "{}", stderr(&out));
  let text = stdout(&out);
  let start = text.lines().position(|line| line.starts_with('{')).expect("a line starting with {");
  let json: Vec<&str> = text.lines().skip(start).collect();
  let value: serde_json::Value = serde_json::from_str(&json.join("\n")).unwrap();
  assert!(value.get("bench").is_some());
  assert!(value.get("report").is_some());
}

#[test]
fn bad_flag_exits_2() {
  let dir = test_dir("badflag");
  write_world(&dir, "20.0", "verified");
  let out = run_check(&dir, &["--bogus"]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(2));
  assert!(stderr(&out).contains("usage: wick-bench check <build-dir> [--dump]"), "{}", stderr(&out));
}

#[test]
fn missing_library_dir_exits_2() {
  let dir = test_dir("nolibrary");
  fs::write(dir.join("build.toml"), BUILD).unwrap();
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(2));
  let expected = format!("ERROR {}: ", dir.join("lib").display());
  assert!(stderr(&out).starts_with(&expected), "{}", stderr(&out));
}

#[test]
fn library_folder_without_part_toml_exits_2() {
  let dir = test_dir("nopartfile");
  write_world(&dir, "20.0", "verified");
  fs::create_dir_all(dir.join("lib").join("empty-folder")).unwrap();
  let out = run_check(&dir, &[]);
  fs::remove_dir_all(&dir).unwrap();
  assert_eq!(out.status.code(), Some(2));
  assert!(stderr(&out).contains("empty-folder"), "{}", stderr(&out));
}
