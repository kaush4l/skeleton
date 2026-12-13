//! Drop-in: bringing an owner's settings across from the firmware a router
//! ran before (architecture A146). Today one firmware: DD-WRT.
//!
//! The idea in plain words: DD-WRT wrote down every setting as a name and a
//! value ("the Wi-Fi is called Home", "lend addresses from .100"). This
//! module reads those notes and writes each one into the matching blank on
//! a wick job's own form, the same blanks a person fills in on the job's
//! page. It never changes the router: the server turns each job's filled
//! form into that job's plan, and the owner reads every plan before it can
//! run (never applied unseen).
//!
//! - [`nvram`]: reads DD-WRT's settings, either form (`nvram show` text, or
//!   the `nvrambak.bin` backup file).
//! - [`dd_wrt`]: what each DD-WRT setting means in wick: which job, which
//!   setting, which value, or why it is left out.
//! - [`uci`] and [`openwrt`]: the same for OpenWrt's settings, as
//!   `uci export` prints them (a first part: features 12.9, F-61).
//! - This file: what an import is ([`Import`]): per job the settings it
//!   would change ([`JobImport`]), and every DD-WRT setting left out with
//!   why ([`LeftOut`]); and [`JobImport::fit`], which checks the values
//!   against the job's form as this router shows it now.
//!
//! The rules it keeps:
//!
//! - **Through each job's own form.** An import is `key = value` pairs for
//!   a job's fields, exactly what the job's page sends. The job reads them
//!   into its own settings type and checks them (`Job::take`,
//!   `Job::check`); nothing here builds another job's settings, so no job's
//!   settings are read by anyone but the job (A23), and this module
//!   imports no job (A33): it names jobs by id, and the registry
//!   ([`crate::registry`]) is how its tests and the server find them.
//! - **Secrets stay hidden.** A Wi-Fi password or a provider login is a
//!   [`Setting`] marked secret: [`Setting::shown`] gives "(hidden)" and
//!   `{:?}` never prints it. The admin password is never imported.
//! - **Nothing is guessed.** A value DD-WRT's public descriptions do not
//!   pin down (a field whose format changed between builds and cannot be
//!   told apart) is left out with why, never filled in.

pub mod countries;
pub mod dd_wrt;
pub mod nvram;
pub mod openwrt;
pub mod uci;

use std::collections::BTreeSet;
use std::fmt;

use wick_core::Field;

/// This file, for the lifecycle view.
pub const SOURCE: &str = file!();

/// What a secret value is shown as, on every page and in every answer.
pub const HIDDEN: &str = "(hidden)";

/// One setting for one job's form: the field's key, the value, the DD-WRT
/// names it came from, whether it is a secret, and whether the job takes a
/// change of it only on its own (a Wi-Fi country).
#[derive(Clone, PartialEq, Eq)]
pub struct Setting {
    key: &'static str,
    value: String,
    secret: bool,
    alone: bool,
    from: Vec<String>,
}

impl Setting {
    pub fn plain<S: AsRef<str>>(key: &'static str, value: impl Into<String>, from: &[S]) -> Setting {
        Setting { key, value: value.into(), secret: false, alone: false, from: from.iter().map(|f| f.as_ref().to_string()).collect() }
    }

    pub fn secret<S: AsRef<str>>(key: &'static str, value: impl Into<String>, from: &[S]) -> Setting {
        Setting { secret: true, ..Setting::plain(key, value, from) }
    }

    /// The job takes a new value of this setting only in a plan of its own
    /// (the wireless job's country: the radio learns a country's channels
    /// only once it follows it). [`JobImport::fit`] then proposes it alone.
    pub fn on_its_own(self) -> Setting {
        Setting { alone: true, ..self }
    }

    /// The field's key on the job's form (`name`, `password`).
    pub fn key(&self) -> &'static str {
        self.key
    }

    /// The value as a page shows it: [`HIDDEN`] for a secret.
    pub fn shown(&self) -> String {
        if self.secret {
            HIDDEN.to_string()
        } else {
            self.value.clone()
        }
    }

    pub fn is_secret(&self) -> bool {
        self.secret
    }

    pub fn is_on_its_own(&self) -> bool {
        self.alone
    }

    /// The DD-WRT names this value was read from (`wlan0_ssid`).
    pub fn from(&self) -> &[String] {
        &self.from
    }
}

/// A secret is never printed, not even in a test failure.
impl fmt::Debug for Setting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}={} (from {})", self.key, self.shown(), self.from.join(", "))
    }
}

/// One job's part of an import: the settings for its form, and the job
/// whose imported plan must be kept before these can be checked, if any.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobImport {
    pub job: &'static str,
    pub settings: Vec<Setting>,
    pub after: Option<After>,
}

/// This part was read against another job's imported value (the address
/// pool against DD-WRT's home network), so it can be checked only once
/// that job's plan is kept: `job` is that job, `why` says so in words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct After {
    pub job: &'static str,
    pub why: String,
}

/// A DD-WRT setting that does not come across, and why, in plain words.
/// `key` is DD-WRT's name (or names, joined with ", "). Never a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub key: String,
    pub why: String,
}

impl LeftOut {
    pub fn new(key: impl Into<String>, why: impl Into<String>) -> LeftOut {
        LeftOut { key: key.into(), why: why.into() }
    }
}

/// What reading a DD-WRT router's settings gives.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Import {
    /// Each job with settings to change, in the order to apply them
    /// ([`dd_wrt::ORDER`]).
    pub jobs: Vec<JobImport>,
    /// Settings the owner should know did not come across, and why.
    pub left_out: Vec<LeftOut>,
    /// Settings read that need nothing in wick (a feature that was off, a
    /// count of rows on DD-WRT's page), and why.
    pub understood: Vec<LeftOut>,
    /// Names that describe the old router's hardware or firmware (radio
    /// calibration, its own hardware addresses, the build): never settings.
    pub hardware: Vec<String>,
    /// Names the importer has no rule for. Most are DD-WRT's own defaults.
    pub not_read: Vec<String>,
    /// What could not be read from the file, and other plain notes.
    pub notes: Vec<String>,
}

impl Import {
    /// The settings for one job, if it has any.
    pub fn job(&self, job: &str) -> Option<&JobImport> {
        self.jobs.iter().find(|j| j.job == job)
    }
}

/// A job's settings checked against its form as this router shows it now.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Fit {
    /// `key = value` pairs to propose, tidied by each field.
    pub typed: Vec<(String, String)>,
    /// Labels of settings that already have this value: nothing to change.
    pub same: Vec<String>,
    /// Settings the form here does not take, and why.
    pub refused: Vec<LeftOut>,
}

/// The pairs may hold a password: show only the keys.
impl fmt::Debug for Fit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let keys: Vec<&str> = self.typed.iter().map(|(k, _)| k.as_str()).collect();
        write!(f, "Fit {{ typed: {keys:?}, same: {:?}, refused: {:?} }}", self.same, self.refused)
    }
}

impl JobImport {
    /// Check each setting against the job's form (`fields`, from the job's
    /// concept after a look, so a way's own fields are there): a key the
    /// form does not have here, or a value its field does not take, is
    /// refused with why; a value the field already holds is "same" (a
    /// secret is never "same": its current value is never shown). A setting
    /// that changes only on its own ([`Setting::on_its_own`]) and has a new
    /// value is proposed alone; the others wait, said as one line.
    pub fn fit(&self, fields: &[Field]) -> Fit {
        let fit = fit_settings(self.job, &self.settings, fields);
        let changing_alone = self.settings.iter().find(|s| s.alone && fit.typed.iter().any(|(key, _)| key == s.key));
        let Some(alone) = changing_alone else { return fit };
        let label = fields.iter().find(|f| f.key == alone.key).map_or(alone.key, |f| f.label.as_str());
        let mut fit = fit_settings(self.job, std::slice::from_ref(alone), fields);
        let rest: Vec<&Setting> = self.settings.iter().filter(|s| s.key != alone.key).collect();
        let why = format!(
            "these wait: the {} changes first, in a plan of its own, as this router's {} page asks. Keep that plan, then bring the file again for the rest.",
            label.to_lowercase(),
            self.job
        );
        fit.refused.extend(waiting(&rest, why));
        fit
    }

    /// [`JobImport::fit`], in the import's order: when this part comes
    /// [`After`] a job whose plan this import changes (`changed` holds the
    /// jobs fitted before with something to propose), nothing is proposed
    /// and every setting waits, with why. The server calls it once per
    /// part, in order, with one `changed` for the whole import.
    pub fn fit_after(&self, fields: &[Field], changed: &mut BTreeSet<&'static str>) -> Fit {
        let fit = match &self.after {
            Some(after) if changed.contains(after.job) => Fit {
                refused: waiting(&self.settings.iter().collect::<Vec<_>>(), after.why.clone()).into_iter().collect(),
                ..Fit::default()
            },
            _ => self.fit(fields),
        };
        if !fit.typed.is_empty() {
            changed.insert(self.job);
        }
        fit
    }
}

/// Why a part waits for the Home network plan: its addresses are on the old
/// router's home network `home` (`firmware` is DD-WRT or OpenWrt).
pub(crate) fn after_home_network(firmware: &str, home: &str) -> String {
    format!(
        "ready after the Home network plan: these addresses are on {firmware}'s home network {home}, and this router checks them against the home network it has now. Keep the Home network plan, then bring the file again; they are checked against {home} then."
    )
}

/// The settings that wait for another plan, as one line naming every DD-WRT
/// name they came from; `None` when there are none.
fn waiting(settings: &[&Setting], why: String) -> Option<LeftOut> {
    let mut names: Vec<&str> = Vec::new();
    for name in settings.iter().flat_map(|s| s.from.iter()) {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    (!settings.is_empty()).then(|| LeftOut::new(names.join(", "), why))
}

fn fit_settings(job: &str, settings: &[Setting], fields: &[Field]) -> Fit {
    let mut fit = Fit::default();
    for setting in settings {
        let from = setting.from.join(", ");
        let Some(field) = fields.iter().find(|f| f.key == setting.key) else {
            fit.refused.push(LeftOut::new(
                from,
                format!("this router's {job} page has no \"{}\" setting now (the way that has it is not offered here).", setting.key),
            ));
            continue;
        };
        match field.accept(&setting.value) {
            Err(problem) => fit.refused.push(LeftOut::new(from, problem.says)),
            Ok(tidy) if !field.is_secret() && tidy == field.value => fit.same.push(field.label.clone()),
            Ok(tidy) => fit.typed.push((setting.key.to_string(), tidy)),
        }
    }
    fit
}

#[cfg(test)]
mod tests {
    use super::*;
    use wick_core::FieldKind;

    fn field(key: &str, kind: FieldKind, value: &str) -> Field {
        Field::new(key, key, "", "", kind, value)
    }

    #[test]
    fn a_secret_is_hidden_wherever_it_is_shown() {
        let s = Setting::secret("password", "hunter22hunter", &["wlan0_wpa_psk"]);
        assert_eq!(s.shown(), HIDDEN);
        assert!(!format!("{s:?}").contains("hunter"));
        assert!(format!("{s:?}").contains("wlan0_wpa_psk"));
    }

    #[test]
    fn fitting_takes_what_the_form_takes_and_says_why_for_the_rest() {
        let job = JobImport {
            job: "wireless-network",
            after: None,
            settings: vec![
                Setting::plain("name", "Home", &["wlan0_ssid"]),
                Setting::plain("channel", "36", &["wlan0_channel"]),
                Setting::plain("width", "160", &["wlan0_channelbw"]),
                Setting::secret("password", "a-long-pass-phrase", &["wlan0_wpa_psk"]),
                Setting::plain("country", "US", &["wlan0_regdomain"]),
            ],
        };
        let fields = [
            field("name", FieldKind::Text { max_len: 32 }, "Wick"),
            field("channel", FieldKind::Choice { options: vec![wick_core::Choice::new("36", "36")] }, "36"),
            field("width", FieldKind::Choice { options: vec![wick_core::Choice::new("80", "80")] }, "80"),
            field("password", FieldKind::Secret { max_len: 63 }, ""),
        ];
        let fit = job.fit(&fields);
        assert_eq!(fit.typed, [("name".to_string(), "Home".to_string()), ("password".to_string(), "a-long-pass-phrase".to_string())]);
        assert_eq!(fit.same, ["channel"]);
        assert_eq!(fit.refused.len(), 2);
        assert!(fit.refused.iter().any(|r| r.key == "wlan0_channelbw"));
        assert!(fit.refused.iter().any(|r| r.key == "wlan0_regdomain" && r.why.contains("no \"country\" setting")));
        assert!(!format!("{fit:?}").contains("a-long-pass"), "a fit's debug shows keys only");
    }

    /// K-43: a new country goes in a plan of its own, the rest of the Wi-Fi
    /// waits with why; the same country lets the rest through now.
    #[test]
    fn a_setting_that_changes_on_its_own_is_proposed_alone_and_the_rest_wait() {
        let job = JobImport {
            job: "wireless-network",
            after: None,
            settings: vec![
                Setting::plain("name", "Home", &["wlan1_ssid"]),
                Setting::plain("channel", "13", &["wlan1_channel"]),
                Setting::plain("country", "DE", &["wlan0_regdomain"]).on_its_own(),
            ],
        };
        let fields = |country: &str| {
            [
                field("name", FieldKind::Text { max_len: 32 }, "Wick"),
                field("channel", FieldKind::Choice { options: vec![wick_core::Choice::new("6", "6")] }, "6"),
                Field::new("country", "Country", "", "", FieldKind::Text { max_len: 2 }, country),
            ]
        };
        let fit = job.fit(&fields("US"));
        assert_eq!(fit.typed, [("country".to_string(), "DE".to_string())]);
        assert_eq!(fit.refused.len(), 1, "one line for what waits: {fit:?}");
        assert_eq!(fit.refused[0].key, "wlan1_ssid, wlan1_channel");
        assert!(fit.refused[0].why.contains("the country changes first"));
        let fit = job.fit(&fields("DE"));
        assert_eq!(fit.typed, [("name".to_string(), "Home".to_string())]);
        assert_eq!(fit.same, ["Country"]);
        assert!(fit.refused.iter().any(|r| r.key == "wlan1_channel"), "channel 13 is judged by the form as it is");
    }

    /// NET-25: a part that comes after another job's plan waits while that
    /// plan changes something, and is fitted as usual when it does not.
    #[test]
    fn a_part_after_another_jobs_plan_waits_only_while_that_plan_changes_something() {
        let pool = JobImport {
            job: "address-pool",
            settings: vec![Setting::plain("first", "192.168.50.100", &["dhcp_start", "lan_ipaddr"])],
            after: Some(After { job: "home-network", why: "ready after the Home network plan".into() }),
        };
        let fields = [field("first", FieldKind::Text { max_len: 15 }, "10.77.0.100")];
        let mut changed = BTreeSet::from(["home-network"]);
        let fit = pool.fit_after(&fields, &mut changed);
        assert!(fit.typed.is_empty() && fit.same.is_empty());
        assert_eq!(fit.refused, [LeftOut::new("dhcp_start, lan_ipaddr", "ready after the Home network plan")]);
        assert!(!changed.contains("address-pool"), "a part that waits changes nothing");
        let mut nothing_before = BTreeSet::new();
        let fit = pool.fit_after(&fields, &mut nothing_before);
        assert_eq!(fit.typed, [("first".to_string(), "192.168.50.100".to_string())]);
        assert!(nothing_before.contains("address-pool"));
    }
}
