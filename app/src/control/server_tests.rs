use super::*;

#[test]
fn a_request_line_parses_with_or_without_its_newline() {
    assert_eq!(parse_request(b"{\"cmd\":\"status\"}\n"), Ok(Request::Status));
    assert_eq!(parse_request(b"{\"cmd\":\"actions\"}"), Ok(Request::Actions));
}

#[test]
fn a_malformed_line_gets_a_bad_request_error() {
    let reply = parse_request(b"{\"cmd\":\"nope\"}\n").unwrap_err();
    assert!(!reply.ok);
    assert!(reply.error.unwrap().starts_with("bad request: "));
}

#[test]
fn a_line_over_the_cap_is_rejected() {
    let mut bytes = vec![b' '; MAX_REQUEST_BYTES + 1];
    let reply = parse_request(&bytes).unwrap_err();
    assert_eq!(
        reply.error.as_deref(),
        Some(format!("bad request: longer than {MAX_REQUEST_BYTES} bytes").as_str())
    );

    // A line of exactly the cap plus its newline is within it.
    bytes.truncate(MAX_REQUEST_BYTES - b"{\"cmd\":\"status\"}".len());
    bytes.extend_from_slice(b"{\"cmd\":\"status\"}\n");
    assert_eq!(parse_request(&bytes), Ok(Request::Status));
}
