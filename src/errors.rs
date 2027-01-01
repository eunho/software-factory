//! Errors other than a usage limit that end an agent's turn: what the programs
//! record of them, and the fixed words for them.
//!
//! `limits` reads the session files and hands each record over. Only the kind,
//! the program's own code, and the HTTP status leave this module, never a
//! message. A code of another form than a short word is left out.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Refused by the provider's safety check.
    Refused,
    SignedOut,
    /// The model is not available.
    Model,
    /// The service is overloaded or not reachable.
    Overloaded,
    /// Another error: the account or the network is not let in.
    Access,
    Other,
}

impl<'de> Deserialize<'de> for Kind {
    /// An unknown word is another error.
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(from)?.as_str() {
            "refused" => Self::Refused,
            "signed-out" => Self::SignedOut,
            "model" => Self::Model,
            "overloaded" => Self::Overloaded,
            "access" => Self::Access,
            _ => Self::Other,
        })
    }
}

impl Kind {
    pub fn words(self) -> &'static str {
        match self {
            Self::Refused => "refused by the provider's safety check",
            Self::SignedOut => "signed out",
            Self::Model => "model not available",
            Self::Overloaded => "service overloaded or not reachable",
            Self::Access | Self::Other => "another error",
        }
    }
}

/// Where the provider of a harness says how to request access for work that its
/// safety check refuses. Fixed here: no address is taken from a message.
pub fn access_page(harness: &str) -> Option<&'static str> {
    match harness {
        "codex" => Some("https://help.openai.com/en/articles/20001326"),
        "claude-code" => Some(
            "https://support.claude.com/en/articles/14604842-real-time-cyber-safeguards-on-claude",
        ),
        _ => None,
    }
}

/// An error that ended a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionError {
    pub kind: Kind,
    /// The program's own word for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// The HTTP status of the service's answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
}

/// `code` when it has the form of one.
pub(crate) fn checked_code(code: &str) -> Option<&str> {
    let letter = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    ((1..=64).contains(&code.len()) && code.bytes().all(letter)).then_some(code)
}

impl SessionError {
    fn new(kind: Kind, code: Option<&str>, status: Option<u16>) -> Self {
        Self {
            kind,
            code: code.and_then(checked_code).map(str::to_string),
            status,
        }
    }

    /// `signed out (no_credential)`
    pub fn words(&self) -> String {
        match &self.code {
            Some(code) => format!("{} ({code})", self.kind.words()),
            None => self.kind.words().to_string(),
        }
    }

    /// For the record of a run: one in another form counts as none.
    pub(crate) fn or_none<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Self>, D::Error> {
        let mut error: Option<Self> = serde_json::from_value(Value::deserialize(from)?).ok();
        if let Some(error) = &mut error {
            error.code = error
                .code
                .take()
                .filter(|code| checked_code(code).is_some());
        }
        Ok(error)
    }
}

fn status_of(value: &Value) -> Option<u16> {
    let status = u16::try_from(value.as_u64()?).ok()?;
    (100..600).contains(&status).then_some(status)
}

/// The `error` of the record with which Codex ends a turn. `None`: the turn
/// ended without one. The first row that fits counts.
pub(crate) fn codex(error: &Value) -> Option<SessionError> {
    let info = &error.as_object()?.get("codex_error_info");
    // A word, or an object whose one key is the word.
    let object = info
        .and_then(Value::as_object)
        .filter(|object| object.len() == 1)
        .and_then(|object| object.iter().next());
    let code = match object {
        Some((key, _)) => Some(key.as_str()),
        None => info.and_then(Value::as_str),
    };
    let status = object.and_then(|(_, detail)| status_of(&detail["http_status_code"]));
    let kind = match (code.unwrap_or_default(), status) {
        ("cyber_policy" | "bio_policy" | "misalignment_policy_violation", _) => Kind::Refused,
        ("unauthorized", _) | (_, Some(401)) => Kind::SignedOut,
        ("model_not_found", _) => Kind::Model,
        (
            "server_overloaded"
            | "internal_server_error"
            | "rate_limit_exceeded"
            | "policy_capacity_unavailable"
            | "flex_unavailable",
            _,
        )
        | (_, Some(408 | 429 | 500..=599)) => Kind::Overloaded,
        (_, None) if object.is_some() => Kind::Overloaded,
        (_, Some(403)) => Kind::Access,
        _ => Kind::Other,
    };
    Some(SessionError::new(kind, code, status))
}

/// A record of Claude Code. `None`: it is no error that ended a turn. The
/// first row that fits counts.
pub(crate) fn claude(record: &Value) -> Option<SessionError> {
    if record["type"] != "assistant" || record["isApiErrorMessage"] != true {
        return None;
    }
    let refusal = record["message"]["stop_reason"] == "refusal";
    let error = record["error"].as_str();
    let api_error = record["apiError"].as_str();
    let kind = match (error.unwrap_or_default(), api_error.unwrap_or_default()) {
        _ if refusal => Kind::Refused,
        (_, "safety_monitor_blocked") => Kind::Refused,
        (_, "request_forbidden" | "network_edge_blocked")
        | ("billing_error" | "oauth_org_not_allowed" | "account_on_hold", _) => Kind::Access,
        ("authentication_failed" | "cloud_credential_error", _) => Kind::SignedOut,
        ("model_not_found", _) | (_, "model_not_allowed" | "model_requires_usage_credits") => {
            Kind::Model
        }
        ("server_error" | "overloaded", _)
        | (_, "request_timeout" | "stream_idle_timeout" | "no_response" | "computer_slept") => {
            Kind::Overloaded
        }
        ("rate_limit", _) if record["apiError"].is_null() => Kind::Overloaded,
        _ => Kind::Other,
    };
    let code = api_error.or(if refusal { Some("refusal") } else { error });
    Some(SessionError::new(
        kind,
        code,
        status_of(&record["apiErrorStatus"]),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn is(found: Option<SessionError>, kind: Kind, code: Option<&str>, status: Option<u16>) {
        let wanted = SessionError {
            kind,
            code: code.map(str::to_string),
            status,
        };
        assert_eq!(found, Some(wanted));
    }

    #[test]
    fn each_codex_error_has_its_kind() {
        let found =
            |info: Value| codex(&json!({"message": "SECRET-TEXT", "codex_error_info": info}));
        for (code, kind) in [
            ("cyber_policy", Kind::Refused),
            ("bio_policy", Kind::Refused),
            ("misalignment_policy_violation", Kind::Refused),
            ("unauthorized", Kind::SignedOut),
            ("model_not_found", Kind::Model),
            ("server_overloaded", Kind::Overloaded),
            ("internal_server_error", Kind::Overloaded),
            ("rate_limit_exceeded", Kind::Overloaded),
            ("policy_capacity_unavailable", Kind::Overloaded),
            ("flex_unavailable", Kind::Overloaded),
            ("other", Kind::Other),
            ("invalid_prompt", Kind::Other),
            ("context_window_exceeded", Kind::Other),
            // Of one model: `limits` leaves it alone.
            ("usage_limit_exceeded", Kind::Other),
            ("never_seen", Kind::Other),
        ] {
            is(found(json!(code)), kind, Some(code), None);
        }
        let name = "response_stream_disconnected";
        for (status, kind) in [
            (Some(401), Kind::SignedOut),
            (Some(403), Kind::Access),
            (Some(408), Kind::Overloaded),
            (Some(429), Kind::Overloaded),
            (Some(500), Kind::Overloaded),
            (Some(503), Kind::Overloaded),
            (Some(599), Kind::Overloaded),
            (None, Kind::Overloaded),
            (Some(400), Kind::Other),
            (Some(404), Kind::Other),
        ] {
            let info = json!({name: {"http_status_code": status}});
            is(found(info), kind, Some(name), status);
        }
        is(found(json!({name: {}})), Kind::Overloaded, Some(name), None);
        // No code, or none in a known form.
        is(codex(&json!({"message": "x"})), Kind::Other, None, None);
        for info in [
            json!(null),
            json!(7),
            json!([]),
            json!({}),
            json!({"a": {}, "b": {}}),
        ] {
            is(found(info), Kind::Other, None, None);
        }
        assert_eq!(codex(&Value::Null), None);
        assert_eq!(codex(&json!("cyber_policy")), None);
    }

    /// Claude Code's record of an error, with these fields.
    fn record(fields: Value) -> Value {
        let mut record = json!({
            "type": "assistant", "isApiErrorMessage": true,
            "message": {"role": "assistant", "stop_reason": "stop_sequence",
                "content": [{"type": "text", "text": "SECRET-TEXT"}]},
        });
        for (key, value) in fields.as_object().unwrap() {
            record[key] = value.clone();
        }
        record
    }

    #[test]
    fn each_claude_code_error_has_its_kind() {
        for (error, api_error, status, kind, code) in [
            (
                "unknown",
                Some("safety_monitor_blocked"),
                None,
                Kind::Refused,
                "safety_monitor_blocked",
            ),
            // Access comes before signed out.
            (
                "authentication_failed",
                Some("request_forbidden"),
                Some(401),
                Kind::Access,
                "request_forbidden",
            ),
            (
                "billing_error",
                None,
                Some(400),
                Kind::Access,
                "billing_error",
            ),
            (
                "unknown",
                Some("network_edge_blocked"),
                Some(403),
                Kind::Access,
                "network_edge_blocked",
            ),
            (
                "oauth_org_not_allowed",
                None,
                None,
                Kind::Access,
                "oauth_org_not_allowed",
            ),
            (
                "account_on_hold",
                None,
                None,
                Kind::Access,
                "account_on_hold",
            ),
            (
                "authentication_failed",
                Some("no_credential"),
                None,
                Kind::SignedOut,
                "no_credential",
            ),
            (
                "authentication_failed",
                None,
                Some(401),
                Kind::SignedOut,
                "authentication_failed",
            ),
            (
                "authentication_failed",
                Some("else"),
                Some(403),
                Kind::SignedOut,
                "else",
            ),
            (
                "cloud_credential_error",
                None,
                None,
                Kind::SignedOut,
                "cloud_credential_error",
            ),
            (
                "model_not_found",
                None,
                Some(404),
                Kind::Model,
                "model_not_found",
            ),
            (
                "invalid_request",
                Some("model_not_allowed"),
                None,
                Kind::Model,
                "model_not_allowed",
            ),
            (
                "rate_limit",
                Some("model_requires_usage_credits"),
                Some(429),
                Kind::Model,
                "model_requires_usage_credits",
            ),
            (
                "server_error",
                None,
                Some(500),
                Kind::Overloaded,
                "server_error",
            ),
            (
                "server_error",
                None,
                Some(529),
                Kind::Overloaded,
                "server_error",
            ),
            (
                "server_error",
                Some("connection_failed"),
                None,
                Kind::Overloaded,
                "connection_failed",
            ),
            (
                "rate_limit",
                None,
                Some(429),
                Kind::Overloaded,
                "rate_limit",
            ),
            (
                "overloaded",
                None,
                Some(529),
                Kind::Overloaded,
                "overloaded",
            ),
            (
                "unknown",
                Some("request_timeout"),
                None,
                Kind::Overloaded,
                "request_timeout",
            ),
            (
                "unknown",
                Some("stream_idle_timeout"),
                None,
                Kind::Overloaded,
                "stream_idle_timeout",
            ),
            (
                "unknown",
                Some("no_response"),
                None,
                Kind::Overloaded,
                "no_response",
            ),
            (
                "unknown",
                Some("computer_slept"),
                None,
                Kind::Overloaded,
                "computer_slept",
            ),
            // A limit that `limits` leaves alone.
            (
                "rate_limit",
                Some("usage_limit_reached"),
                Some(429),
                Kind::Other,
                "usage_limit_reached",
            ),
            ("unknown", None, None, Kind::Other, "unknown"),
            (
                "invalid_request",
                None,
                Some(400),
                Kind::Other,
                "invalid_request",
            ),
            (
                "unknown",
                Some("unexpected_response"),
                None,
                Kind::Other,
                "unexpected_response",
            ),
        ] {
            let fields = json!({"error": error, "apiError": api_error, "apiErrorStatus": status});
            is(claude(&record(fields)), kind, Some(code), status);
        }
        // A refusal comes first, whatever else is there.
        let message = json!({"stop_reason": "refusal"});
        let refused = record(json!({"message": message, "error": "billing_error"}));
        is(claude(&refused), Kind::Refused, Some("refusal"), None);
        is(claude(&record(json!({}))), Kind::Other, None, None);
    }

    #[test]
    fn what_ends_no_turn_is_no_error() {
        for fields in [
            json!({"isApiErrorMessage": false}),
            json!({"isApiErrorMessage": "true"}),
            json!({"type": "system", "subtype": "api_error"}),
            json!({"type": "user"}),
        ] {
            assert_eq!(claude(&record(fields)), None);
        }
    }

    #[test]
    fn a_code_is_a_short_word() {
        let long = "a".repeat(65);
        for code in ["", "two words", "a-b", "é", long.as_str()] {
            let found = codex(&json!({"codex_error_info": code}));
            is(found, Kind::Other, None, None);
            let found = claude(&record(json!({"error": "server_error", "apiError": code})));
            is(found, Kind::Overloaded, None, None);
        }
        assert!(checked_code(&long[1..]).is_some());
        // The kind was found before.
        let info = json!({"two words": {"http_status_code": 401}});
        let found = codex(&json!({"codex_error_info": info}));
        is(found, Kind::SignedOut, None, Some(401));
    }
}
