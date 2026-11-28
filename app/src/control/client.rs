//! The `control` subcommand: one request over the control socket, one reply
//! printed.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::Duration;

use warp_cli::control::ControlCommand;
use warpui::WindowId;

use super::protocol::{Reply, Request};
use super::socket_path;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);
const SHOT_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, thiserror::Error)]
enum ClientError {
    #[error(
        "no running window is listening at {}; enable the control socket setting and start the app",
        .0.display()
    )]
    NotListening(PathBuf),
    #[error("{}: {context}: {source}", path.display())]
    Io {
        path: PathBuf,
        context: &'static str,
        source: std::io::Error,
    },
    #[error("{}: malformed reply: {source}", path.display())]
    MalformedReply {
        path: PathBuf,
        source: serde_json::Error,
    },
}

/// Runs `command` against the running app and returns the process exit code:
/// 0 on success, 1 on an error reply or a failed exchange, 2 when no window is
/// listening.
pub fn run(command: ControlCommand) -> i32 {
    let (request, timeout) = match into_request(command) {
        Ok(parts) => parts,
        Err(err) => {
            eprintln!("{err}");
            return 1;
        }
    };
    let Some(path) = socket_path() else {
        eprintln!("no running window is listening: the config directory is unknown");
        return 2;
    };

    match request_over(&path, &request, timeout) {
        Ok(Reply { ok: true, result, .. }) => {
            let result = result.unwrap_or(serde_json::Value::Null);
            match serde_json::to_string_pretty(&result) {
                Ok(text) => {
                    println!("{text}");
                    0
                }
                Err(err) => {
                    eprintln!("{}: could not print the result: {err}", path.display());
                    1
                }
            }
        }
        Ok(Reply { error, .. }) => {
            eprintln!("{}", error.unwrap_or_else(|| "the request failed".to_owned()));
            1
        }
        Err(err @ ClientError::NotListening(_)) => {
            eprintln!("{err}");
            2
        }
        Err(err) => {
            eprintln!("{err}");
            1
        }
    }
}

fn into_request(command: ControlCommand) -> Result<(Request, Duration), String> {
    Ok(match command {
        ControlCommand::Actions => (Request::Actions, REQUEST_TIMEOUT),
        ControlCommand::Status => (Request::Status, REQUEST_TIMEOUT),
        ControlCommand::Do { name, window } => (
            Request::Do {
                name,
                window: window.map(WindowId::from_usize),
            },
            REQUEST_TIMEOUT,
        ),
        ControlCommand::Shot { path, window } => {
            let path = std::path::absolute(&path)
                .map_err(|err| format!("{}: could not make the path absolute: {err}", path.display()))?;
            (
                Request::Shot {
                    path,
                    window: window.map(WindowId::from_usize),
                },
                SHOT_TIMEOUT,
            )
        }
    })
}

/// Sends `request` as one JSON line to the socket at `path` and reads one
/// reply line.
fn request_over(path: &Path, request: &Request, timeout: Duration) -> Result<Reply, ClientError> {
    let io_err = |context| {
        move |source| ClientError::Io {
            path: path.to_owned(),
            context,
            source,
        }
    };

    let mut stream =
        UnixStream::connect(path).map_err(|_| ClientError::NotListening(path.to_owned()))?;
    stream
        .set_read_timeout(Some(timeout))
        .and_then(|()| stream.set_write_timeout(Some(timeout)))
        .map_err(io_err("could not set timeouts"))?;

    let mut line = serde_json::to_vec(request).map_err(|err| ClientError::Io {
        path: path.to_owned(),
        context: "could not encode the request",
        source: err.into(),
    })?;
    line.push(b'\n');
    stream.write_all(&line).map_err(io_err("could not send the request"))?;

    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(io_err("could not read the reply"))?;
    serde_json::from_str(&reply).map_err(|source| ClientError::MalformedReply {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
