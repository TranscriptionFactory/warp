use serde_json::json;

use super::*;

#[test]
fn requests_use_the_documented_json_shape() {
    let cases = [
        (r#"{"cmd":"actions"}"#, Request::Actions),
        (r#"{"cmd":"status"}"#, Request::Status),
        (
            r#"{"cmd":"do","name":"workspace:new_tab"}"#,
            Request::Do {
                name: "workspace:new_tab".into(),
                window: None,
            },
        ),
        (
            r#"{"cmd":"shot","path":"/a/b.png"}"#,
            Request::Shot {
                path: "/a/b.png".into(),
                window: None,
            },
        ),
    ];
    for (line, request) in cases {
        assert_eq!(serde_json::from_str::<Request>(line).unwrap(), request);
        assert_eq!(serde_json::to_string(&request).unwrap(), line);
    }
}

#[test]
fn a_window_id_is_a_plain_number() {
    let request: Request = serde_json::from_str(r#"{"cmd":"do","name":"x","window":3}"#).unwrap();
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({"cmd": "do", "name": "x", "window": 3})
    );
}

#[test]
fn replies_carry_a_result_or_an_error() {
    assert_eq!(
        serde_json::to_value(Reply::ok(json!({"n": 1}))).unwrap(),
        json!({"ok": true, "result": {"n": 1}})
    );
    assert_eq!(
        serde_json::to_value(Reply::error("no window")).unwrap(),
        json!({"ok": false, "error": "no window"})
    );
}
