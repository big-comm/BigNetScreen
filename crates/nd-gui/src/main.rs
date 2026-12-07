//! Entry point of the BigNetScreen graphical application.
//!
//! - [`app`]: the window, a client of the sharing service.
//! - [`i18n`]: gettext setup and the `tr!` macros.
//! - [`ndi_setup`]: the optional NDI runtime installation.
//! - [`pages`]: the parts of the window.

mod app;
mod i18n;
mod ndi_setup;
mod pages;

use app::AppModel;
use relm4::RelmApp;

const APP_ID: &str = "br.com.biglinux.BigNetScreen";
static STARTED: std::sync::LazyLock<std::time::Instant> =
    std::sync::LazyLock::new(std::time::Instant::now);

pub const APP_VERSION: &str = nd_service::VERSION;

fn main() {
    // These diagnostics must work without a display, portal or media plugins.
    if std::env::args_os().len() == 2 {
        match std::env::args_os()
            .nth(1)
            .as_deref()
            .and_then(std::ffi::OsStr::to_str)
        {
            Some("--version") | Some("-V") => {
                println!("BigNetScreen {APP_VERSION}");
                return;
            }
            Some("--help") | Some("-h") => {
                println!(
                    "BigNetScreen — share a Linux screen with network receivers.\n\nUsage: bignetscreen [--version | --help]\n\nWithout arguments, opens the graphical application."
                );
                return;
            }
            _ => {}
        }
    }
    std::sync::LazyLock::force(&STARTED);
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    i18n::init();

    tracing::info!(
        version = APP_VERSION,
        sandboxed = nd_capture::is_sandboxed(),
        "BigNetScreen starting"
    );

    // Useful in a bug report: which encoder will actually be used.
    let driver = nd_core::pipeline::GpuDriver::detect();
    match nd_core::pipeline::best_encoder(driver, nd_core::pipeline::Acceleration::preferred()) {
        Ok(encoder) => tracing::info!(?driver, ?encoder, "video encoding"),
        Err(err) => tracing::error!(?driver, %err, "no H.264 encoder available"),
    }

    // Read once at start-up so that the first session already obeys them, and
    // so a broken settings file is reported here rather than at the moment
    // someone hits cast.
    let settings = nd_core::settings::current();
    tracing::info!(?settings, "preferences");

    let app = RelmApp::new(APP_ID);
    big_gtk_kit::css::install(
        include_str!("style.css"),
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    big_gtk_kit::install();
    app.run::<AppModel>(());
}
