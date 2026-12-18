use pretty_env_logger::env_logger::{Env, WriteStyle};
use std::{env, io::IsTerminal};

/// Respect explicit color settings and detect whether stderr is a terminal.
pub fn color_enabled() -> bool {
    if env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty()) {
        return false;
    }
    match env::var("RUST_LOG_STYLE").as_deref() {
        Ok("always") => true,
        Ok("never") => false,
        _ => std::io::stderr().is_terminal() && env::var("TERM").as_deref() != Ok("dumb"),
    }
}

pub fn init() {
    pretty_env_logger::formatted_builder()
        .parse_env(Env::default().default_filter_or("info"))
        .write_style(if color_enabled() {
            WriteStyle::Always
        } else {
            WriteStyle::Never
        })
        .init();
}
