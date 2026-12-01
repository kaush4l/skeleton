//! What the machine calls itself.
//!
//! In plain words: a small ARM board (a Raspberry Pi, most routers) carries
//! a description of itself, the device tree, with its model in words
//! ("Raspberry Pi 4 Model B Rev 1.4") and a list of short names from most
//! exact to most general (`raspberrypi,4-model-b`, then the chip,
//! `brcm,bcm2711`). A PC instead has a table in its firmware with the maker
//! and the product. This file reads whichever is there. When neither is, it
//! says so and names nothing: a guessed name would be worse than none.
//!
//! Expert terms: the flattened device tree as Linux exposes it
//! (`/proc/device-tree`, a link to `/sys/firmware/devicetree/base`), its
//! root `model` and `compatible` properties (Devicetree Specification,
//! "Root node"); the SMBIOS/DMI table's system manufacturer, product name
//! and board name (`/sys/class/dmi/id/`, readable by every user).

use wick_core::{Allow, Answers, Look};

use super::kernel_files::{one_value, string_list, why_not};

/// The device tree's model in words.
pub const READ_MODEL: Allow = Allow::File { path: MODEL };
/// The device tree's short names, most exact first.
pub const READ_COMPATIBLE: Allow = Allow::File { path: COMPATIBLE };
/// A PC's maker, from its firmware.
pub const READ_MAKER: Allow = Allow::File { path: MAKER };
/// A PC's product name, from its firmware.
pub const READ_PRODUCT: Allow = Allow::File { path: PRODUCT };
/// A PC's main board's name, from its firmware.
pub const READ_MAINBOARD: Allow = Allow::File { path: MAINBOARD };

const MODEL: &str = "/proc/device-tree/model";
const COMPATIBLE: &str = "/proc/device-tree/compatible";
const MAKER: &str = "/sys/class/dmi/id/sys_vendor";
const PRODUCT: &str = "/sys/class/dmi/id/product_name";
const MAINBOARD: &str = "/sys/class/dmi/id/board_name";

/// What the machine calls itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Identity {
    /// A board with a device tree: its model in words, and its short
    /// names, most exact first.
    DeviceTree {
        /// "Raspberry Pi 4 Model B Rev 1.4".
        model: String,
        /// `raspberrypi,4-model-b`, `brcm,bcm2711`.
        compatible: Vec<String>,
    },
    /// A PC: its maker, product and main board, as its firmware names them.
    Pc {
        /// "Intel Corporation".
        maker: Option<String>,
        /// "NUC7i5BNH".
        product: Option<String>,
        /// The main board's own name.
        mainboard: Option<String>,
    },
    /// Nothing names it, and why.
    Unknown(String),
}

impl Identity {
    /// The name to show: the device tree's model, or the PC's maker and
    /// product; `None` when nothing names it.
    pub fn name(&self) -> Option<String> {
        match self {
            Identity::DeviceTree { model, .. } => Some(model.clone()),
            Identity::Pc { maker, product, .. } => {
                let words: Vec<&str> = [maker, product].into_iter().flatten().map(String::as_str).collect();
                (!words.is_empty()).then(|| words.join(" "))
            }
            Identity::Unknown(_) => None,
        }
    }

    /// The device tree's short names (empty for a PC or an unknown board).
    pub fn compatible(&self) -> &[String] {
        match self {
            Identity::DeviceTree { compatible, .. } => compatible,
            Identity::Pc { .. } | Identity::Unknown(_) => &[],
        }
    }
}

/// The five files, asked in the first round.
pub fn looks() -> Vec<Look> {
    [MODEL, COMPATIBLE, MAKER, PRODUCT, MAINBOARD].into_iter().map(Look::file).collect()
}

/// What the answers say the machine is: the device tree first (an ARM
/// board), then the firmware's table (a PC), else unknown with why.
pub fn read(answers: &Answers) -> Identity {
    let value = |path: &str| answers.text(&Look::file(path)).and_then(one_value);
    if let Some(model) = value(MODEL) {
        let compatible = answers.text(&Look::file(COMPATIBLE)).map(string_list).unwrap_or_default();
        return Identity::DeviceTree { model, compatible };
    }
    let (maker, product, mainboard) = (value(MAKER), value(PRODUCT), value(MAINBOARD));
    if maker.is_some() || product.is_some() || mainboard.is_some() {
        return Identity::Pc { maker, product, mainboard };
    }
    Identity::Unknown(format!(
        "nothing names this machine, so wick does not either: {}; {}",
        why_not(answers, &Look::file(MODEL)),
        why_not(answers, &Look::file(PRODUCT)),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::Answer;

    fn answered(files: &[(&str, &str)]) -> Answers {
        let mut answers = Answers::new();
        for look in looks() {
            answers.insert(look, Answer::NoSuchFile);
        }
        for (path, text) in files {
            answers.insert(Look::file(path), Answer::Text((*text).to_string()));
        }
        answers
    }

    #[test]
    fn a_device_tree_board_is_named_by_its_model_and_short_names() {
        // Written from documentation, not recorded: the root node of the
        // Raspberry Pi 4's device tree (raspberrypi/linux rpi-6.12.y,
        // bcm2711-rpi-4-b.dts), as the kernel exposes it with its zero bytes.
        let answers = answered(&[(MODEL, "Raspberry Pi 4 Model B Rev 1.4\0"), (COMPATIBLE, "raspberrypi,4-model-b\0brcm,bcm2711\0")]);
        let identity = read(&answers);
        assert_eq!(identity.name().as_deref(), Some("Raspberry Pi 4 Model B Rev 1.4"));
        assert_eq!(identity.compatible(), ["raspberrypi,4-model-b", "brcm,bcm2711"]);
    }

    #[test]
    fn a_pc_is_named_by_its_maker_and_product() {
        // Synthetic: the shape of /sys/class/dmi/id/ on a PC.
        let answers = answered(&[(MAKER, "Intel Corporation\n"), (PRODUCT, "NUC7i5BNH\n")]);
        assert_eq!(read(&answers).name().as_deref(), Some("Intel Corporation NUC7i5BNH"));
        assert!(read(&answers).compatible().is_empty());
    }

    #[test]
    fn a_machine_nothing_names_stays_unnamed_and_says_why() {
        let identity = read(&answered(&[]));
        assert_eq!(identity.name(), None);
        let Identity::Unknown(why) = identity else { panic!("named: {identity:?}") };
        assert!(why.contains("/proc/device-tree/model is not on this machine"), "{why}");
        assert!(why.contains("/sys/class/dmi/id/product_name is not on this machine"), "{why}");
    }

    #[test]
    fn an_empty_model_names_nothing() {
        let identity = read(&answered(&[(MODEL, "\0"), (PRODUCT, "  \n")]));
        assert!(matches!(identity, Identity::Unknown(_)), "{identity:?}");
    }
}
