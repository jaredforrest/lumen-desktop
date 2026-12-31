use super::{CStr, GError, c_int, c_void, g_error_free, g_quark_to_string};
#[derive(Debug, PartialEq)]
pub(crate) enum FetchError {
    Temporary,
    Authentication,
    Other(String),
}

impl From<String> for FetchError {
    fn from(value: String) -> Self {
        Self::Other(value)
    }
}
impl From<&str> for FetchError {
    fn from(value: &str) -> Self {
        Self::Other(value.to_owned())
    }
}

impl FetchError {
    pub(super) fn message(self) -> String {
        match self {
            Self::Temporary => {
                "Calendar service temporarily unavailable. Cached events were kept.".into()
            }
            Self::Authentication => "Calendar sign-in is required. Cached events were kept.".into(),
            Self::Other(message) => message,
        }
    }

    pub(crate) fn category(&self) -> &'static str {
        match self {
            Self::Temporary => "temporary",
            Self::Authentication => "authentication",
            Self::Other(_) => "unknown",
        }
    }
}

fn classify(domain: &str, code: c_int) -> FetchError {
    // GLib GIOErrorEnum and EDS EClientError ABI values. Never inspect
    // native messages or assume an unknown domain means an account problem.
    match (domain, code) {
        ("e-client-error-quark", 4 | 5) => FetchError::Authentication,
        ("e-client-error-quark", 1 | 6 | 7 | 9 | 15) // busy, offline, cancelled, search timeout
        | ("g-io-error-quark", 19 | 24 | 26 | 28 | 37..=39 | 44 | 45) => FetchError::Temporary,
        _ => "Online Accounts or the calendar service is unavailable. Cached events were kept.".into(),
    }
}

pub(super) fn fetch_error(stage: &'static str, error: *mut c_void) -> FetchError {
    let failure = if error.is_null() {
        classify("", 0)
    } else {
        // SAFETY: GLib transfers ownership of the error. The interned domain
        // lives for the process lifetime. Its text and message stay private.
        unsafe {
            let native = &*(error as *const GError);
            let domain = g_quark_to_string(native.domain);
            let domain = if domain.is_null() {
                ""
            } else {
                CStr::from_ptr(domain).to_str().unwrap_or("")
            };
            let failure = classify(domain, native.code);
            g_error_free(error);
            failure
        }
    };
    eprintln!(
        "calendar-backend stage={stage} category={}",
        failure.category()
    );
    failure
}

pub(super) fn fixed_error(stage: &'static str, error: *mut c_void) -> String {
    fetch_error(stage, error).message()
}

#[test]
fn native_categories_are_domain_specific_and_private() {
    assert_eq!(classify("g-io-error-quark", 24), FetchError::Temporary);
    assert_eq!(
        classify("e-client-error-quark", 5),
        FetchError::Authentication
    );
    assert_eq!(classify("g-io-error-quark", 5).category(), "unknown");
    assert_eq!(classify("private fixture", 24).category(), "unknown");
}
