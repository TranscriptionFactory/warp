use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

use super::*;

#[test]
fn round_trip_sends_one_json_line_and_parses_the_reply() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("control.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        stream.write_all(b"{\"ok\":true,\"result\":[1]}\n").unwrap();
        line
    });

    let request = Request::Do {
        name: "new_tab".into(),
        window: Some(WindowId::from_usize(3)),
    };
    let reply = request_over(&path, &request, Duration::from_secs(5)).unwrap();

    assert_eq!(
        server.join().unwrap(),
        format!("{}\n", serde_json::to_string(&request).unwrap())
    );
    assert_eq!(reply, Reply::ok([1]));
}

#[test]
fn missing_socket_is_not_listening() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("absent.sock");
    let err = request_over(&path, &Request::Status, Duration::from_secs(1)).unwrap_err();
    assert!(matches!(err, ClientError::NotListening(_)), "{err}");
    assert!(err.to_string().starts_with("no running window is listening at "));
}

#[test]
fn malformed_reply_names_the_socket() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("control.sock");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        stream.write_all(b"not json\n").unwrap();
    });
    let err = request_over(&path, &Request::Actions, Duration::from_secs(5)).unwrap_err();
    server.join().unwrap();
    assert!(matches!(err, ClientError::MalformedReply { .. }), "{err}");
}

#[test]
fn shot_path_is_made_absolute() {
    let (request, timeout) = into_request(ControlCommand::Shot {
        path: "out.png".into(),
        window: None,
    })
    .unwrap();
    let Request::Shot { path, .. } = request else {
        panic!("expected a shot request");
    };
    assert!(path.is_absolute());
    assert_eq!(timeout, SHOT_TIMEOUT);
}
