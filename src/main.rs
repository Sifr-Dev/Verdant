use std::borrow::Cow;
use std::path::PathBuf;

use gpui::{App, Application};

fn main() {
    let image = std::env::args_os().nth(1).map(PathBuf::from);
    Application::new().run(move |cx| {
        install_fonts(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        verdant::app::open_window(image, cx);
    });
}

/// The bundled Inter face, so the window looks the same on every machine.
fn install_fonts(cx: &App) {
    let font: &'static [u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
    if let Err(err) = cx.text_system().add_fonts(vec![Cow::Borrowed(font)]) {
        eprintln!("[verdant] could not register the bundled font: {err}");
    }
}
