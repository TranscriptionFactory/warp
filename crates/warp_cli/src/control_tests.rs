use clap::Parser;

use super::*;
use crate::{Args, Command};

fn parse(args: &[&str]) -> Result<ControlCommand, clap::Error> {
    let argv = ["warp", "control"].into_iter().chain(args.iter().copied());
    match Args::try_parse_from(argv)?.command {
        Some(Command::Control(command)) => Ok(command),
        other => panic!("expected a control command, got {other:?}"),
    }
}

#[test]
fn parses_actions_and_status() {
    assert_eq!(parse(&["actions"]).unwrap(), ControlCommand::Actions);
    assert_eq!(parse(&["status"]).unwrap(), ControlCommand::Status);
}

#[test]
fn parses_do_with_and_without_window() {
    assert_eq!(
        parse(&["do", "new_tab"]).unwrap(),
        ControlCommand::Do {
            name: "new_tab".into(),
            window: None
        }
    );
    assert_eq!(
        parse(&["do", "new_tab", "--window", "3"]).unwrap(),
        ControlCommand::Do {
            name: "new_tab".into(),
            window: Some(3)
        }
    );
}

#[test]
fn parses_shot_with_and_without_window() {
    assert_eq!(
        parse(&["shot", "out.png"]).unwrap(),
        ControlCommand::Shot {
            path: "out.png".into(),
            window: None
        }
    );
    assert_eq!(
        parse(&["shot", "out.png", "--window", "3"]).unwrap(),
        ControlCommand::Shot {
            path: "out.png".into(),
            window: Some(3)
        }
    );
}

#[test]
fn do_and_shot_require_their_argument() {
    assert!(parse(&["do"]).is_err());
    assert!(parse(&["shot"]).is_err());
}
