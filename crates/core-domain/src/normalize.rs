//! Phone, email, and address normalization (P2-05).

use unicode_normalization::UnicodeNormalization;

/// Default calling country when company settings omit one.
pub const DEFAULT_COUNTRY: &str = "US";

/// Normalize Unicode to NFC and trim.
pub fn nfc(value: &str) -> String {
    value.nfc().collect::<String>().trim().to_string()
}

/// Trim and lowercase an email address.
pub fn normalize_email(value: &str) -> Option<String> {
    let trimmed = nfc(value).to_ascii_lowercase();
    if trimmed.is_empty() { None } else { Some(trimmed) }
}

/// Convert a phone number to E.164. Default country is used when the number has no `+`.
pub fn normalize_phone(value: &str, default_country: &str) -> Option<String> {
    let raw = nfc(value);
    if raw.is_empty() {
        return None;
    }
    let mut digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        return None;
    }
    if raw.starts_with('+') {
        return Some(format!("+{digits}"));
    }
    let country = default_country.trim().to_ascii_uppercase();
    if country == "US" || country == "CA" || country.is_empty() {
        if digits.len() == 10 {
            digits = format!("1{digits}");
        }
        if digits.len() == 11 && digits.starts_with('1') {
            return Some(format!("+{digits}"));
        }
    }
    Some(format!("+{digits}"))
}

/// Digits-only phone form used by search regardless of punctuation.
pub fn phone_digits(value: &str) -> String {
    value.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Normalize a street address for duplicate detection.
pub fn normalize_address(line1: &str, line2: &str, city: &str, region: &str, postal: &str, country: &str) -> String {
    let joined = [line1, line2, city, region, postal, country]
        .into_iter()
        .map(nfc)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let lowered = joined.to_lowercase();
    let collapsed = collapse_ws(&lowered);
    collapsed.split(' ').map(expand_or_abbrev).collect::<Vec<_>>().join(" ")
}

fn collapse_ws(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn expand_or_abbrev(token: &str) -> String {
    let cleaned = token.trim_matches(|c: char| c == ',' || c == '.');
    match cleaned {
        "street" | "str" => "st".into(),
        "avenue" | "aven" => "ave".into(),
        "road" => "rd".into(),
        "drive" => "dr".into(),
        "boulevard" | "boul" => "blvd".into(),
        "lane" => "ln".into(),
        "court" => "ct".into(),
        "place" => "pl".into(),
        "apartment" | "apt" | "#" | "suite" | "ste" => "unit".into(),
        "north" => "n".into(),
        "south" => "s".into(),
        "east" => "e".into(),
        "west" => "w".into(),
        other if other.starts_with('#') => format!("unit {}", other.trim_start_matches('#')),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn p2_t1_phone_email_address_variants_match() {
        assert_eq!(normalize_phone("(602) 555-0100", "US").as_deref(), Some("+16025550100"));
        assert_eq!(normalize_phone("602.555.0100", "US").as_deref(), Some("+16025550100"));
        assert_eq!(
            normalize_phone("+1 602 555 0100", "US").as_deref(),
            Some("+16025550100")
        );
        assert_eq!(
            normalize_email("  Pat.Lee@Example.COM ").as_deref(),
            Some("pat.lee@example.com")
        );
        let a = normalize_address("123 North Main Street", "Apt 4", "Phoenix", "AZ", "85001", "US");
        let b = normalize_address("123 n main st", "unit 4", "phoenix", "az", "85001", "us");
        let c = normalize_address("123 N. Main St.", "#4", "Phoenix", "AZ", "85001", "US");
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_eq!(nfc("  Cafe\u{0301}  "), "Café");
    }
}
