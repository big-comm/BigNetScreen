//! Which player shows the mirrored picture on the receiver, read from the
//! build the receiver reports before the session starts.
//!
//! Google Cast 3.74 moved mirroring on Google TV from its own player into
//! Chromium's media pipeline, which times frames differently: what keeps the
//! picture closest to the screen on one costs delay on the other.

use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use serde_json::Value;

/// The port of the receiver's setup API, which answers without pairing.
const SETUP_PORT: u16 = 8008;
/// How long one read of the build may take; a receiver gets two.
const BUILD_TIMEOUT: Duration = Duration::from_secs(3);
/// The first Google Cast release that mirrors through Chromium.
const CHROMIUM_RELEASE: (u32, u32) = (3, 74);

/// How a receiver decides when to show a mirrored frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    /// Its own player (Google Cast before 3.74, older Chromecasts): a frame
    /// shows at the sender's time for it plus the playout delay, so any
    /// delay asked for is delay on the screen.
    Scheduled,
    /// Chromium's media pipeline: frames show by their timestamps against a
    /// clock started with the first one, which only stops, and with sound
    /// the clock is the sound's, 200 ms of it queued.
    Chromium,
}

impl Playback {
    /// The player of the receiver at `ip`. A receiver whose build cannot be
    /// read is taken for Chromium: its settings also play on the older
    /// player, where the reverse costs the picture its start.
    pub async fn of_receiver(ip: IpAddr) -> Self {
        let url = format!(
            "http://{}/setup/eureka_info",
            SocketAddr::new(ip, SETUP_PORT)
        );
        let mut revision = None;
        if let Some(endpoint) = nd_dlna::upnp::Endpoint::parse(&url) {
            for _ in 0..2 {
                revision = tokio::time::timeout(BUILD_TIMEOUT, nd_dlna::upnp::describe(&endpoint))
                    .await
                    .ok()
                    .and_then(|body| body.ok())
                    .and_then(|body| build_revision(&body));
                if revision.is_some() {
                    break;
                }
            }
        }
        let Some(revision) = revision else {
            tracing::warn!(%ip, "the receiver's build could not be read; mirroring as to Chromium");
            return Self::Chromium;
        };
        let playback = Self::of_build(&revision);
        tracing::info!(%revision, ?playback, "receiver build");
        playback
    }

    /// The player of a `cast_build_revision`, such as `3.72.446070` or
    /// `3.74.mediashell_clone_374_20260921.00_RC04.1015735464`.
    fn of_build(revision: &str) -> Self {
        let mut parts = revision.split('.').map(str::parse::<u32>);
        match (parts.next(), parts.next()) {
            (Some(Ok(major)), Some(Ok(minor))) if (major, minor) < CHROMIUM_RELEASE => {
                Self::Scheduled
            }
            _ => Self::Chromium,
        }
    }
}

/// `cast_build_revision` of a setup API answer.
fn build_revision(body: &str) -> Option<String> {
    let answer: Value = serde_json::from_str(body).ok()?;
    answer
        .get("cast_build_revision")?
        .as_str()
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Revisions as Google TV and Chromecast receivers report them.
    #[test]
    fn build_decides_the_player() {
        let table = [
            ("3.72.446070", Playback::Scheduled),
            ("1.56.500000", Playback::Scheduled),
            (
                "3.74.mediashell_clone_374_20260921.00_RC04.1015735464",
                Playback::Chromium,
            ),
            ("3.75.1", Playback::Chromium),
            ("4.0.1", Playback::Chromium),
            ("3", Playback::Chromium),
            ("", Playback::Chromium),
            ("next.build", Playback::Chromium),
        ];
        for (revision, playback) in table {
            assert_eq!(Playback::of_build(revision), playback, "{revision}");
        }
    }

    /// An answer as a Google TV gives it.
    #[test]
    fn revision_read_from_the_setup_answer() {
        let body = r#"{"build_version":"1015735464","cast_build_revision":"3.74.mediashell_clone_374_20260921.00_RC04.1015735464","connected":true}"#;
        assert_eq!(
            build_revision(body).as_deref(),
            Some("3.74.mediashell_clone_374_20260921.00_RC04.1015735464")
        );
        for body in [
            "",
            "{}",
            r#"{"build_info":{"cast_build_revision":7}}"#,
            "<html>",
        ] {
            assert_eq!(build_revision(body), None, "{body}");
        }
    }
}
