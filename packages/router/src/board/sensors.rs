//! The little lights and the heat sensors.
//!
//! In plain words: most boards have a few small lights (LEDs): one that is
//! on while there is power, one that blinks while the board reads its
//! memory card. Linux lists each light with whether it is lit and what
//! makes it blink. Most boards also have heat sensors: the chip gets warm
//! when it works hard, and slows itself down when it gets too hot. This
//! file reads every light and every sensor the kernel lists.
//!
//! A light whose name holds a `:` (`mmc0::`, `input3::capslock`, the
//! kernel's "device:colour:function" names) is listed by name only: a
//! declaration's `*` stands for one plain name, so wick never reads a file
//! through such a name.
//!
//! Expert terms: the LED class (`/sys/class/leds/<name>/brightness`, `0`
//! is off; `trigger`, the active trigger in brackets; Linux
//! Documentation/leds/leds-class.rst) and thermal zones
//! (`/sys/class/thermal/thermal_zone<N>/type` and `temp`, "Unit:
//! millidegree Celsius", Documentation/ABI/testing/sysfs-class-thermal).

use wick_core::{Allow, Answers, Look};

use super::kernel_files::{number, one_name, one_value, why_not};
use crate::net::safe_name;

/// The lights' folder, listed.
pub const READ_LED_LIST: Allow = Allow::Program { program: "ls", args: &["-1", "--", LED_FOLDER] };
/// Each light: lit or not.
pub const READ_LED_BRIGHTNESS: Allow = Allow::File { path: "/sys/class/leds/*/brightness" };
/// Each light: what makes it blink.
pub const READ_LED_TRIGGER: Allow = Allow::File { path: "/sys/class/leds/*/trigger" };
/// The sensors' folder, listed.
pub const READ_THERMAL_LIST: Allow = Allow::Program { program: "ls", args: &["-1", "--", THERMAL_FOLDER] };
/// Each sensor: what it measures.
pub const READ_THERMAL_TYPE: Allow = Allow::File { path: "/sys/class/thermal/*/type" };
/// Each sensor: how hot, in thousandths of a degree Celsius.
pub const READ_THERMAL_TEMP: Allow = Allow::File { path: "/sys/class/thermal/*/temp" };

/// Where Linux lists the lights.
pub const LED_FOLDER: &str = "/sys/class/leds";
/// Where Linux lists the heat sensors (thermal zones) and fans.
pub const THERMAL_FOLDER: &str = "/sys/class/thermal";

/// The start of every heat sensor's name in its folder.
const ZONE: &str = "thermal_zone";

/// One light.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Led {
    /// `ACT`, `PWR`, `mmc0::`.
    pub name: String,
    /// Lit now, or why it is not known.
    pub lit: Result<bool, String>,
    /// What makes it light up (`mmc0`, `heartbeat`, `default-on`), when
    /// the kernel says.
    pub shows: Option<String>,
}

/// One heat sensor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sensor {
    /// `thermal_zone0`.
    pub zone: String,
    /// What it measures, in the driver's words (`cpu-thermal`).
    pub kind: Option<String>,
    /// How hot, in thousandths of a degree Celsius, or why it is not known.
    pub millicelsius: Result<i32, String>,
}

/// The two folder listings, asked in the first round.
pub fn looks() -> Vec<Look> {
    vec![list(LED_FOLDER), list(THERMAL_FOLDER)]
}

fn list(folder: &str) -> Look {
    Look::command("ls", &["-1", "--", folder])
}

fn file(folder: &str, name: &str, leaf: &str) -> Look {
    Look::file(&format!("{folder}/{name}/{leaf}"))
}

/// The names a listing gave, or why there is none.
fn names(answers: &Answers, folder: &str) -> Result<Vec<String>, String> {
    let listed = answers.text(&list(folder)).ok_or_else(|| why_not(answers, &list(folder)))?;
    Ok(listed.lines().map(str::trim).filter(|name| !name.is_empty()).map(safe_name).collect())
}

/// Each light's and each sensor's files, once the folders were listed.
pub fn follow_ups(answers: &Answers) -> Vec<Look> {
    let leds = names(answers, LED_FOLDER).unwrap_or_default();
    let mut looks: Vec<Look> = leds
        .iter()
        .filter(|name| one_name(name))
        .flat_map(|name| [file(LED_FOLDER, name, "brightness"), file(LED_FOLDER, name, "trigger")])
        .collect();
    let zones = names(answers, THERMAL_FOLDER).unwrap_or_default();
    looks.extend(
        zones
            .iter()
            .filter(|name| name.starts_with(ZONE) && one_name(name))
            .flat_map(|name| [file(THERMAL_FOLDER, name, "type"), file(THERMAL_FOLDER, name, "temp")]),
    );
    looks
}

/// The lights.
///
/// # Errors
///
/// Why the lights' folder could not be listed.
pub fn read_leds(answers: &Answers) -> Result<Vec<Led>, String> {
    let leds = names(answers, LED_FOLDER)?;
    Ok(leds
        .into_iter()
        .map(|name| {
            if !one_name(&name) {
                let why = "its name is not one plain name, so wick reads none of its files".to_string();
                return Led { name, lit: Err(why), shows: None };
            }
            let brightness = file(LED_FOLDER, &name, "brightness");
            let lit = answers.text(&brightness).and_then(number).map(|n| n > 0).ok_or_else(|| why_not(answers, &brightness));
            let shows = answers.text(&file(LED_FOLDER, &name, "trigger")).and_then(active_trigger);
            Led { name, lit, shows }
        })
        .collect())
}

/// The heat sensors.
///
/// # Errors
///
/// Why the sensors' folder could not be listed.
pub fn read_sensors(answers: &Answers) -> Result<Vec<Sensor>, String> {
    let zones = names(answers, THERMAL_FOLDER)?;
    Ok(zones
        .into_iter()
        .filter(|name| name.starts_with(ZONE) && one_name(name))
        .map(|zone| {
            let temp = file(THERMAL_FOLDER, &zone, "temp");
            let millicelsius = match answers.text(&temp).and_then(number) {
                Some(milli) => i32::try_from(milli).map_err(|_| format!("the kernel said {milli}, not a temperature")),
                None => Err(why_not(answers, &temp)),
            };
            let kind = answers.text(&file(THERMAL_FOLDER, &zone, "type")).and_then(one_value);
            Sensor { zone, kind, millicelsius }
        })
        .collect())
}

/// The trigger in brackets: `none [mmc0] timer` is `mmc0`.
fn active_trigger(text: &str) -> Option<String> {
    let inside = text.split_once('[')?.1.split_once(']')?.0;
    one_value(inside)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::Answer;

    /// Written from documentation, not recorded: a Raspberry Pi 4's lights
    /// and sensor, in the kernel's shapes (leds-class.rst; the light labels
    /// "PWR" from bcm2711-rpi-4-b.dts and "ACT" as the Pi 5's dts names it,
    /// raspberrypi/linux rpi-6.12.y; the thermal zone `cpu-thermal`,
    /// bcm283x.dtsi; temp in millidegrees, sysfs-class-thermal). The
    /// brightness and trigger values are made up.
    fn pi_answers() -> Answers {
        let mut answers = Answers::new();
        let text = |answers: &mut Answers, look: Look, text: &str| answers.insert(look, Answer::Text(text.into()));
        text(&mut answers, list(LED_FOLDER), "ACT\nPWR\nmmc0::\n");
        text(&mut answers, file(LED_FOLDER, "ACT", "brightness"), "0\n");
        text(&mut answers, file(LED_FOLDER, "ACT", "trigger"), "none rc-feedback [mmc0] timer heartbeat\n");
        text(&mut answers, file(LED_FOLDER, "PWR", "brightness"), "255\n");
        text(&mut answers, file(LED_FOLDER, "PWR", "trigger"), "none [default-on] timer\n");
        text(&mut answers, list(THERMAL_FOLDER), "cooling_device0\nthermal_zone0\n");
        text(&mut answers, file(THERMAL_FOLDER, "thermal_zone0", "type"), "cpu-thermal\n");
        text(&mut answers, file(THERMAL_FOLDER, "thermal_zone0", "temp"), "48312\n");
        answers
    }

    #[test]
    fn each_light_says_whether_it_is_lit_and_what_makes_it_blink() {
        let leds = match read_leds(&pi_answers()) {
            Ok(leds) => leds,
            Err(why) => panic!("{why}"),
        };
        let shown: Vec<(&str, Result<bool, String>, Option<&str>)> =
            leds.iter().map(|l| (l.name.as_str(), l.lit.clone(), l.shows.as_deref())).collect();
        assert_eq!(shown[0], ("ACT", Ok(false), Some("mmc0")));
        assert_eq!(shown[1], ("PWR", Ok(true), Some("default-on")));
        assert!(matches!(&shown[2], ("mmc0::", Err(why), None) if why.contains("one plain name")));
    }

    #[test]
    fn each_sensor_says_how_hot_in_thousandths_of_a_degree() {
        let sensors = read_sensors(&pi_answers());
        let expected = Sensor { zone: "thermal_zone0".into(), kind: Some("cpu-thermal".into()), millicelsius: Ok(48_312) };
        assert_eq!(sensors, Ok(vec![expected]), "a fan (cooling_device0) is not a sensor");
    }

    #[test]
    fn a_light_with_a_colon_in_its_name_is_never_read_through_it() {
        let asked = follow_ups(&pi_answers());
        assert_eq!(asked.len(), 6, "two lights and one sensor, two files each");
        assert!(asked.iter().all(|look| !look.shown().contains("mmc0::")));
    }

    #[test]
    fn an_unreadable_sensor_is_a_reason_never_a_zero() {
        let mut answers = pi_answers();
        answers.insert(file(THERMAL_FOLDER, "thermal_zone0", "temp"), Answer::Failed("Invalid argument".into()));
        let sensors = read_sensors(&answers);
        assert!(
            matches!(&sensors, Ok(list) if matches!(&list[0].millicelsius, Err(why) if why.contains("Invalid argument"))),
            "{sensors:?}"
        );
        assert!(matches!(read_leds(&Answers::new()), Err(why) if why.contains("ls -1 -- /sys/class/leds")));
    }
}
