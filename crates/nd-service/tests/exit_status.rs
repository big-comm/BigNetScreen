//! The exit statuses docs/command-line.md promises.

use std::process::Command;

fn status(program: &str, args: &[&str]) -> i32 {
    Command::new(program)
        .args(args)
        // No session bus: a command that reaches it fails as an unreachable
        // service would, and nothing here can start the real one.
        .env(
            "DBUS_SESSION_BUS_ADDRESS",
            "unix:path=/nonexistent/bignetscreen-test-bus",
        )
        .output()
        .expect("the program runs")
        .status
        .code()
        .expect("the program exits rather than being killed")
}

#[test]
fn client_exit_statuses() {
    let ctl = env!("CARGO_BIN_EXE_bignetscreenctl");
    assert_eq!(status(ctl, &["--help"]), 0);
    assert_eq!(status(ctl, &["frobnicate"]), 2);
    assert_eq!(status(ctl, &["cast"]), 2);
    assert_eq!(status(ctl, &["media", "seek", "abc"]), 2);
    assert_eq!(status(ctl, &["media", "frob"]), 2);
    assert_eq!(status(ctl, &["media", "volume", "5"]), 2);
    assert_eq!(status(ctl, &["media", "seek-to", "-3"]), 2);
    assert_eq!(status(ctl, &["cast", "tv", "bogus"]), 2);
    assert_eq!(status(ctl, &["list"]), 1);
}

#[test]
fn service_exit_statuses() {
    let service = env!("CARGO_BIN_EXE_bignetscreend");
    assert_eq!(status(service, &["--help"]), 0);
    assert_eq!(status(service, &["--version"]), 0);
    assert_eq!(status(service, &["--frobnicate"]), 2);
}
