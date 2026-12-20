//! Ghost mode: requests that tell other people you are here are answered
//! locally instead of being sent. Method names from TDLib's `td_api.tl`:
//! `viewMessages` (read receipts), `sendChatAction` (typing),
//! `setOption` with `name` = `online` and a true value (online status),
//! `openStory` (story views).
//!
//! A suppressed request is swapped for `testCallEmpty` with the same
//! `@extra`: TDLib answers `ok` without touching the network, so the
//! caller's bookkeeping stays as it was.

use serde_json::Value;

/// Request types ghost mode never sends.
const SUPPRESSED: [&str; 3] = ["viewMessages", "sendChatAction", "openStory"];

/// The replacement for `request`, or `None` to send it as it is.
pub fn rewrite(request: &str) -> Option<String> {
    // Cheap check before parsing: most requests are none of these.
    let candidate = SUPPRESSED
        .iter()
        .any(|t| request.contains(t))
        || request.contains("\"online\"");
    if !candidate {
        return None;
    }
    let value: Value = serde_json::from_str(request).ok()?;
    let kind = value.get("@type")?.as_str()?;
    let suppress = SUPPRESSED.contains(&kind) || is_going_online(kind, &value);
    if !suppress {
        return None;
    }
    let mut empty = serde_json::Map::new();
    empty.insert("@type".into(), Value::String("testCallEmpty".into()));
    if let Some(extra) = value.get("@extra") {
        empty.insert("@extra".into(), extra.clone());
    }
    Some(Value::Object(empty).to_string())
}

fn is_going_online(kind: &str, value: &Value) -> bool {
    kind == "setOption"
        && value.get("name").and_then(Value::as_str) == Some("online")
        && value
            .get("value")
            .and_then(|v| v.get("value"))
            .and_then(Value::as_bool)
            == Some(true)
}

#[cfg(test)]
mod tests {
    use super::rewrite;

    #[test]
    fn read_receipts_typing_and_online_are_swapped() {
        let out = rewrite(r#"{"@type":"viewMessages","chat_id":1,"message_ids":[2],"@extra":"7"}"#)
            .expect("swapped");
        assert_eq!(out, r#"{"@extra":"7","@type":"testCallEmpty"}"#);
        assert!(rewrite(r#"{"@type":"sendChatAction","chat_id":1}"#).is_some());
        assert!(rewrite(r#"{"@type":"openStory","story_poster_chat_id":1,"story_id":2}"#).is_some());
        assert!(
            rewrite(r#"{"@type":"setOption","name":"online","value":{"@type":"optionValueBoolean","value":true}}"#)
                .is_some()
        );
    }

    #[test]
    fn everything_else_passes() {
        assert!(rewrite(r#"{"@type":"sendMessage","chat_id":1}"#).is_none());
        assert!(
            rewrite(r#"{"@type":"setOption","name":"online","value":{"@type":"optionValueBoolean","value":false}}"#)
                .is_none()
        );
        // Text that merely mentions a method is not that method.
        assert!(rewrite(r#"{"@type":"sendMessage","text":"viewMessages"}"#).is_none());
    }
}
