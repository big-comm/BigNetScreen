//! A file sent as an MPEG transport stream must announce its picture in the
//! very first program table.
//!
//! An integration test, not a unit test beside the pipeline code: it encodes
//! for real, and run alongside the unit tests it would starve the
//! timing-sensitive Miracast playback test of CPU.

use gst::prelude::*;
use gstreamer as gst;
use nd_core::pipeline::{self, AudioSource, PipelineGuard, StreamConfig, VideoSource, VideoTarget};

#[test]
fn first_pmt_announces_the_picture() {
    pipeline::init().unwrap();
    let path = std::env::temp_dir().join(format!("nd-first-pmt-{}.webm", std::process::id()));
    write_fixture(&format!(
        "webmmux name=mux ! filesink location=\"{}\" \
         videotestsrc num-buffers=60 ! video/x-raw,width=320,height=240,framerate=30/1 \
         ! vp8enc deadline=1 ! mux. \
         audiotestsrc num-buffers=94 ! audio/x-raw,rate=48000 ! vorbisenc ! mux.",
        path.display()
    ));

    let cfg = StreamConfig {
        width: 320,
        height: 240,
        audio: AudioSource::MediaFile { track: Some(0) },
        ..Default::default()
    };
    let source = VideoSource::Media {
        source: nd_core::media::MediaSource::File(path.clone()),
        kind: nd_core::media::MediaKind::Video,
        title: "first table".into(),
        subtitle: None,
    };
    let description =
        pipeline::ts_http_pipeline_description(&cfg, &source, VideoTarget::Exact((320, 240)), None);
    let start = description.find("multisocketsink").unwrap();
    let end = description[start..].find(" audiomixer").unwrap() + start;
    let description = format!(
        "{}appsink name=ts sync=false{}",
        &description[..start],
        &description[end..]
    );
    let (built, _events) = pipeline::build_pipeline(&description, cfg.latency_ms()).unwrap();
    let guard = PipelineGuard::new(built);
    guard.pipeline().set_state(gst::State::Playing).unwrap();
    let sink = guard.pipeline().by_name("ts").unwrap();

    // Pull the multiplex until its first program table has gone by.
    let mut ts = Vec::new();
    let stream_types = loop {
        let sample = sink
            .emit_by_name::<Option<gst::Sample>>(
                "try-pull-sample",
                &[&gst::ClockTime::from_seconds(5)],
            )
            .expect("the multiplex must produce data");
        ts.extend_from_slice(&sample.buffer().unwrap().map_readable().unwrap());
        if let Some(types) = first_pmt_stream_types(&ts) {
            break types;
        }
    };
    drop(guard);
    std::fs::remove_file(&path).unwrap();
    assert!(
        stream_types.contains(&0x1b) && stream_types.contains(&0x0f),
        "the first program table must list H.264 and AAC, got {stream_types:x?}"
    );
}

#[test]
fn position_tracks_playback() {
    use nd_core::media::{FilePlaybackControl, MediaKind, MediaSource, PlaybackStart};
    pipeline::init().unwrap();
    let path = std::env::temp_dir().join(format!("nd-position-{}.webm", std::process::id()));
    write_fixture(&format!(
        "webmmux name=mux ! filesink location=\"{}\" \
         videotestsrc num-buffers=600 ! video/x-raw,width=160,height=90,framerate=30/1 \
         ! vp8enc deadline=1 ! mux. \
         audiotestsrc num-buffers=938 ! audio/x-raw,rate=48000 ! vorbisenc ! mux.",
        path.display()
    ));

    let video = VideoSource::Media {
        source: MediaSource::File(path.clone()),
        kind: MediaKind::Video,
        title: "position".into(),
        subtitle: None,
    };
    let description = format!(
        "{} ! fakesink sync=false {} ! fakesink sync=false",
        video.description(),
        AudioSource::MediaFile { track: Some(0) }.description()
    );
    let (built, _events) = pipeline::build_pipeline(&description, 0).unwrap();
    let guard = PipelineGuard::new(built);
    let control = FilePlaybackControl::default();
    control.attach(guard.pipeline());
    control
        .prepare(PlaybackStart {
            seconds: 5.0,
            paused: false,
            volume: 1.0,
            muted: false,
            height: 0,
        })
        .unwrap();
    guard.pipeline().set_state(gst::State::Playing).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(1500));
    let seconds = control.state().seconds;
    drop(guard);
    std::fs::remove_file(&path).unwrap();
    // The decoder had read far past this: the file is 20 s and local.
    assert!(
        (5.8..7.5).contains(&seconds),
        "1.5 s after starting at 5 s, playback is at {seconds} s"
    );
}

/// A seek while playing starts the sound and the picture again at the same
/// running time, also with no sound chosen or none in the file: the mixer
/// once kept its own clock and stamped the sound seconds ahead.
#[test]
fn seek_moves_sound_with_picture() {
    use nd_core::media::{FilePlaybackControl, MediaCommand, MediaKind, MediaSource};
    pipeline::init().unwrap();
    let path = std::env::temp_dir().join(format!("nd-seek-{}.webm", std::process::id()));
    write_fixture(&format!(
        "webmmux name=mux ! filesink location=\"{}\" \
         videotestsrc num-buffers=600 ! video/x-raw,width=160,height=90,framerate=30/1 \
         ! vp8enc deadline=1 ! mux. \
         audiotestsrc num-buffers=938 ! audio/x-raw,rate=48000 ! vorbisenc ! mux.",
        path.display()
    ));
    let silent = std::env::temp_dir().join(format!("nd-seek-silent-{}.webm", std::process::id()));
    write_fixture(&format!(
        "videotestsrc num-buffers=600 ! video/x-raw,width=160,height=90,framerate=30/1 \
         ! vp8enc deadline=1 ! webmmux ! filesink location=\"{}\"",
        silent.display()
    ));
    for (film, track) in [(&path, Some(0)), (&path, None), (&silent, Some(0))] {
        let video = VideoSource::Media {
            source: MediaSource::File(film.clone()),
            kind: MediaKind::Video,
            title: "seek".into(),
            subtitle: None,
        };
        let description = format!(
            "{} ! appsink name=picture sync=false max-buffers=1 drop=true {} \
             ! appsink name=sound sync=false max-buffers=1 drop=true",
            video.description(),
            AudioSource::MediaFile { track }.description()
        );
        let (built, _events) = pipeline::build_pipeline(&description, 0).unwrap();
        let guard = PipelineGuard::new(built);
        let control = FilePlaybackControl::default();
        control.attach(guard.pipeline());
        guard.pipeline().set_state(gst::State::Playing).unwrap();
        let running = |name: &str| {
            let sample = guard
                .pipeline()
                .by_name(name)
                .unwrap()
                .emit_by_name::<Option<gst::Sample>>(
                    "try-pull-sample",
                    &[&gst::ClockTime::from_seconds(5)],
                )
                .unwrap_or_else(|| panic!("{name} must flow ({film:?}, {track:?})"));
            let segment = sample
                .segment()
                .unwrap()
                .downcast_ref::<gst::ClockTime>()
                .unwrap()
                .clone();
            segment.to_running_time(sample.buffer().unwrap().pts().unwrap())
        };
        // Two seconds in, so a sound that keeps its clock is two ahead.
        while running("picture").is_none_or(|time| time < gst::ClockTime::from_seconds(2)) {}
        control
            .command(&MediaCommand::SeekTo(10.0))
            .unwrap_or_else(|err| panic!("the seek must be taken ({film:?}, {track:?}): {err}"));
        // What the sinks held from before the seek drains first.
        let after = |name: &str| {
            let mut time = running(name).unwrap();
            while time > gst::ClockTime::from_mseconds(500) {
                time = running(name).unwrap();
            }
            time
        };
        let (picture, sound) = (after("picture"), after("sound"));
        drop(guard);
        assert!(
            picture.absdiff(sound) < gst::ClockTime::from_mseconds(300),
            "after the seek the picture is at {picture} and the sound at {sound} ({film:?}, {track:?})"
        );
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(&silent).unwrap();
}

/// Subtitle text is drawn in the player's style: here large and red, without
/// outline, where the overlay's own default is small and white. The picture
/// reaches the overlay with color at half resolution, so thin red strokes
/// blur: only large letters keep a solid red inside.
#[test]
fn subtitle_text_takes_the_style() {
    use nd_core::media::{FilePlaybackControl, MediaKind, MediaSource, Subtitle};
    use nd_core::subtitles::{Argb, SubtitleStyle};
    pipeline::init().unwrap();
    let dir = std::env::temp_dir();
    let film = dir.join(format!("nd-styled-{}.webm", std::process::id()));
    let lines = dir.join(format!("nd-styled-{}.srt", std::process::id()));
    write_fixture(&format!(
        "videotestsrc num-buffers=60 pattern=black ! video/x-raw,width=640,height=360,framerate=30/1 \
         ! vp8enc deadline=1 ! webmmux ! filesink location=\"{}\"",
        film.display()
    ));
    std::fs::write(&lines, "1\n00:00:00,000 --> 00:00:10,000\nHHHH\n").unwrap();
    let red_pixels = |style: SubtitleStyle| {
        let video = VideoSource::Media {
            source: MediaSource::File(film.clone()),
            kind: MediaKind::Video,
            title: "styled".into(),
            subtitle: Some(Subtitle::File(lines.clone())),
        };
        let description = format!(
            "{} ! videoconvert ! video/x-raw,format=RGB ! appsink name=picture sync=false {} ! fakesink sync=false",
            video.description(),
            AudioSource::MediaFile { track: None }.description()
        );
        let (built, _events) = pipeline::build_pipeline(&description, 0).unwrap();
        let guard = PipelineGuard::new(built);
        FilePlaybackControl::with_subtitle_style(style).attach(guard.pipeline());
        guard.pipeline().set_state(gst::State::Playing).unwrap();
        let sink = guard.pipeline().by_name("picture").unwrap();
        let mut most = 0;
        for _ in 0..30 {
            let Some(sample) = sink.emit_by_name::<Option<gst::Sample>>(
                "try-pull-sample",
                &[&gst::ClockTime::from_seconds(5)],
            ) else {
                break;
            };
            let map = sample.buffer().unwrap().map_readable().unwrap();
            let red = map
                .as_slice()
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|[r, g, b]| *r > 200 && *g < 80 && *b < 80)
                .count();
            most = most.max(red);
        }
        most
    };
    let red = red_pixels(SubtitleStyle {
        size: 240,
        color: Argb(0xFFFF_0000),
        outline_size: 0.0,
        ..SubtitleStyle::default()
    });
    let white = red_pixels(SubtitleStyle::default());
    std::fs::remove_file(&film).unwrap();
    std::fs::remove_file(&lines).unwrap();
    assert!(red > 100, "the red style drew {red} red pixels");
    assert_eq!(white, 0, "the default style is white");
}

#[test]
fn original_size_comes_from_file() {
    use nd_core::media::{MediaSource, tv_frame};
    pipeline::init().unwrap();
    let path = std::env::temp_dir().join(format!("nd-tv-frame-{}.webm", std::process::id()));
    write_fixture(&format!(
        "videotestsrc num-buffers=5 ! video/x-raw,width=640,height=268,framerate=24/1 \
         ! vp8enc deadline=1 ! webmmux ! filesink location=\"{}\"",
        path.display()
    ));
    let frame = tv_frame(&MediaSource::File(path.clone()), 0);
    std::fs::remove_file(&path).unwrap();
    // 2.39:1 at 640 wide: the 16:9 frame that holds it.
    assert_eq!(frame, Some((640, 360)));
    // Unreadable: no guess.
    assert_eq!(tv_frame(&MediaSource::File(path), 0), None);
}

/// The tracks a player chose are the ones sent: an audio track by its place
/// or none, a subtitle track by its place, or a subtitle file, which a start
/// past the beginning moves with the picture.
#[test]
fn chosen_tracks_are_sent() {
    use nd_core::media::{Subtitle, TrackChoice};
    pipeline::init().unwrap();
    let temp =
        |name: &str| std::env::temp_dir().join(format!("nd-tracks-{}-{name}", std::process::id()));
    let (first, second, beside, film) = (
        temp("a.srt"),
        temp("b.srt"),
        temp("c.srt"),
        temp("film.mkv"),
    );
    std::fs::write(&first, "1\n00:00:00,000 --> 00:00:20,000\nFIRST\n").unwrap();
    std::fs::write(&second, "1\n00:00:00,000 --> 00:00:20,000\nSECOND\n").unwrap();
    std::fs::write(
        &beside,
        "1\n00:00:00,000 --> 00:00:04,000\nEARLY\n\n2\n00:00:04,000 --> 00:00:20,000\nLATE\n",
    )
    .unwrap();
    write_fixture(&format!(
        "matroskamux name=mux ! filesink location=\"{}\" \
         videotestsrc num-buffers=300 ! video/x-raw,width=160,height=90,framerate=30/1 \
         ! vp8enc deadline=1 ! mux. \
         audiotestsrc num-buffers=469 freq=440 ! audio/x-raw,rate=48000,channels=1 ! vorbisenc ! mux. \
         audiotestsrc num-buffers=469 freq=880 ! audio/x-raw,rate=48000,channels=1 ! vorbisenc ! mux. \
         filesrc location=\"{}\" ! subparse ! mux. \
         filesrc location=\"{}\" ! subparse ! mux.",
        film.display(),
        first.display(),
        second.display()
    ));

    let first_track = TrackChoice {
        audio: Some(0),
        subtitle: Some(Subtitle::Track(1)),
        ..TrackChoice::default()
    };
    assert_eq!(
        play_tracks(&film, first_track, 0.0),
        (Some(440), "SECOND".into())
    );
    let second_track = TrackChoice {
        audio: Some(1),
        subtitle: Some(Subtitle::Track(0)),
        ..TrackChoice::default()
    };
    assert_eq!(
        play_tracks(&film, second_track, 0.0),
        (Some(880), "FIRST".into())
    );
    let silent_with_file = TrackChoice {
        audio: None,
        subtitle: Some(Subtitle::File(beside.clone())),
        ..TrackChoice::default()
    };
    assert_eq!(
        play_tracks(&film, silent_with_file, 6.0),
        (None, "LATE".into())
    );
    for path in [first, second, beside, film] {
        std::fs::remove_file(path).unwrap();
    }
}

/// Plays `film` with `tracks` from `seconds` for half a second: the pitch of
/// the sound sent in hertz, `None` for silence, and the subtitle shown.
fn play_tracks(
    film: &std::path::Path,
    tracks: nd_core::media::TrackChoice,
    seconds: f64,
) -> (Option<u32>, String) {
    use nd_core::media::{FilePlaybackControl, MediaKind, MediaSource, PlaybackStart};
    let video = VideoSource::Media {
        source: MediaSource::File(film.to_path_buf()),
        kind: MediaKind::Video,
        title: "tracks".into(),
        subtitle: tracks.subtitle.clone(),
    };
    let description = format!(
        "{} ! fakesink sync=false {} ! audioconvert \
         ! audio/x-raw,format=S16LE,channels=1,rate=48000 ! appsink name=sound sync=false",
        video.description(),
        AudioSource::MediaFile {
            track: tracks.audio
        }
        .description()
    );
    let (built, _events) =
        pipeline::build_pipeline(&description, 0).expect("the track pipeline must build");
    let guard = PipelineGuard::new(built);
    let (texts, drawn) = std::sync::mpsc::channel();
    let segment = std::sync::Mutex::new(gst::FormattedSegment::<gst::ClockTime>::new());
    guard
        .pipeline()
        .by_name(pipeline::FILE_SUBTITLES_NAME)
        .expect("a chosen subtitle has its overlay")
        .static_pad("subtitle_sink")
        .expect("the overlay takes subtitles")
        .add_probe(
            gst::PadProbeType::BUFFER | gst::PadProbeType::EVENT_DOWNSTREAM,
            move |_, info| {
                if let Some(gst::EventView::Segment(event)) = info.event().map(|e| e.view())
                    && let Ok(time) = event.segment().clone().downcast::<gst::ClockTime>()
                {
                    *segment.lock().expect("the segment lock is never poisoned") = time;
                }
                if let Some(buffer) = info.buffer()
                    && let (Some(pts), Some(duration)) = (buffer.pts(), buffer.duration())
                {
                    let segment = segment.lock().expect("the segment lock is never poisoned");
                    // When on the picture's clock the line shows: a line
                    // that began before the start shows from the start.
                    let from = segment.to_running_time(pts.max(segment.start().unwrap_or(pts)));
                    let until = segment.to_running_time(pts + duration);
                    let map = buffer
                        .map_readable()
                        .expect("a subtitle buffer is readable");
                    let text = String::from_utf8_lossy(&map).trim().to_string();
                    let _ = texts.send((text, from, until));
                }
                gst::PadProbeReturn::Ok
            },
        );
    let control = FilePlaybackControl::default();
    control.attach(guard.pipeline());
    control
        .prepare(PlaybackStart {
            seconds,
            paused: false,
            volume: 1.0,
            muted: false,
            height: 0,
        })
        .expect("the start must be accepted");
    guard
        .pipeline()
        .set_state(gst::State::Playing)
        .expect("the track pipeline must play");
    let sound = guard
        .pipeline()
        .by_name("sound")
        .expect("the description names its sink");
    let mut samples = Vec::new();
    while samples.len() < 48_000 / 2 {
        let sample = sound
            .emit_by_name::<Option<gst::Sample>>(
                "try-pull-sample",
                &[&gst::ClockTime::from_seconds(5)],
            )
            .expect("the sound branch must produce data");
        let map = sample
            .buffer()
            .and_then(|buffer| buffer.map_readable().ok())
            .expect("a sound sample is readable");
        samples.extend(
            map.as_slice()
                .as_chunks::<2>()
                .0
                .iter()
                .map(|bytes| i16::from_le_bytes(*bytes)),
        );
    }
    // The line on the picture a quarter second in. The start's preroll may
    // have passed a line the seek then dropped, so the last one wins.
    let moment = gst::ClockTime::from_mseconds(250);
    let text = drawn
        .try_iter()
        .filter(|(_, from, until)| {
            from.is_some_and(|from| from <= moment) && until.is_some_and(|until| moment < until)
        })
        .map(|(text, _, _)| text)
        .last()
        .expect("a subtitle must be on the picture");
    drop(guard);
    // The mixer fills the moments the file is late with silence, so the
    // tone is told by its strength at each pitch rather than by counting.
    let (low, high) = (strength(&samples, 440.0), strength(&samples, 880.0));
    let pitch = if samples.iter().all(|sample| sample.unsigned_abs() < 1000) {
        None
    } else if low > 10.0 * high {
        Some(440)
    } else if high > 10.0 * low {
        Some(880)
    } else {
        panic!("neither tone stands out: 440 Hz at {low}, 880 Hz at {high}");
    };
    (pitch, text)
}

/// The strength of `hertz` in 48 kHz `samples` (the Goertzel algorithm).
fn strength(samples: &[i16], hertz: f64) -> f64 {
    let coefficient = 2.0 * (2.0 * std::f64::consts::PI * hertz / 48_000.0).cos();
    let (mut previous, mut before) = (0.0, 0.0);
    for sample in samples {
        let current = f64::from(*sample) + coefficient * previous - before;
        (before, previous) = (previous, current);
    }
    previous * previous + before * before - coefficient * previous * before
}

/// Writes a test media file with a `gst-launch` description, until it ends.
fn write_fixture(description: &str) {
    let fixture = gst::parse::launch(description)
        .expect("the fixture description must parse")
        .downcast::<gst::Pipeline>()
        .expect("a launch line with several elements is a pipeline");
    let guard = PipelineGuard::new(fixture);
    guard
        .pipeline()
        .set_state(gst::State::Playing)
        .expect("the fixture pipeline must start");
    let message = guard
        .pipeline()
        .bus()
        .expect("a pipeline has a bus")
        .timed_pop_filtered(
            gst::ClockTime::from_seconds(20),
            &[gst::MessageType::Eos, gst::MessageType::Error],
        )
        .expect("the fixture pipeline must finish");
    assert_eq!(message.type_(), gst::MessageType::Eos, "{message:?}");
}

/// The stream types listed by the first PMT section (PID 0x20, payload unit
/// start) in a run of 188-byte transport packets.
fn first_pmt_stream_types(ts: &[u8]) -> Option<Vec<u8>> {
    let packet = ts.as_chunks::<188>().0.iter().find(|p| {
        p[0] == 0x47 && (u16::from(p[1] & 0x1f) << 8 | u16::from(p[2])) == 0x20 && p[1] & 0x40 != 0
    })?;
    let payload = nd_core::stream_server::ts_payload(packet)?;
    let table = &payload[1 + usize::from(payload[0])..];
    let section_length = usize::from(table[1] & 0x0f) << 8 | usize::from(table[2]);
    let mut i = 12 + (usize::from(table[10] & 0x0f) << 8 | usize::from(table[11]));
    let mut types = Vec::new();
    // Elementary stream entries end four bytes (the CRC) before the section.
    while i < 3 + section_length - 4 {
        types.push(table[i]);
        i += 5 + (usize::from(table[i + 3] & 0x0f) << 8 | usize::from(table[i + 4]));
    }
    Some(types)
}
