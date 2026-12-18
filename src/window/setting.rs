use super::{Result, actions::dialog};
use crate::{Store, link::library, script::shortcut_arrow};
use rust_i18n::t;
use std::fs;

pub fn partial_default() -> bool {
    library::data_dir()
        .ok()
        .and_then(|d| fs::read_to_string(d.join("match-mode.txt")).ok())
        .as_deref()
        != Some("exact")
}

pub fn save_partial(partial: bool) -> Result<()> {
    let dir = library::data_dir()?;
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("match-mode.txt"),
        if partial { "partial" } else { "exact" },
    )?;
    Ok(())
}

pub fn open_store() -> Result<()> {
    let dir = library::icons_dir()?;
    fs::create_dir_all(&dir)?;
    opener::open(dir)?;
    Ok(())
}

pub fn arrow(ui: &Store, hide: bool) -> Result<()> {
    shortcut_arrow::set_hidden(hide).map_err(|e| format!("{}\n{e}", t!("ARROW_ERROR")))?;
    dialog(ui, "LinkEcho", t!("SIGN_OUT"), false);
    Ok(())
}
pub fn create(ui: &Store, name: &str, id: &str) -> Result<()> {
    let Some(folder) = rfd::FileDialog::new()
        .set_title(t!("DESTINATION"))
        .pick_folder()
    else {
        return Ok(());
    };
    let name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
    let path = folder.join(format!("{name}.lnk"));

    library::create_app_shortcut(id, &path)?;
    dialog(
        ui,
        "LinkEcho",
        format!("{}\n{}", t!("CREATED"), path.display()),
        false,
    );
    Ok(())
}
