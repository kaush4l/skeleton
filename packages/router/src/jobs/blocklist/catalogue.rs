//! The catalogue: every list of names the Blocklist page offers, as data.
//!
//! In plain words: people around the world keep lists of names that serve
//! ads, spread malware, steal passwords, sell fake goods, show adult
//! pictures or run gambling. This file is the shelf they sit on: for each
//! list, who keeps it, where it lives, what its lines look like, how big it
//! usually is, and the licence its authors give it. Nothing here is on by
//! default, and no list is part of the program: the router downloads one
//! only when the owner chooses it and approves the plan.
//!
//! A list is offered only when its licence lets a person use it on their
//! own home network (checked 2026-12-01, each with its source in
//! `docs/manual/blocklist.md`). Lists the shield looked at and left out, and
//! why (a key is now needed, millions of names, terms that forbid it), are
//! in the same chapter and in `docs/judging/swarm-shield.md`.
//!
//! Each list's whole download command is written out in the way's
//! declaration ([`super::dnsmasq_hosts::WAY`]), so these addresses are the
//! only ones a plan can fetch.
//!
//! Expert terms: DNS blocklists (RPZ-style feeds without RPZ), hosts format
//! (hosts(5)), wildcard domain lists (a name covers its subtree), CIS
//! Controls v8 safeguard 9.2 ("Use DNS filtering services").

/// One list the owner may choose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct List {
    /// The settings name: `stevenblack`.
    pub id: &'static str,
    /// The form key of its toggle: `list_stevenblack`.
    pub key: &'static str,
    pub title: &'static str,
    /// What it blocks, as the form names it ("Ads and trackers (large
    /// list)"): the keeper's own name stays in [`List::title`], in the
    /// detail.
    pub plain: &'static str,
    /// What it blocks, for the Shield view.
    pub kind: Kind,
    /// Who keeps it.
    pub maintainer: &'static str,
    /// Its licence and terms, as its authors state them (checked
    /// 2026-12-01; see the guide).
    pub licence: &'static str,
    pub url: &'static str,
    /// Its host, which is never blocked (the list must stay fetchable).
    pub host: &'static str,
    /// Where the download goes (nothing reads it until it is checked).
    pub download: &'static str,
    /// What its lines look like.
    pub format: &'static str,
    /// What one of its names blocks.
    pub matches: Matches,
    /// How many names it held when checked (2026-12-01), so the owner can
    /// tell before choosing whether it fits [`super::MOST_NAMES`].
    pub typical_names: u32,
    /// How big its download was then, in KiB (1024 bytes).
    pub typical_kib: u32,
}

/// What a list is for. The Shield view groups the chosen lists by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Ads and trackers (and, on the broad lists, some malware too).
    Ads,
    /// Sites that steal passwords or spread malware.
    Threats,
    /// Scams and fake shops.
    Scams,
    /// Adult sites.
    Adult,
    /// Gambling.
    Gambling,
    /// The servers devices use to skip the router's name server (DNS over
    /// HTTPS and TLS).
    EncryptedDns,
}

impl Kind {
    pub const ALL: [Kind; 6] = [Kind::Ads, Kind::Threats, Kind::Scams, Kind::Adult, Kind::Gambling, Kind::EncryptedDns];

    /// In plain words: "ads and trackers".
    pub fn words(self) -> &'static str {
        match self {
            Kind::Ads => "ads and trackers",
            Kind::Threats => "phishing and malware",
            Kind::Scams => "scams and fake shops",
            Kind::Adult => "adult sites",
            Kind::Gambling => "gambling",
            Kind::EncryptedDns => "encrypted DNS servers (a way around the blocklist)",
        }
    }
}

/// What one name on a list blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Matches {
    /// That name only (hosts lists: `0.0.0.0 ads.example.com`, and plain
    /// lists that write every name out).
    Exactly,
    /// That name and every name under it (wildcard lists, OISD's
    /// "domainswild2" and Hagezi's "wildcard" formats).
    AndBelow,
}

pub const STEVENBLACK_URL: &str = "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts";
pub const OISD_SMALL_URL: &str = "https://small.oisd.nl/domainswild2";
pub const HAGEZI_LIGHT_URL: &str = "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/light-onlydomains.txt";
pub const PHISHING_ARMY_URL: &str = "https://phishing.army/download/phishing-army-domains.txt";
pub const HAGEZI_FAKE_URL: &str = "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/fake-onlydomains.txt";
pub const OISD_NSFW_SMALL_URL: &str = "https://nsfw-small.oisd.nl/domainswild2";
pub const HAGEZI_GAMBLING_MINI_URL: &str =
    "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/gambling.mini-onlydomains.txt";
pub const HAGEZI_DOH_URL: &str = "https://cdn.jsdelivr.net/gh/hagezi/dns-blocklists@latest/wildcard/doh-onlydomains.txt";

/// Hagezi's licence, the same for every one of its lists.
const HAGEZI_LICENCE: &str = "GPL-3.0 (the repository's LICENSE, linked from every list's header)";
/// OISD's licence, the same for both of its lists here.
const OISD_LICENCE: &str = "GPL-3.0 (linked from the list's own header; the web site states no other terms)";
/// Who keeps Hagezi's lists.
const HAGEZI: &str = "HaGeZi (github.com/hagezi/dns-blocklists)";
/// Who keeps OISD's lists (named in each list's header).
const OISD: &str = "Stephan van Ruth (oisd.nl)";

pub const STEVENBLACK: List = List {
    id: "stevenblack",
    key: "list_stevenblack",
    title: "StevenBlack unified hosts (ads and malware)",
    plain: "Ads, trackers and malware (large list)",
    kind: Kind::Ads,
    maintainer: "Steven Black (github.com/StevenBlack/hosts)",
    licence: "MIT for the repository; it merges lists that keep their own terms, some of them for non-commercial use only",
    url: STEVENBLACK_URL,
    host: "raw.githubusercontent.com",
    download: "/var/lib/wick-blocklist/stevenblack.download",
    format: "hosts (0.0.0.0 name)",
    matches: Matches::Exactly,
    typical_names: 80_616,
    typical_kib: 2_403,
};

pub const OISD_SMALL: List = List {
    id: "oisd-small",
    key: "list_oisd_small",
    title: "OISD small",
    plain: "Ads and trackers (small list)",
    kind: Kind::Ads,
    maintainer: OISD,
    licence: OISD_LICENCE,
    url: OISD_SMALL_URL,
    host: "small.oisd.nl",
    download: "/var/lib/wick-blocklist/oisd-small.download",
    format: "wildcard domains (a name and everything under it)",
    matches: Matches::AndBelow,
    typical_names: 63_734,
    typical_kib: 1_220,
};

pub const HAGEZI_LIGHT: List = List {
    id: "hagezi-light",
    key: "list_hagezi_light",
    title: "Hagezi Light",
    plain: "Ads and trackers (light list)",
    kind: Kind::Ads,
    maintainer: HAGEZI,
    licence: HAGEZI_LICENCE,
    url: HAGEZI_LIGHT_URL,
    host: "cdn.jsdelivr.net",
    download: "/var/lib/wick-blocklist/hagezi-light.download",
    format: "wildcard domains (a name and everything under it)",
    matches: Matches::AndBelow,
    typical_names: 80_907,
    typical_kib: 1_600,
};

pub const PHISHING_ARMY: List = List {
    id: "phishing-army",
    key: "list_phishing_army",
    title: "Phishing Army (phishing sites)",
    plain: "Phishing sites",
    kind: Kind::Threats,
    maintainer: "Phishing Army, a community project (phishing.army)",
    licence: "free to use, with no added restriction for people or organisations (its Usage and licensing page); it is built from PhishTank, OpenPhish, CERT.PL and others, whose own terms may differ for commercial use; its generator is GPL-3.0",
    url: PHISHING_ARMY_URL,
    host: "phishing.army",
    download: "/var/lib/wick-blocklist/phishing-army.download",
    format: "plain domains, every name written out (one per line)",
    matches: Matches::Exactly,
    typical_names: 146_966,
    typical_kib: 3_123,
};

pub const HAGEZI_FAKE: List = List {
    id: "hagezi-fake",
    key: "list_hagezi_fake",
    title: "Hagezi Fake (scams and fake shops)",
    plain: "Scams and fake shops",
    kind: Kind::Scams,
    maintainer: HAGEZI,
    licence: HAGEZI_LICENCE,
    url: HAGEZI_FAKE_URL,
    host: "cdn.jsdelivr.net",
    download: "/var/lib/wick-blocklist/hagezi-fake.download",
    format: "wildcard domains (a name and everything under it)",
    matches: Matches::AndBelow,
    typical_names: 10_717,
    typical_kib: 184,
};

pub const OISD_NSFW_SMALL: List = List {
    id: "oisd-nsfw-small",
    key: "list_oisd_nsfw_small",
    title: "OISD NSFW small (adult sites)",
    plain: "Adult sites",
    kind: Kind::Adult,
    maintainer: OISD,
    licence: OISD_LICENCE,
    url: OISD_NSFW_SMALL_URL,
    host: "nsfw-small.oisd.nl",
    download: "/var/lib/wick-blocklist/oisd-nsfw-small.download",
    format: "wildcard domains (a name and everything under it)",
    matches: Matches::AndBelow,
    typical_names: 17_343,
    typical_kib: 243,
};

pub const HAGEZI_GAMBLING_MINI: List = List {
    id: "hagezi-gambling-mini",
    key: "list_hagezi_gambling_mini",
    title: "Hagezi Gambling mini",
    plain: "Gambling sites",
    kind: Kind::Gambling,
    maintainer: HAGEZI,
    licence: HAGEZI_LICENCE,
    url: HAGEZI_GAMBLING_MINI_URL,
    host: "cdn.jsdelivr.net",
    download: "/var/lib/wick-blocklist/hagezi-gambling-mini.download",
    format: "wildcard domains (a name and everything under it)",
    matches: Matches::AndBelow,
    typical_names: 54_164,
    typical_kib: 931,
};

pub const HAGEZI_DOH: List = List {
    id: "hagezi-doh",
    key: "list_hagezi_doh",
    title: "Hagezi Encrypted DNS servers (DoH bypass)",
    plain: "Ways around this filter (encrypted DNS servers)",
    kind: Kind::EncryptedDns,
    maintainer: HAGEZI,
    licence: HAGEZI_LICENCE,
    url: HAGEZI_DOH_URL,
    host: "cdn.jsdelivr.net",
    download: "/var/lib/wick-blocklist/hagezi-doh.download",
    format: "wildcard domains (a name and everything under it)",
    matches: Matches::AndBelow,
    typical_names: 3_609,
    typical_kib: 70,
};

/// The lists this page offers, in the order it shows them. None is on by
/// default.
pub const CATALOGUE: &[List] =
    &[STEVENBLACK, OISD_SMALL, HAGEZI_LIGHT, PHISHING_ARMY, HAGEZI_FAKE, OISD_NSFW_SMALL, HAGEZI_GAMBLING_MINI, HAGEZI_DOH];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_list_downloads_over_https_into_its_own_file_and_says_who_keeps_it() {
        for list in CATALOGUE {
            assert!(list.url.starts_with(&format!("https://{}/", list.host)), "{}", list.id);
            assert_eq!(list.download, format!("/var/lib/wick-blocklist/{}.download", list.id));
            assert_eq!(list.key, format!("list_{}", list.id.replace('-', "_")));
            assert!(!list.maintainer.is_empty() && !list.licence.is_empty() && list.typical_names > 0, "{}", list.id);
        }
    }

    #[test]
    fn ids_and_addresses_are_each_used_once() {
        for (index, list) in CATALOGUE.iter().enumerate() {
            assert!(!CATALOGUE[..index].iter().any(|other| other.id == list.id || other.url == list.url), "{}", list.id);
        }
    }

    #[test]
    fn every_kind_has_a_list_to_choose() {
        for kind in Kind::ALL {
            assert!(CATALOGUE.iter().any(|l| l.kind == kind), "{}", kind.words());
        }
    }
}
