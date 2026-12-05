use std::collections::BTreeMap;

use axum::{
    Json,
    extract::{FromRequest, Request},
};
use serde::de::DeserializeOwned;

use crate::error::ApiError;

/// Country codes accepted at the API boundary (ISO 3166-1 alpha-2).
const ISO_COUNTRY_CODES: &str = "AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW";

/// Active ISO 4217 currency codes.
const ISO_CURRENCY_CODES: &str = "AED AFN ALL AMD ANG AOA ARS AUD AWG AZN BAM BBD BDT BGN BHD BIF BMD BND BOB BOV BRL BSD BTN BWP BYN BZD CAD CDF CHE CHF CHW CLF CLP CNY COP COU CRC CUC CUP CVE CZK DJF DKK DOP DZD EGP ERN ETB EUR FJD FKP GBP GEL GHS GIP GMD GNF GTQ GYD HKD HNL HTG HUF IDR ILS INR IQD IRR ISK JMD JOD JPY KES KGS KHR KMF KPW KRW KWD KYD KZT LAK LBP LKR LRD LSL LYD MAD MDL MGA MKD MMK MNT MOP MRU MUR MVR MWK MXN MXV MYR MZN NAD NGN NIO NOK NPR NZD OMR PAB PEN PGK PHP PKR PLN PYG QAR RON RSD RUB RWF SAR SBD SCR SDG SEK SGD SHP SLE SLL SOS SRD SSP STN SVC SYP SZL THB TJS TMT TND TOP TRY TTD TWD TZS UAH UGX USD USN UYI UYU UYW UZS VED VES VND VUV WST XAF XAG XAU XBA XBB XBC XBD XCD XCG XDR XOF XPD XPF XPT XSU XTS XUA XXX YER ZAR ZMW ZWG";

pub fn normalize_email(raw: &str) -> String {
    raw.trim().to_lowercase()
}

pub fn validate_email(email: &str) -> Result<(), &'static str> {
    if email.len() < 5 || email.len() > 254 {
        return Err("Enter a valid email address.");
    }
    if email.chars().any(char::is_whitespace) || email.chars().any(char::is_control) {
        return Err("Enter a valid email address.");
    }

    let mut parts = email.split('@');
    let local = parts.next().unwrap_or_default();
    let domain = match (parts.next(), parts.next()) {
        (Some(domain), None) => domain,
        _ => return Err("Enter a valid email address."),
    };

    if local.is_empty()
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
    {
        return Err("Enter a valid email address.");
    }
    if domain.is_empty()
        || domain.len() > 253
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return Err("Enter a valid email address.");
    }

    for label in domain.split('.') {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '-')
        {
            return Err("Enter a valid email address.");
        }
    }

    Ok(())
}

pub fn validate_display_name(name: &str) -> Result<(), &'static str> {
    let length = name.chars().count();
    if !(1..=80).contains(&length) {
        return Err("Display name must be between 1 and 80 characters.");
    }
    if name.chars().any(char::is_control) {
        return Err("Display name contains unsupported characters.");
    }
    Ok(())
}

pub fn validate_household_name(name: &str) -> Result<(), &'static str> {
    let length = name.chars().count();
    if !(1..=80).contains(&length) {
        return Err("Household name must be between 1 and 80 characters.");
    }
    if name.chars().any(char::is_control) {
        return Err("Household name contains unsupported characters.");
    }
    Ok(())
}

pub fn validate_country_code(code: &str) -> Result<(), &'static str> {
    if code.len() != 2 || ISO_COUNTRY_CODES.split(' ').all(|known| known != code) {
        return Err("Choose a valid country.");
    }
    Ok(())
}

/// Normalize common aliases to ISO 4217 (e.g. colloquial `NIS` → `ILS`).
pub fn normalize_currency(code: &str) -> String {
    let upper = code.trim().to_uppercase();
    match upper.as_str() {
        "NIS" => "ILS".to_owned(),
        other => other.to_owned(),
    }
}

pub fn validate_currency(code: &str) -> Result<(), &'static str> {
    let normalized = normalize_currency(code);
    if normalized.len() != 3
        || ISO_CURRENCY_CODES
            .split(' ')
            .all(|known| known != normalized)
    {
        return Err("Choose a valid ISO 4217 currency (use ILS for Israeli shekel / NIS).");
    }
    Ok(())
}

pub fn validate_locale(locale: &str) -> Result<(), &'static str> {
    if !(2..=35).contains(&locale.len()) || locale.chars().any(char::is_whitespace) {
        return Err("Enter a valid BCP-47 locale such as en-US.");
    }

    let mut segments = locale.split('-');
    let language = segments.next().unwrap_or_default();
    if !(2..=3).contains(&language.len())
        || !language
            .chars()
            .all(|character| character.is_ascii_alphabetic())
    {
        return Err("Enter a valid BCP-47 locale such as en-US.");
    }

    for segment in segments {
        if !(2..=8).contains(&segment.len())
            || !segment
                .chars()
                .all(|character| character.is_ascii_alphanumeric())
        {
            return Err("Enter a valid BCP-47 locale such as en-US.");
        }
    }

    Ok(())
}

pub fn validate_timezone(timezone: &str) -> Result<(), &'static str> {
    use std::str::FromStr;

    if timezone.is_empty() || timezone.len() > 64 {
        return Err("Enter a valid IANA timezone such as America/New_York.");
    }
    if chrono_tz::Tz::from_str(timezone).is_err() {
        return Err("Enter a valid IANA timezone such as America/New_York.");
    }
    Ok(())
}

/// Verify the setup password policy: 12-128 characters, not derived from the
/// user's own identity, and zxcvbn score >= 3.
pub fn validate_password(
    password: &str,
    email: &str,
    display_name: &str,
) -> Result<(), &'static str> {
    let length = password.chars().count();
    if !(12..=128).contains(&length) {
        return Err("Password must be between 12 and 128 characters.");
    }
    if password.chars().any(char::is_control) {
        return Err("Password contains unsupported characters.");
    }

    let lowered = password.to_lowercase();
    if lowered == email.to_lowercase()
        || lowered == display_name.trim().to_lowercase()
        || lowered == normalize_email(email)
    {
        return Err("Password must not match your email or display name.");
    }

    let entropy = zxcvbn::zxcvbn(password, &[email, display_name, "expenser"]);
    if u8::from(entropy.score()) < 3 {
        return Err("Password is too easy to guess. Use a longer passphrase with several words.");
    }

    Ok(())
}

pub fn field_error(field: &'static str, message: &str) -> BTreeMap<&'static str, String> {
    let mut fields = BTreeMap::new();
    fields.insert(field, message.to_owned());
    fields
}

/// JSON extractor that turns body/parse rejections into the API's structured
/// error envelope instead of Axum's plain-text rejection.
pub struct JsonBody<T>(pub T);

impl<S, T> FromRequest<S> for JsonBody<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = ApiError;

    async fn from_request(request: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(request, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => {
                tracing::debug!(%rejection, "rejected JSON request body");
                Err(ApiError::bad_request(
                    "invalid_request",
                    "The request body is invalid.",
                ))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_normalization_trims_and_lowercases() {
        assert_eq!(normalize_email("  Avery@Example.COM "), "avery@example.com");
    }

    #[test]
    fn email_validation_accepts_normal_addresses() {
        assert!(validate_email("avery@example.com").is_ok());
        assert!(validate_email("avery+expenser@mail.example.co.uk").is_ok());
    }

    #[test]
    fn email_validation_rejects_broken_addresses() {
        assert!(validate_email("not-an-email").is_err());
        assert!(validate_email("a@b").is_err());
        assert!(validate_email("@example.com").is_err());
        assert!(validate_email("avery@-example.com").is_err());
        assert!(validate_email("avery@example..com").is_err());
    }

    #[test]
    fn locale_validation_accepts_common_tags() {
        assert!(validate_locale("en-US").is_ok());
        assert!(validate_locale("zh-Hant-TW").is_ok());
        assert!(validate_locale("es-419").is_ok());
        assert!(validate_locale("en_US").is_err());
    }

    #[test]
    fn timezone_validation_uses_the_iana_database() {
        assert!(validate_timezone("America/New_York").is_ok());
        assert!(validate_timezone("UTC").is_ok());
        assert!(validate_timezone("Mars/Olympus_Mons").is_err());
    }

    #[test]
    fn currency_and_country_validation_reject_unknown_codes() {
        assert!(validate_currency("USD").is_ok());
        assert!(validate_currency("ILS").is_ok());
        assert!(validate_currency("NIS").is_ok()); // alias → ILS
        assert_eq!(normalize_currency("nis"), "ILS");
        assert!(validate_currency("usd").is_ok()); // normalize uppercases
        assert!(validate_currency("ZZZ").is_err());
        assert!(validate_country_code("US").is_ok());
        assert!(validate_country_code("ZZ").is_err());
        assert!(validate_country_code("USA").is_err());
    }

    #[test]
    fn password_policy_rejects_short_and_personal_passwords() {
        assert!(validate_password("short", "avery@example.com", "Avery Stone").is_err());
        assert!(
            validate_password("avery@example.com", "avery@example.com", "Avery Stone").is_err()
        );
        assert!(
            validate_password(
                "correct horse battery staple",
                "avery@example.com",
                "Avery Stone"
            )
            .is_ok()
        );
    }
}
