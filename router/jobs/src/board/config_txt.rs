//! Which antenna a Compute Module uses, as its `config.txt` says.
//!
//! In plain words: a Raspberry Pi Compute Module has an antenna printed on
//! the module and a small socket (u.FL) for an antenna outside the box. A
//! line in the boot settings file, `config.txt`, chooses one when the board
//! starts: `dtparam=ant1` the one on the module (the default), `ant2` the
//! one outside, `noant` neither. wick reads that file and shows the choice;
//! it never changes it, because the firmware reads it only while the board
//! starts, and a wrong choice silences the Wi-Fi until someone edits the
//! card by hand.
//!
//! The file can have sections that apply to some boards only: `[cm4]`
//! applies to a CM4, `[pi5]` to every Pi 5 board, `[all]` to everything
//! again. Lines under a section for another board are skipped; lines under
//! a condition wick does not judge (a pin, a screen, a serial number) are
//! listed as "not judged" instead of guessed.
//!
//! Expert terms: the base device tree parameters `ant1`, `ant2`, `noant`
//! (raspberrypi/linux `arch/arm/boot/dts/overlays/README`, "Name: <The base
//! DTB>"); conditional filters (raspberrypi.com/documentation/computers/
//! config_txt.html, "Conditional filters", "Model filters"). Raspberry Pi
//! OS Bookworm and later keep the file at `/boot/firmware/config.txt`
//! (release notes 2023-10-10: "/boot mount point moved to /boot/firmware");
//! older systems at `/boot/config.txt`.

use wick_core::{Allow, Answers, Look};

use super::kernel_files::why_not;
use super::profiles::{Antenna, Profile};

/// The boot settings file, where Bookworm and later keep it.
pub const READ_BOOT_CONFIG: Allow = Allow::File { path: BOOT_CONFIG };
/// The boot settings file, where older systems keep it.
pub const READ_OLD_BOOT_CONFIG: Allow = Allow::File { path: OLD_BOOT_CONFIG };

const BOOT_CONFIG: &str = "/boot/firmware/config.txt";
const OLD_BOOT_CONFIG: &str = "/boot/config.txt";

/// The model sections Raspberry Pi's documentation lists: a line under one
/// that is not this board's applies to another board.
const MODEL_FILTERS: &[&str] = &[
    "pi1", "pi2", "pi3", "pi3+", "pi4", "pi400", "pi5", "pi500", "pi0", "pi0w", "pi02", "cm1", "cm3", "cm3+", "cm4", "cm4s", "cm5", "none",
];

/// Which antenna the file chooses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Chosen {
    /// The antenna on the module (`dtparam=ant1`).
    OnTheModule,
    /// The antenna outside, through the u.FL socket (`dtparam=ant2`).
    Outside,
    /// Neither: the Wi-Fi hears and sends nothing (`dtparam=noant`).
    Neither,
    /// No line chooses, so the default: the antenna on the module.
    Default,
}

impl Chosen {
    /// The choice in words.
    pub fn words(&self) -> &'static str {
        match self {
            Chosen::OnTheModule => "the antenna on the module (dtparam=ant1)",
            Chosen::Outside => "the antenna outside, through the u.FL socket (dtparam=ant2)",
            Chosen::Neither => "neither antenna (dtparam=noant): the Wi-Fi is silent",
            Chosen::Default => "the antenna on the module: no line chooses, and ant1 is the default",
        }
    }
}

/// What `config.txt` chooses, and how sure that is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AntennaChoice {
    /// The choice, or why the file could not be read.
    pub chosen: Result<Chosen, String>,
    /// The file read.
    pub file: Option<String>,
    /// The line that decided, if one did.
    pub line: Option<String>,
    /// Antenna lines under a condition wick does not judge: they may
    /// change the choice on some starts.
    pub not_judged: Vec<String>,
}

/// Both places the file may be, asked in the first round.
pub fn looks() -> Vec<Look> {
    vec![Look::file(BOOT_CONFIG), Look::file(OLD_BOOT_CONFIG)]
}

/// The antenna choice for a board that chooses it in `config.txt`; `None`
/// for any other board.
pub fn choice(profile: &Profile, answers: &Answers) -> Option<AntennaChoice> {
    let Antenna::Chosen { filters } = profile.wifi?.antenna else { return None };
    let found = [BOOT_CONFIG, OLD_BOOT_CONFIG].into_iter().find_map(|path| Some((path, answers.text(&Look::file(path))?)));
    let Some((path, text)) = found else {
        let why = format!("{}; {}", why_not(answers, &Look::file(BOOT_CONFIG)), why_not(answers, &Look::file(OLD_BOOT_CONFIG)));
        return Some(AntennaChoice { chosen: Err(why), file: None, line: None, not_judged: Vec::new() });
    };
    let mut choice = read_choice(text, filters);
    choice.file = Some(path.to_string());
    Some(choice)
}

/// Read the antenna lines of a `config.txt` for a board whose sections are
/// `filters` (besides `[all]`).
pub fn read_choice(text: &str, filters: &[&str]) -> AntennaChoice {
    let mut choice = AntennaChoice { chosen: Ok(Chosen::Default), file: None, line: None, not_judged: Vec::new() };
    // The section the line is in: `None` applies to every board.
    let mut section: Option<String> = None;
    for line in text.lines().map(str::trim) {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            let name = name.trim().to_ascii_lowercase();
            section = (name != "all").then_some(name);
            continue;
        }
        let Some(chosen) = antenna_in(line) else { continue };
        match section.as_deref() {
            None => {}
            Some(name) if filters.contains(&name) => {}
            Some(name) if MODEL_FILTERS.contains(&name) => continue,
            Some(name) => {
                choice.not_judged.push(format!("[{name}] {line}"));
                continue;
            }
        }
        choice.chosen = Ok(chosen);
        choice.line = Some(line.to_string());
    }
    choice
}

/// The antenna a `dtparam=` line chooses, if it chooses one:
/// `dtparam=ant2`, `dtparam=audio=on,ant2`, `dtparam=ant1=on`. A parameter
/// turned off (`ant2=off`) chooses nothing.
fn antenna_in(line: &str) -> Option<Chosen> {
    let (key, value) = line.split_once('=')?;
    if key.trim() != "dtparam" {
        return None;
    }
    // The last antenna parameter on the line wins, as the next line's would.
    value.split(',').rev().find_map(|item| {
        let (name, setting) = item.split_once('=').unwrap_or((item, "on"));
        let on = matches!(setting.trim(), "on" | "true" | "yes" | "1" | "");
        let chosen = match name.trim() {
            "ant1" => Chosen::OnTheModule,
            "ant2" => Chosen::Outside,
            "noant" => Chosen::Neither,
            _ => return None,
        };
        on.then_some(chosen)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::Answer;

    /// A Compute Module 4's sections (the profile's own).
    const CM4: &[&str] = &["pi4", "cm4", "board-type=0x14"];

    #[test]
    fn no_antenna_line_means_the_default_antenna_on_the_module() {
        let choice = read_choice("# synthetic\narm_64bit=1\ndtparam=audio=on\n", CM4);
        assert_eq!(choice.chosen, Ok(Chosen::Default));
        assert_eq!(choice.line, None);
    }

    #[test]
    fn the_last_line_that_applies_chooses() {
        // Written from documentation, not recorded: the lines Raspberry
        // Pi's documentation gives for the Antenna Kit ("Antenna (CM4 and
        // CM5)": add dtparam=ant2), in config.txt's layout.
        let text = "dtparam=ant1\n[cm4]\ndtparam=ant2\n[all]\ndtparam=audio=on\n";
        let choice = read_choice(text, CM4);
        assert_eq!(choice.chosen, Ok(Chosen::Outside));
        assert_eq!(choice.line.as_deref(), Some("dtparam=ant2"));
    }

    #[test]
    fn a_line_for_another_board_is_skipped_and_an_unjudged_condition_is_listed() {
        let text = "[pi5]\ndtparam=noant\n[gpio4=1]\ndtparam=ant2\n[all]\ndtparam=i2c_arm=on,ant1\n";
        let choice = read_choice(text, CM4);
        assert_eq!(choice.chosen, Ok(Chosen::OnTheModule), "the [pi5] line is another board's");
        assert_eq!(choice.not_judged, ["[gpio4=1] dtparam=ant2"]);
    }

    #[test]
    fn a_parameter_turned_off_chooses_nothing() {
        assert_eq!(antenna_in("dtparam=ant2=off"), None);
        assert_eq!(antenna_in("dtparam=noant"), Some(Chosen::Neither));
        assert_eq!(antenna_in("dtoverlay=ant2"), None, "only base parameters choose");
    }

    #[test]
    fn the_newer_place_is_read_first_and_a_board_that_does_not_choose_gets_nothing() {
        let mut answers = Answers::new();
        answers.insert(Look::file(BOOT_CONFIG), Answer::Text("dtparam=ant2\n".into()));
        answers.insert(Look::file(OLD_BOOT_CONFIG), Answer::Text("dtparam=noant\n".into()));
        let cm5 = super::super::profiles::matching(&["raspberrypi,5-compute-module".to_string()]);
        let found = cm5.and_then(|profile| choice(profile, &answers));
        assert_eq!(found.map(|c| (c.chosen, c.file)), Some((Ok(Chosen::Outside), Some(BOOT_CONFIG.into()))));
        let pi4 = super::super::profiles::matching(&["raspberrypi,4-model-b".to_string()]);
        assert_eq!(pi4.and_then(|profile| choice(profile, &answers)), None, "its antenna is not chosen in config.txt");
    }

    #[test]
    fn an_unreadable_file_is_a_reason_not_a_choice() {
        let cm4 = super::super::profiles::matching(&["raspberrypi,4-compute-module".to_string()]);
        let found = cm4.and_then(|profile| choice(profile, &Answers::new()));
        assert!(matches!(found.map(|c| c.chosen), Some(Err(why)) if why.contains("/boot/firmware/config.txt")));
    }
}
