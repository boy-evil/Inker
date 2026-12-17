use super::{actions::*, card, heading, hint, navigation::Tag};
use crate::{AppState, link::library, script::shortcut_arrow};
use anyhow::Result as AppResult;
use rust_i18n::t;
use std::fs;
use windows_reactor::*;

pub fn partial_default() -> bool {
    library::data_dir()
        .ok()
        .and_then(|d| fs::read_to_string(d.join("match-mode.txt")).ok())
        .as_deref()
        != Some("exact")
}

fn save_partial(partial: bool) -> AppResult<()> {
    let dir = library::data_dir()?;
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("match-mode.txt"),
        if partial { "partial" } else { "exact" },
    )?;
    Ok(())
}

fn open_store() -> AppResult<()> {
    let dir = library::icons_dir()?;
    fs::create_dir_all(&dir)?;
    open_dir(&dir);
    Ok(())
}

fn arrow(hide: bool) {
    if confirm(t!("ARROWS"), t!("ARROW_WARNING")) {
        match shortcut_arrow::set_hidden(hide) {
            Ok(()) => message(t!("SIGN_OUT")),
            Err(e) => error(format!("{}\n{e}", t!("ARROW_ERROR"))),
        }
    }
}

fn create(name: &str, id: &str) {
    let Some(folder) = rfd::FileDialog::new()
        .set_title(t!("DESTINATION"))
        .pick_folder()
    else {
        return;
    };
    let name = name.replace(['\\', '/', ':', '*', '?', '"', '<', '>', '|'], "_");
    let path = folder.join(format!("{name}.lnk"));
    match library::create_app_shortcut(id, &path) {
        Ok(()) => message(format!("{}\n{}", t!("CREATED"), path.display())),
        Err(e) => error(e),
    }
}

pub fn manage(app: AppState) -> Element {
    let count = app
        .link_info_map
        .borrow()
        .values()
        .filter(|i| is_managed(i))
        .count();
    let view = button(t!("VIEW_CHANGED")).icon(Symbol::Pictures).on_click({
        let app = app.clone();
        move || {
            app.filter(String::new(), true);
            app.selected_tag.1.call(Tag::Home)
        }
    });
    let dir = button(t!("OPEN_STORE")).icon(Symbol::Folder).on_click(|| {
        if let Err(e) = open_store() {
            error(e)
        }
    });
    let library = card(
        vstack((
            heading(format!("{}   {count}", t!("MANAGED"))),
            hint(t!("STORE_HINT")),
            hstack((view, dir)).spacing(8.),
        ))
        .spacing(10.),
    );
    let arrows = card(
        vstack((
            heading(t!("ARROWS")),
            hint(t!("ARROW_WARNING")),
            hstack((
                button(t!("HIDE_ARROW")).on_click(|| arrow(true)),
                button(t!("SHOW_ARROW")).on_click(|| arrow(false)),
            ))
            .spacing(8.),
        ))
        .spacing(10.),
    );
    let tools = scroll_viewer(vstack((library, arrows)).spacing(14.));
    let load = button(if app.apps.0.is_empty() {
        t!("LOAD_APPS")
    } else {
        t!("REFRESH")
    })
    .icon(Symbol::AllApps)
    .on_click({
        let set = app.apps.1.clone();
        move || match library::installed_apps() {
            Ok(items) => set.call(items),
            Err(e) => error(e),
        }
    });
    let query = app.app_query.0.to_lowercase();
    let search = text_box(app.app_query.0.clone())
        .placeholder_text(t!("SEARCH_APPS"))
        .on_text_changed(app.app_query.1);
    let items = app
        .apps
        .0
        .into_iter()
        .filter(|(name, _)| name.to_lowercase().contains(&query))
        .collect();
    let list = list_view(items, |(name, id): &(String, String), _| {
        let name = name.clone();
        let id = id.clone();
        grid((
            text_block(&name)
                .text_trimming(TextTrimming::CharacterEllipsis)
                .vertical_alignment(VerticalAlignment::Center),
            button(t!("CREATE"))
                .icon(Symbol::Add)
                .on_click(move || create(&name, &id))
                .grid_column(1),
        ))
        .columns([GridLength::Star(1.), GridLength::Auto])
        .padding(Thickness::xy(2., 4.))
    })
    .selection_mode(SelectionMode::None);
    let apps = card(
        grid((
            vstack((
                heading(t!("APP_SHORTCUT")),
                hint(t!("APPS_HINT")),
                load,
                search,
            ))
            .spacing(10.),
            list.grid_row(1),
        ))
        .rows([GridLength::Auto, GridLength::Star(1.)]),
    )
    .grid_column(2);
    grid((tools, apps))
        .with_key("tools")
        .rows([GridLength::Star(1.)])
        .columns([
            GridLength::Star(1.),
            GridLength::Pixel(14.),
            GridLength::Star(1.),
        ])
        .padding(16.)
        .into()
}

pub fn settings(app: AppState) -> Element {
    let matching = CheckBox::new(app.partial.0)
        .content(t!("PARTIAL"))
        .on_checked({
            let set = app.partial.1;
            move |v: bool| {
                if v != app.partial.0 {
                    match save_partial(v) {
                        Ok(()) => set.call(v),
                        Err(e) => error(e),
                    }
                }
            }
        });
    let theme = hstack((
        button(t!("LIGHT")).on_click(|| set_requested_theme(RequestedTheme::Light)),
        button(t!("DARK")).on_click(|| set_requested_theme(RequestedTheme::Dark)),
        button(t!("SYSTEM")).on_click(|| set_requested_theme(RequestedTheme::Default)),
    ))
    .spacing(8.);
    let lang = ComboBox::new(["简体中文", "English"])
        .selected_index(if rust_i18n::locale().starts_with("zh") {
            0
        } else {
            1
        })
        .on_selection_changed(move |v: i32| {
            if v >= 0 {
                let locale = if v == 0 { "zh" } else { "en" };
                if &*rust_i18n::locale() != locale {
                    rust_i18n::set_locale(locale);
                    app.revision.1.call(app.revision.0 + 1);
                }
            }
        });
    scroll_viewer(
        vstack((
            card(
                vstack((
                    heading(t!("APPEARANCE")),
                    hint(t!("SESSION_HINT")),
                    theme,
                    lang,
                ))
                .spacing(12.),
            ),
            card(vstack((heading(t!("MATCH")), matching, hint(t!("MATCH_HINT")))).spacing(10.)),
        ))
        .padding(18.)
        .spacing(14.),
    )
    .into()
}

pub fn help() -> Element {
    let topics = [
        ("QUICK", "QUICK_HELP"),
        ("MATCH", "MATCH_HELP"),
        ("RESTORE", "RESTORE_HELP"),
        ("APP_SHORTCUT", "TOOLS_HELP"),
    ];
    let items: Vec<Element> = topics
        .iter()
        .map(|(title, detail)| {
            card(
                vstack((
                    text_block(t!(*title)).font_size(16.).semibold(),
                    text_block(t!(*detail)).wrap(),
                ))
                .spacing(6.),
            )
            .into()
        })
        .collect();
    scroll_viewer(vstack(items).padding(18.).spacing(12.)).into()
}
