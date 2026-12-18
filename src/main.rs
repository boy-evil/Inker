#![allow(non_snake_case)]
#![cfg(target_os = "windows")]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod image;
mod language;
mod link;
mod script;
mod window;

slint::include_modules!();
rust_i18n::i18n!("locales");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    language::set_locale();
    let _com = winsafe::CoInitializeEx(
        winsafe::co::COINIT::APARTMENTTHREADED | winsafe::co::COINIT::DISABLE_OLE1DDE,
    )?;
    window::run()
}
