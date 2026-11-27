//! Credential redaction. Over-redaction is accepted; a credential reaching disk is not (K0: 0 matches).
//!
//! Rules (D05 §9.5): credential headers lose their value; JSON keys that look like credentials (`api_key`,
//! `token`, `authorization`, `secret`... case-insensitive, also inside escaped JSON) lose their string value;
//! values shaped like keys (`sk-…`, JWT `eyJ…`, `Bearer …`, Google, GitHub, Slack, AWS) are replaced
//! wherever they appear; query parameters named like credentials lose their value.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::bytes::{Captures, Regex};

/// What a redacted value becomes.
pub const MARKER: &str = "[tw-redacted]";

/// Header names whose value is always replaced.
const SENSITIVE_HEADERS: &[&str] = &[
    "authorization",
    "proxy-authorization",
    "cookie",
    "set-cookie",
    "x-api-key",
    "api-key",
    "x-goog-api-key",
    "chatgpt-account-id",
    "openai-organization",
    "openai-project",
];

/// Substrings that make any header name sensitive.
const SENSITIVE_HEADER_WORDS: &[&str] = &[
    "auth",
    "token",
    "secret",
    "key",
    "password",
    "session",
    "credential",
    "cookie",
];

/// `true` when the value of header `name` must never be written.
pub fn is_sensitive_header(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    SENSITIVE_HEADERS.contains(&name.as_str())
        || SENSITIVE_HEADER_WORDS
            .iter()
            .any(|word| name.contains(word))
}

/// A header value as it may be written: the marker for credential headers, the value redacted otherwise.
pub fn header_value(name: &str, value: &[u8]) -> Vec<u8> {
    if is_sensitive_header(name) {
        MARKER.as_bytes().to_vec()
    } else {
        bytes(value).into_owned()
    }
}

const KEY_WORDS: &str = r"(?:api[_-]?key|apikey|token|secret|password|passwd|authorization|cookie|credential|private[_-]?key|client[_-]?secret)";

/// `"…key…": "value"` (plain JSON) and `\"…key…\": \"value\"` (JSON inside a JSON string).
static JSON_KEY_VALUE: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        Regex::new(&format!(r#"(?i)("[A-Za-z0-9_.\-]*{KEY_WORDS}[A-Za-z0-9_.\-]*"\s*:\s*")((?:[^"\\]|\\.)*)(")"#)).unwrap(),
        Regex::new(&format!(r#"(?i)(\\"[A-Za-z0-9_.\-]*{KEY_WORDS}[A-Za-z0-9_.\-]*\\"\s*:\s*\\")((?:[^"\\]|\\[^"])*)(\\")"#)).unwrap(),
    ]
});

/// Values shaped like credentials, wherever they appear.
static KEY_SHAPED: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"sk-[A-Za-z0-9_\-]{12,}",
        r"eyJ[A-Za-z0-9_\-]{8,}(?:\.[A-Za-z0-9_\-]*){0,2}",
        r"AIza[0-9A-Za-z_\-]{30,}",
        r"ya29\.[0-9A-Za-z_\-]{20,}",
        r"1//[0-9A-Za-z_\-]{20,}",
        r"gh[pousr]_[A-Za-z0-9]{30,}",
        r"github_pat_[A-Za-z0-9_]{30,}",
        r"xox[abposr]-[A-Za-z0-9\-]{10,}",
        r"AKIA[0-9A-Z]{16}",
    ]
    .iter()
    .map(|pattern| Regex::new(pattern).unwrap())
    .collect()
});

/// `Bearer <token>` / `Basic <token>` in free text.
static AUTH_SCHEME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(bearer|basic)(\s+)[A-Za-z0-9._~+/=\-]{6,}").unwrap());

/// `key=value` query parameters named like credentials.
static QUERY_PARAM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)([?&;](?:key|code|[A-Za-z0-9_.\-]*{KEY_WORDS}[A-Za-z0-9_.\-]*)=)([^&#\s]*)"
    ))
    .unwrap()
});

/// Redacts credentials in arbitrary bytes (text or binary).
pub fn bytes(input: &[u8]) -> Cow<'_, [u8]> {
    let mut out = Cow::Borrowed(input);
    for regex in JSON_KEY_VALUE.iter() {
        out = replace(out, regex, |caps: &Captures| {
            [&caps[1], MARKER.as_bytes(), &caps[3]].concat()
        });
    }
    out = replace(out, &AUTH_SCHEME, |caps: &Captures| {
        [&caps[1], &caps[2], MARKER.as_bytes()].concat()
    });
    for regex in KEY_SHAPED.iter() {
        out = replace(out, regex, |_: &Captures| MARKER.as_bytes().to_vec());
    }
    out
}

/// Redacts a request target: credential query parameters, then any key-shaped value.
pub fn uri(target: &str) -> String {
    let input = target.as_bytes();
    let out = replace(Cow::Borrowed(input), &QUERY_PARAM, |caps: &Captures| {
        [&caps[1], MARKER.as_bytes()].concat()
    });
    let out = bytes(&out).into_owned();
    String::from_utf8_lossy(&out).into_owned()
}

fn replace<'a>(
    input: Cow<'a, [u8]>,
    regex: &Regex,
    with: impl Fn(&Captures) -> Vec<u8>,
) -> Cow<'a, [u8]> {
    if !regex.is_match(&input) {
        return input;
    }
    Cow::Owned(
        regex
            .replace_all(&input, |caps: &Captures| with(caps))
            .into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(input: &str) -> String {
        String::from_utf8(bytes(input.as_bytes()).into_owned()).unwrap()
    }

    #[test]
    fn credential_headers_are_replaced_whatever_their_case() {
        for name in [
            "Authorization",
            "x-api-key",
            "Cookie",
            "Set-Cookie",
            "ChatGPT-Account-Id",
            "X-Auth-Token",
            "x-goog-api-key",
        ] {
            assert_eq!(header_value(name, b"anything"), MARKER.as_bytes(), "{name}");
        }
        assert_eq!(
            header_value("Content-Type", b"application/json"),
            b"application/json"
        );
    }

    #[test]
    fn json_credential_keys_lose_their_string_values() {
        let out = text(
            r#"{"api_key":"abc123","Token": "t-1","nested":{"client_secret":"s"},"max_tokens":512,"model":"gpt"}"#,
        );
        assert_eq!(
            out,
            r#"{"api_key":"[tw-redacted]","Token": "[tw-redacted]","nested":{"client_secret":"[tw-redacted]"},"max_tokens":512,"model":"gpt"}"#
        );
    }

    #[test]
    fn escaped_json_inside_strings_is_redacted() {
        let out = text(r#"{"arguments":"{\"api_key\":\"plain-value\",\"q\":\"x\"}"}"#);
        assert_eq!(
            out,
            r#"{"arguments":"{\"api_key\":\"[tw-redacted]\",\"q\":\"x\"}"}"#
        );
    }

    #[test]
    fn key_shaped_values_are_replaced_anywhere() {
        let jwt = concat!(
            "eyJ",
            "hbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJlLXZhbHVl"
        );
        let input = format!(
            "use {} or {} and {} then {}",
            concat!("sk-", "ant-api03-AAAABBBBCCCCDDDD"),
            jwt,
            concat!("AIza", "SyA1234567890abcdefghijklmnopqrstu"),
            concat!("ghp_", "abcdefghijklmnopqrstuvwxyz0123456789")
        );
        let out = text(&input);
        assert_eq!(
            out,
            "use [tw-redacted] or [tw-redacted] and [tw-redacted] then [tw-redacted]"
        );
    }

    #[test]
    fn auth_schemes_in_text_are_redacted() {
        assert_eq!(
            text("Authorization: Bearer abcdef123456"),
            "Authorization: Bearer [tw-redacted]"
        );
        assert_eq!(text("basic dXNlcjpwYXNz"), "basic [tw-redacted]");
    }

    #[test]
    fn credential_query_parameters_are_redacted() {
        assert_eq!(
            uri("/v1beta/models/x:generate?alt=sse&key=plain123&access_token=zzz"),
            "/v1beta/models/x:generate?alt=sse&key=[tw-redacted]&access_token=[tw-redacted]"
        );
        assert_eq!(
            uri("/v1/models?client_version=1.2"),
            "/v1/models?client_version=1.2"
        );
    }

    #[test]
    fn binary_input_is_redacted_too() {
        let mut input = vec![0u8, 159, 146, 150];
        input.extend_from_slice(concat!("sk-", "proj-0123456789abcdefXYZ").as_bytes());
        input.push(255);
        let out = bytes(&input);
        assert_eq!(&out[..4], &[0, 159, 146, 150]);
        assert_eq!(&out[4..out.len() - 1], MARKER.as_bytes());
    }

    #[test]
    fn clean_text_is_borrowed_untouched() {
        assert!(matches!(
            bytes(b"data: {\"delta\":\"hola\"}\n\n"),
            Cow::Borrowed(_)
        ));
    }
}
