//! System lists (time zones, locales, keyboard layouts) and location detection.
//! The sources are the same files that armbian-firstlogin uses.

use std::collections::BTreeSet;
use std::fs;
use std::process::Command;

/// One entry of a list: the value to write, and the text to show.
#[derive(Clone, Debug)]
pub struct Item {
    pub value: String,
    pub label: String,
    /// ISO 3166 country codes that use this entry.
    pub countries: Vec<String>,
}

/// Time zones from zone1970.tab and zone.tab, with their countries. UTC is added.
/// zone.tab has the zone of each country (Europe/Ljubljana), zone1970.tab only the main ones.
pub fn timezones() -> Vec<Item> {
    let mut items: Vec<Item> = vec![Item { value: "UTC".into(), label: "UTC".into(), countries: vec![] }];
    for file in ["/usr/share/zoneinfo/zone1970.tab", "/usr/share/zoneinfo/zone.tab"] {
        let text = fs::read_to_string(file).unwrap_or_default();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<&str> = line.split('\t').collect();
            if f.len() < 3 {
                continue;
            }
            let cc: Vec<String> = f[0].split(',').map(String::from).collect();
            match items.iter_mut().find(|i| i.value == f[2]) {
                Some(i) => i.countries.extend(cc),
                None => items.push(Item { value: f[2].into(), label: f[2].replace('_', " "), countries: cc }),
            }
        }
    }
    items.sort_by(|a, b| a.label.cmp(&b.label));
    items
}

/// A tzdata zone name: relative, no "." or "..", a file under /usr/share/zoneinfo.
/// The name can come from a location service.
fn known_timezone(tz: &str) -> bool {
    use std::path::{Component, Path};
    let path = Path::new(tz);
    !tz.is_empty()
        && tz.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_+-".contains(&b))
        && path.components().all(|c| matches!(c, Component::Normal(_)))
        && within_zoneinfo(path)
        && is_tzif(&Path::new("/usr/share/zoneinfo").join(path))
}

/// Compiled zone data, not a text file such as leapseconds.
fn is_tzif(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut magic = [0u8; 4];
    fs::File::open(path).and_then(|mut f| f.read_exact(&mut magic)).is_ok() && &magic == b"TZif"
}

/// Links in the name point inside zoneinfo, and so does the resolved file.
/// Debian has localtime -> /etc/localtime.
fn within_zoneinfo(path: &std::path::Path) -> bool {
    let base = std::path::Path::new("/usr/share/zoneinfo");
    let Ok(real_base) = std::fs::canonicalize(base) else { return false };
    let mut cur = base.to_path_buf();
    for part in path.components() {
        cur.push(part);
        if let Ok(target) = std::fs::read_link(&cur) {
            if target.is_absolute() && !target.starts_with(base) && !target.starts_with(&real_base) {
                return false;
            }
        }
    }
    std::fs::canonicalize(&cur).is_ok_and(|p| p.starts_with(&real_base))
}

/// Add a zone that the list does not have (an alias such as Etc/UTC), when tzdata knows it.
pub fn add_timezone(items: &mut Vec<Item>, tz: &str) {
    if !items.iter().any(|i| i.value == tz) && known_timezone(tz) {
        items.push(Item { value: tz.into(), label: tz.replace('_', " "), countries: vec![] });
        items.sort_by(|a, b| a.label.cmp(&b.label));
    }
}

/// UTF-8 locales from /usr/share/i18n/SUPPORTED.
pub fn locales() -> Vec<Item> {
    let text = fs::read_to_string("/usr/share/i18n/SUPPORTED").unwrap_or_default();
    let mut seen = BTreeSet::new();
    for line in text.lines() {
        let mut f = line.split_whitespace();
        if let (Some(name), Some("UTF-8")) = (f.next(), f.next()) {
            seen.insert(name.to_string());
        }
    }
    seen.into_iter()
        .map(|name| {
            // ll_CC.UTF-8 or ll_CC@mod: the territory is after "_".
            let cc = name.split(['_', '.', '@']).nth(1).unwrap_or("").to_string();
            Item { label: name.clone(), value: name, countries: vec![cc] }
        })
        .collect()
}

/// Keyboard layouts and variants from the xkb rules. Value: "layout" or "layout:variant".
pub fn keyboards() -> Vec<Item> {
    let text = fs::read_to_string("/usr/share/X11/xkb/rules/evdev.xml").unwrap_or_default();
    // evdev.xml has a DOCTYPE.
    let opt = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let Ok(doc) = roxmltree::Document::parse_with_options(&text, opt) else { return vec![] };
    let child_text = |n: roxmltree::Node, tag: &str| -> String {
        n.children()
            .find(|c| c.has_tag_name("configItem"))
            .and_then(|c| c.children().find(|d| d.has_tag_name(tag)))
            .and_then(|d| d.text())
            .unwrap_or("")
            .to_string()
    };
    let countries = |n: roxmltree::Node| -> Vec<String> {
        n.children()
            .find(|c| c.has_tag_name("configItem"))
            .and_then(|c| c.children().find(|d| d.has_tag_name("countryList")))
            .map(|l| l.children().filter_map(|c| c.text()).map(|t| t.trim().to_uppercase()).filter(|t| !t.is_empty()).collect())
            .unwrap_or_default()
    };
    let mut items = Vec::new();
    for layout in doc.descendants().filter(|n| n.has_tag_name("layout")) {
        let name = child_text(layout, "name");
        let desc = child_text(layout, "description");
        if name.is_empty() {
            continue;
        }
        let cc = countries(layout);
        items.push(Item { value: name.clone(), label: format!("{desc} ({name})"), countries: cc.clone() });
        for variant in layout.descendants().filter(|n| n.has_tag_name("variant")) {
            let v = child_text(variant, "name");
            let vdesc = child_text(variant, "description");
            let mut vcc = countries(variant);
            if vcc.is_empty() {
                vcc = cc.clone();
            }
            items.push(Item { value: format!("{name}:{v}"), label: format!("{vdesc} ({name}:{v})"), countries: vcc });
        }
    }
    items.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    items
}

/// The result of the location lookup.
#[derive(Clone, Debug, Default)]
pub struct Location {
    pub timezone: String,
    pub country_code: String,
}

fn curl(url: &str) -> Option<String> {
    let out = Command::new("curl").args(["--max-time", "5", "-s", url]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

/// Location services, in order: URL, then JSON pointers to the timezone and the country code.
/// Free services rate limit shared public IPs, so the next one is tried. The same list as
/// armbian-firstlogin.
const SERVICES: [(&str, &str, &str); 5] = [
    ("https://ipwhois.app/json/", "/timezone", "/country_code"),
    ("https://ipinfo.io/json", "/timezone", "/country"),
    ("https://ipwho.is/", "/timezone/id", "/country_code"),
    ("https://get.geojs.io/v1/ip/geo.json", "/timezone", "/country_code"),
    ("https://ipapi.co/json/", "/timezone", "/country_code"),
];

/// The location from one service answer. None: no known timezone.
fn parse_location(text: &str, tz: &str, cc: &str) -> Option<Location> {
    let json = serde_json::from_str::<serde_json::Value>(text).ok()?;
    let s = |p: &str| json.pointer(p).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let timezone = s(tz);
    let mut country_code = s(cc);
    if !known_timezone(&timezone) {
        return None;
    }
    if !(country_code.len() == 2 && country_code.bytes().all(|b| b.is_ascii_uppercase())) {
        country_code.clear();
    }
    Some(Location { timezone, country_code })
}

/// `ip route show default` output: a default route on a link that is up.
fn has_default_route(text: &str) -> bool {
    text.lines().any(|l| l.starts_with("default ") && !l.split_whitespace().any(|t| t == "linkdown"))
}

/// A default route, IPv4 or IPv6. Sends nothing to the network.
fn default_route() -> bool {
    ["-4", "-6"].iter().any(|v| {
        let out = Command::new("ip").args([v, "route", "show", "default"]).output();
        out.is_ok_and(|o| has_default_route(&String::from_utf8_lossy(&o.stdout)))
    })
}

/// ipinfo.io for the address, then the location services in order.
/// `lookups`: false asks no server for the network check, a default route is enough.
/// `locate`: false checks only the network and asks no location service.
/// Returns (online, location). Online without a location: all location services failed.
pub fn detect(lookups: bool, locate: bool) -> (bool, Option<Location>) {
    let online = if lookups { curl("https://ipinfo.io/ip").is_some() } else { default_route() };
    if !online {
        return (false, None);
    }
    if !locate {
        return (true, None);
    }
    let loc = SERVICES.iter().find_map(|(url, tz, cc)| curl(url).and_then(|t| parse_location(&t, tz, cc)));
    (true, loc)
}

/// The default language of a region in Unicode CLDR 49 (likelySubtags, "und-PE": es).
/// Only the regions with several locales that no other rule of locale_for decides.
const CLDR_LANGUAGE: &[(&str, &str)] = &[
    ("BE", "nl"),
    ("CN", "zh"),
    ("ER", "ti"),
    ("ET", "am"),
    ("IR", "fa"),
    ("KE", "sw"),
    ("LU", "fr"),
    ("MM", "my"),
    ("NP", "ne"),
    ("PE", "es"),
    ("PK", "ur"),
    ("SN", "wo"),
    ("TW", "zh"),
    ("UA", "uk"),
];

/// Best locale for a country: the language that has the country code as its name
/// (de_DE, sl_SI), else English, else the CLDR default, else the first locale.
pub fn locale_for(list: &[Item], cc: &str) -> Option<String> {
    let of_country: Vec<&Item> = list.iter().filter(|i| i.countries.iter().any(|c| c == cc)).collect();
    let lang = cc.to_lowercase();
    // Some names have no charset: ne_NP.
    let cldr = CLDR_LANGUAGE.iter().find(|(c, _)| *c == cc).map(|(_, l)| format!("{l}_{cc}"));
    of_country
        .iter()
        .find(|i| i.value.starts_with(&format!("{lang}_{cc}.")))
        .or_else(|| of_country.iter().find(|i| i.value.starts_with("en_")))
        .or_else(|| of_country.iter().find(|i| i.value.split('.').next() == cldr.as_deref()))
        .or_else(|| of_country.first())
        .map(|i| i.value.clone())
}

/// Best keyboard for a country: the layout with the country code as its name, else the
/// first layout (without a variant) of the country.
pub fn keyboard_for(list: &[Item], cc: &str) -> Option<String> {
    let lower = cc.to_lowercase();
    list.iter()
        .find(|i| i.value == lower)
        .or_else(|| list.iter().find(|i| !i.value.contains(':') && i.countries.iter().any(|c| c == cc)))
        .map(|i| i.value.clone())
}

/// Current system values: (time zone, locale, keyboard).
pub fn system_defaults() -> (String, String, String) {
    let tz = fs::read_link("/etc/localtime")
        .ok()
        .and_then(|p| p.to_str().and_then(|s| s.split("zoneinfo/").nth(1)).map(String::from))
        .unwrap_or_else(|| "UTC".into());
    let var = |file: &str, key: &str| -> Option<String> {
        fs::read_to_string(file).ok()?.lines().find_map(|l| {
            l.strip_prefix(&format!("{key}=")).map(|v| v.trim_matches('"').to_string())
        })
    };
    let locale = var("/etc/default/locale", "LANG").unwrap_or_else(|| "en_US.UTF-8".into());
    let layout = var("/etc/default/keyboard", "XKBLAYOUT").unwrap_or_else(|| "us".into());
    let variant = var("/etc/default/keyboard", "XKBVARIANT").unwrap_or_default();
    let kb = if variant.is_empty() { layout } else { format!("{layout}:{variant}") };
    (tz, locale, kb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_route_text() {
        assert!(has_default_route("default via 10.0.0.1 dev eth0 proto dhcp src 10.0.0.5 metric 100 \n"));
        assert!(has_default_route("default via fe80::1 dev eth0 proto ra metric 100 pref medium\n"));
        assert!(has_default_route("default via 10.0.0.1 dev linkdown0 \n"));
        assert!(!has_default_route(""));
        assert!(!has_default_route("default via 10.0.0.1 dev eth0 linkdown \n"));
        assert!(!has_default_route("unreachable default dev lo metric 4294967295 error -101\n"));
    }

    #[test]
    fn timezone_stays_in_zoneinfo() {
        for bad in ["", "/etc/passwd", "../../../etc/passwd", "Europe/../../../etc/passwd", "./UTC", "Europe"] {
            assert!(!known_timezone(bad), "{bad}");
        }
        if std::path::Path::new("/usr/share/zoneinfo/Europe/Ljubljana").is_file() {
            if std::path::Path::new("/usr/share/zoneinfo/localtime").is_symlink() {
                assert!(!known_timezone("localtime"));
            }
            assert!(!known_timezone("leapseconds"));
            for good in ["Europe/Ljubljana", "Etc/UTC", "Etc/GMT+1", "America/Argentina/Buenos_Aires"] {
                assert!(known_timezone(good), "{good}");
            }
        }
        let fallback = r#"{"timezone":"/etc/passwd","country_code":"SI"}"#;
        assert!(parse_location(fallback, "/timezone", "/country_code").is_none());
    }

    #[test]
    fn locale_of_a_country() {
        // As locales() makes the list: sorted by name.
        let list: Vec<Item> = [
            "agr_PE", "bho_NP", "bo_CN", "da_DK.UTF-8", "de_CH.UTF-8", "de_DE.UTF-8", "dsb_DE", "en_DK.UTF-8",
            "es_PE.UTF-8", "fr_CH.UTF-8", "ne_NP", "sl_SI.UTF-8", "zh_CN.UTF-8",
        ]
        .iter()
        .map(|n| Item {
            value: n.to_string(),
            label: n.to_string(),
            countries: vec![n.split(['_', '.', '@']).nth(1).unwrap().to_string()],
        })
        .collect();
        for (cc, want) in [
            ("PE", Some("es_PE.UTF-8")),
            ("NP", Some("ne_NP")),
            ("CN", Some("zh_CN.UTF-8")),
            // Not changed by the CLDR defaults.
            ("DE", Some("de_DE.UTF-8")),
            ("DK", Some("en_DK.UTF-8")),
            ("CH", Some("de_CH.UTF-8")),
            ("SI", Some("sl_SI.UTF-8")),
            ("XX", None),
        ] {
            assert_eq!(locale_for(&list, cc).as_deref(), want, "{cc}");
        }
    }
}
