use super::*;
use crate::config::config_file::render_config_file;
use crate::site_checks::geoip::Country;

fn ru() -> Option<Country> {
    Country::parse("RU")
}

fn parse_country(value: &str) -> ParsedConfigFile {
    let text = format!(r#"{{"config":{{"version":1, "route": {{"country": {value}}}}}}}"#);
    parse_text(&text).expect("parse")
}

#[test]
fn route_country_takes_two_letters_or_null() {
    let p = parse_text(r#"{"config":{"version":1}}"#).expect("parse");
    assert_eq!(p.settings.net.route_country, None, "no field — the default");
    assert_eq!(p.field_errors, vec![]);

    let p = parse_country(r#""ru""#);
    assert_eq!(p.settings.net.route_country, ru());
    assert_eq!(p.field_errors, vec![]);

    let p = parse_country("null");
    assert_eq!(p.settings.net.route_country, None);
    assert_eq!(p.field_errors, vec![]);
}

#[test]
fn route_country_rejects_bad_values() {
    for bad in [r#""RUS""#, r#""XX""#, "7", r#"["RU"]"#] {
        let p = parse_country(bad);
        assert_eq!(p.settings.net.route_country, None, "{bad}");
        assert_eq!(p.field_errors.len(), 1, "{bad}");
        assert_eq!(p.field_errors[0].field_path, "route.country", "{bad}");
    }
}

#[test]
fn route_country_survives_a_write_and_a_read() {
    let secret = NodeSecret::from_bytes(&[1u8; 32]);
    for (country, written) in [(ru(), r#""country": "RU""#), (None, r#""country": null"#)] {
        let mut settings = Settings::default();
        settings.net.route_country = country;

        let text = render_config_file(1, 0, &secret, &settings);

        assert!(text.contains(written), "{written} not in {text}");
        let p = parse_text(&text).expect("parse");
        assert_eq!(p.settings.net.route_country, country);
        assert_eq!(p.field_errors, vec![]);
    }
}
