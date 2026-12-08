//! Runs the real `wick-bench` binary on the shipped examples (Wick's first parts, D1-D3).

use std::path::Path;
use std::process::{Command, Output};

fn check(name: &str) -> (Output, String) {
  let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
  let out = Command::new(env!("CARGO_BIN_EXE_wick-bench")).arg("check").arg(&dir).output().expect("run wick-bench");
  let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
  (out, stdout)
}

#[test]
fn d1_boot_5v() {
  let (out, stdout) = check("boot-5v");
  assert_eq!(out.status.code(), Some(1), "{stdout}");
  assert!(
    stdout.contains("PROBLEM power/pd-contract: ventuno.usb_c accepts 9–20 V over USB-C PD; supply.usb_c offers 5 V. No contract."),
    "{stdout}"
  );
  assert!(stdout.contains("5 V alone causes a fault"), "{stdout}");
  assert!(stdout.contains("verified, arduino-manual"), "{stdout}");
  assert!(stdout.trim_end().ends_with("1 problem, 0 warnings, 0 notes"), "{stdout}");
}

#[test]
fn d2_one_port() {
  let (out, stdout) = check("one-port");
  assert_eq!(out.status.code(), Some(1), "{stdout}");
  assert!(
    stdout.contains(
      "PROBLEM connections/socket-taken: ventuno.usb_c is one socket; 3 plugs connect to it: anker.usb_c1, screen.usb_c, hub.upstream"
    ),
    "{stdout}"
  );
  assert!(stdout.contains("PROBLEM connections/usb-c-shared-roles"), "{stdout}");
  assert!(stdout.contains("NOTE power/pd-contract: PD contract anker.usb_c1 → ventuno.usb_c: 20 V at up to 3 A (60 W)"), "{stdout}");
  assert!(stdout.trim_end().ends_with("2 problems, 0 warnings, 1 note"), "{stdout}");
}

#[test]
fn d3_encoder_level_kit_motor() {
  let (out, stdout) = check("encoder-level");
  assert_eq!(out.status.code(), Some(1), "{stdout}");
  assert!(stdout.contains("PROBLEM connections/level-mismatch: driver.m1_enc_vcc gives 3.3 V; m1.hall_vcc accepts 3.5–5 V"), "{stdout}");
  assert!(stdout.contains("estimated, wick-notes"), "{stdout}");
  assert!(stdout.contains("estimated, mc400-listing"), "{stdout}");
  assert!(stdout.trim_end().ends_with("1 problem, 0 warnings, 0 notes"), "{stdout}");
}

#[test]
fn d3_encoder_level_md520() {
  let (out, stdout) = check("encoder-level-md520");
  assert_eq!(out.status.code(), Some(0), "{stdout}");
  assert!(stdout.trim_end().ends_with("0 problems, 0 warnings, 0 notes"), "{stdout}");
}
