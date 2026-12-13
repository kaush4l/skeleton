//! How the kernel writes its small files, and how to read each shape.
//!
//! In plain words: Linux shows what it knows about the hardware as tiny
//! files, each in one of a few shapes: one number (`1000`), a list of
//! `KEY=value` lines (`DRIVER=r8169`), or names one after another with an
//! invisible zero byte between them (the device tree's `compatible`). This
//! file reads those shapes, and turns an answer that could not be read into
//! a plain sentence.
//!
//! Expert terms: sysfs attributes (one value per file,
//! Documentation/filesystems/sysfs.rst), the `uevent` attribute's
//! `KEY=value` environment lines, and device tree string lists
//! (NUL-terminated strings, the Devicetree Specification, "Property
//! values": `<stringlist>`).

use wick_core::{Answer, Answers, Look};

use crate::net::safe_name;

/// The longest name the board's files may give a thing (an LED, a thermal
/// zone) that wick still reads by name: the same rule as a declaration's
/// `*` (`wick_core::reach`), so a name it accepts is one the machine lets
/// it read.
pub const LONGEST_FILE_NAME: usize = 64;

/// Is this one plain name, which a declaration's `*` may stand for
/// (letters, digits, `.`, `_`, `-`, `@`; not starting with `-`)? An LED
/// called `mmc0::` is not: its files are not read by name.
pub fn one_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_FILE_NAME
        && !name.starts_with('-')
        && name != "."
        && name != ".."
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._-@".contains(c))
}

/// A device tree string list (`raspberrypi,4-model-b\0brcm,bcm2711\0`):
/// each name, made safe to show, empty ones left out.
pub fn string_list(text: &str) -> Vec<String> {
    text.split('\0').map(str::trim).filter(|name| !name.is_empty()).map(safe_name).collect()
}

/// One value a file holds, made safe to show: the text up to the first
/// zero byte, trimmed; `None` when that is empty.
pub fn one_value(text: &str) -> Option<String> {
    let value = text.split('\0').next().unwrap_or_default().trim();
    (!value.is_empty()).then(|| safe_name(value))
}

/// The value of `key` in a `KEY=value` file (`uevent`), made safe to show.
pub fn uevent_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix('=')).and_then(one_value)
}

/// A whole number a file holds (`1000`, `-1`, `48312`).
pub fn number(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

/// Why a look's answer is not text, as a sentence naming what was asked:
/// it was not asked yet, the file is not there, or the machine's reason.
pub fn why_not(answers: &Answers, look: &Look) -> String {
    let asked = named(look);
    match answers.get(look) {
        None => format!("{asked} was not read yet"),
        Some(Answer::NoSuchFile) => format!("{asked} is not on this machine"),
        Some(Answer::Failed(why)) => format!("{asked} could not be read: {}", plain_reason(why)),
        Some(Answer::Text(_)) => format!("{asked} was read"),
    }
}

/// The longest reason from the machine a page shows; longer is cut.
pub const LONGEST_REASON: usize = 240;

/// A reason the machine gave, made safe to show whole: no control
/// characters, at most [`LONGEST_REASON`] characters (a name keeps a
/// shorter limit, `net::LONGEST_NAME_SHOWN`).
pub fn plain_reason(why: &str) -> String {
    why.chars().filter(|c| !c.is_control()).take(LONGEST_REASON).collect()
}

/// A look as a sentence names it: a file by its path, a program in
/// backticks (`` `iw phy` ``).
pub fn named(look: &Look) -> String {
    match look {
        Look::File { path } => path.clone(),
        other => format!("`{}`", other.shown()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::programs::iw;

    #[test]
    fn a_device_tree_list_is_split_at_its_zero_bytes() {
        assert_eq!(string_list("raspberrypi,4-model-b\0brcm,bcm2711\0"), ["raspberrypi,4-model-b", "brcm,bcm2711"]);
        assert_eq!(one_value("Raspberry Pi 4 Model B Rev 1.4\0"), Some("Raspberry Pi 4 Model B Rev 1.4".into()));
        assert_eq!(one_value("\0"), None);
    }

    #[test]
    fn a_uevent_value_is_found_by_its_whole_key() {
        let uevent = "DRIVER=brcmfmac\nSDIO_CLASS=00\nSDIO_ID=02D0:4345\nMODALIAS=sdio:c00v02D0d4345\n";
        assert_eq!(uevent_value(uevent, "DRIVER"), Some("brcmfmac".into()));
        assert_eq!(uevent_value(uevent, "SDIO_ID"), Some("02D0:4345".into()));
        assert_eq!(uevent_value(uevent, "SDIO"), None, "a key is matched whole");
        assert_eq!(uevent_value("DRIVER=bad\u{1b}[31m\n", "DRIVER"), Some("bad[31m".into()), "no control characters");
    }

    #[test]
    fn a_name_wick_reads_by_name_is_one_a_declaration_allows() {
        let way = wick_core::WayAbout {
            job: "test",
            id: "test",
            title: "test",
            trade_off: "",
            reads: &[wick_core::Allow::File { path: "/sys/class/leds/*/brightness" }],
            changes: &[],
            needs: &[],
            source: "",
        };
        for name in ["ACT", "PWR", "led0", "mmc0::", "input3::capslock", "-x", "a b", "..", "x".repeat(65).as_str()] {
            let look = Look::file(&format!("/sys/class/leds/{name}/brightness"));
            assert_eq!(one_name(name), wick_core::reach::check_look(&way, &look).is_ok(), "{name}");
        }
    }

    #[test]
    fn an_answer_that_is_not_text_says_why_in_a_sentence() {
        let mut answers = Answers::new();
        let model = Look::file("/proc/device-tree/model");
        assert!(why_not(&answers, &model).contains("not read yet"));
        answers.insert(model.clone(), Answer::NoSuchFile);
        assert_eq!(why_not(&answers, &model), "/proc/device-tree/model is not on this machine");
        answers.insert(iw::radios(), Answer::Failed("no iw".into()));
        assert_eq!(why_not(&answers, &iw::radios()), "`iw phy` could not be read: no iw");
        let long = format!("The simulated board has no recording of `ls -1 -- /sys/class/leds`.{}", "\n");
        answers.insert(iw::radios(), Answer::Failed(long));
        assert!(why_not(&answers, &iw::radios()).ends_with("/sys/class/leds`."), "a reason is shown whole, not cut like a name");
    }
}
