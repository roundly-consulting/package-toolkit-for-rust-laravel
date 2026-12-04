//! Tests for config.

use package_toolkit_for_rust_laravel::config::{ConfigError, Ranged, Secret, ensure_one_of, ensure_present};
use package_toolkit_for_rust_laravel::retry_after::RetryAfter;

#[test]
fn secrets_never_print() {
    let secret: Secret = "sk_live_123".parse().unwrap();
    assert_eq!(format!("{secret:?}"), "Secret([redacted])");
    assert_eq!(secret.to_string(), "[redacted]");
    assert_eq!(secret.expose(), "sk_live_123");
    assert!(!secret.is_empty());
}

#[test]
fn ranged_rejects_values_outside_the_bounds() {
    assert_eq!("20".parse::<Ranged<1, 100>>().unwrap().get(), 20);
    assert_eq!(" 1 ".parse::<Ranged<1, 100>>().unwrap().get(), 1);
    assert!(
        "0".parse::<Ranged<1, 100>>()
            .unwrap_err()
            .to_string()
            .contains("from 1 to 100")
    );
    assert!("five".parse::<Ranged<1, 100>>().is_err());
    assert_eq!(Ranged::<1, 100>::default().get(), 1);
    assert_eq!(i64::from(Ranged::<1, 5>::new(5).unwrap()), 5);
}

#[test]
fn config_errors_name_the_variable_and_hide_secrets() {
    assert_eq!(
        ConfigError::missing("A_KEY").to_string(),
        "`A_KEY` is required, but isn't set."
    );
    assert_eq!(
        ensure_one_of("DRIVER", "x", &["a", "b"]).unwrap_err().to_string(),
        "`DRIVER` is set to `x`, but expected one of: a, b."
    );
    assert!(ensure_one_of("DRIVER", "a", &["a", "b"]).is_ok());
    assert!(ensure_present("KEY", Some("  ")).is_err());
    assert!(ensure_present("KEY", Some("v")).is_ok());
    let message = ConfigError::invalid_secret("SIGNING_KEY", "is shorter than 32 bytes").to_string();
    assert_eq!(message, "`SIGNING_KEY` holds a secret that is shorter than 32 bytes.");
    assert_eq!(
        ConfigError::conflict("`A` and `B` can't both be set.").to_string(),
        "`A` and `B` can't both be set."
    );
}

struct Locked(std::time::Duration);

impl RetryAfter for Locked {
    fn retry_after(&self) -> Option<std::time::Duration> {
        Some(self.0)
    }
}

#[test]
fn retry_after_rounds_up_to_whole_seconds() {
    assert_eq!(
        Locked(std::time::Duration::from_millis(1500)).retry_after_seconds(),
        Some(2)
    );
    assert_eq!(Locked(std::time::Duration::from_secs(3)).retry_after_seconds(), Some(3));
}

#[test]
fn secrets_and_ranges_convert() {
    assert_eq!(Secret::from("a").expose(), "a");
    assert_eq!(Secret::from(String::from("b")).expose(), "b");
    assert!(Secret::new("").is_empty());
    assert!(Secret::default().is_empty());
    assert_eq!(Ranged::<1, 9>::from("3").to_string(), "3");
    assert_eq!(Ranged::<1, 9>::from(4).get(), 4);
    assert!(Ranged::<1, 9>::new(10).is_err());
    assert_eq!(
        ConfigError::invalid("MODE", "x", "expected a or b").to_string(),
        "`MODE` is set to `x`, but expected a or b."
    );
    assert!(ensure_present("KEY", None).is_err());
}

#[test]
#[should_panic(expected = "the default `0` is invalid")]
fn an_out_of_range_default_text_is_a_bug() {
    let _ = Ranged::<1, 9>::from("0");
}

#[test]
#[should_panic(expected = "outside 1..=9")]
fn an_out_of_range_default_number_is_a_bug() {
    let _ = Ranged::<1, 9>::from(10);
}

struct Never;

impl RetryAfter for Never {
    fn retry_after(&self) -> Option<std::time::Duration> {
        None
    }
}

#[test]
fn no_retry_means_no_seconds() {
    assert_eq!(Never.retry_after_seconds(), None);
}

struct Forever;

impl RetryAfter for Forever {
    fn retry_after(&self) -> Option<std::time::Duration> {
        Some(std::time::Duration::MAX)
    }
}

#[test]
fn a12_retry_after_seconds_saturates() {
    assert_eq!(Forever.retry_after_seconds(), Some(u64::MAX));
}

#[test]
fn doc10_secrets_compare_in_constant_time() {
    use subtle::ConstantTimeEq;

    let secret = Secret::new("sk_live_123");
    assert!(bool::from(secret.ct_eq(&Secret::new("sk_live_123"))));
    assert!(!bool::from(secret.ct_eq(&Secret::new("sk_live_124"))));
    assert!(!bool::from(secret.ct_eq(&Secret::new("sk_live_1234"))));
    assert_eq!(secret, Secret::new("sk_live_123"));
    assert_ne!(secret, Secret::new("sk_live_124"));
}
