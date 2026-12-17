use super::{actions::*, navigation::Tag, ui::*};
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
    let view = pill(t!("VIEW_CHANGED")).on_click({
        let app = app.clone();
        move || {
            app.filter(String::new(), true);
            app.selected_tag.1.call(Tag::Home)
        }
    });
    let dir = pill(t!("OPEN_STORE"))
        .icon(Icon::font("\u{E8B7}"))
        .on_click(|| {
            if let Err(e) = open_store() {
                error(e)
            }
        });

    let library = card(
        vstack((
            hstack((
                tile("\u{E8B7}", BLUE),
                heading(t!("MANAGED")),
                badge(count.to_string()),
            ))
            .spacing(12.),
            hint(t!("STORE_HINT")),
            grid((secondary(view), secondary(dir).grid_column(1)))
                .columns([FILL, FILL])
                .column_spacing(10.),
        ))
        .spacing(16.),
    );
    let arrows = card(
        vstack((
            hstack((tile("\u{E8A7}", hex(0xff9638)), heading(t!("ARROWS")))).spacing(12.),
            hint(t!("ARROW_WARNING")),
            grid((
                secondary(pill(t!("HIDE_ARROW")).on_click(|| arrow(true))),
                secondary(pill(t!("SHOW_ARROW")).on_click(|| arrow(false))).grid_column(1),
            ))
            .columns([FILL, FILL])
            .column_spacing(10.),
        ))
        .spacing(16.),
    );
    let tools = scroll_viewer(vstack((library, arrows)).spacing(16.));
    let loaded = !app.apps.0.is_empty();
    let load = primary(if loaded {
        t!("REFRESH")
    } else {
        t!("LOAD_APPS")
    })
    .icon(Icon::font(if loaded { "\u{E72C}" } else { "\u{E71D}" }))
    .on_click({
        let set = app.apps.1.clone();
        move || match library::installed_apps() {
            Ok(items) => set.call(items),
            Err(e) => error(e),
        }
    });
    let apps = if loaded {
        let query = app.app_query.0.trim().to_lowercase();
        let input = search(app.app_query.0.clone(), t!("SEARCH_APPS"), move |q| {
            app.app_query.1.call(q)
        })
        .background(soft());
        let items: Vec<_> = app
            .apps
            .0
            .into_iter()
            .filter(|(name, _)| name.to_lowercase().contains(&query))
            .collect();
        let header = grid((
            heading(t!("APP_SHORTCUT")),
            rounded(load, BLUE).grid_column(1),
        ))
        .columns([FILL, AUTO]);
        let list: Element = if items.is_empty() {
            hint(t!("NO_APPS"))
                .horizontal_alignment(CENTER)
                .vertical_alignment(MID)
                .into()
        } else {
            list_view(items, |(name, id): &(String, String), _| {
                let name = name.clone();
                let id = id.clone();
                grid((
                    trimmed(&name).vertical_alignment(MID),
                    link(t!("CREATE"))
                        .icon(Icon::font("\u{E710}"))
                        .on_click(move || create(&name, &id))
                        .grid_column(1),
                ))
                .columns([FILL, AUTO])
                .padding(Thickness::xy(0., 6.))
            })
            .selection_mode(SelectionMode::None)
            .into()
        };
        card(
            grid((header, input.grid_row(1), Border::new(list).grid_row(2)))
                .rows([AUTO, AUTO, FILL])
                .row_spacing(14.),
        )
    } else {
        card(
            vstack((
                Border::new(glyph("\u{E71D}", 32., accent()))
                    .background(tint())
                    .width(76.)
                    .height(76.)
                    .corner_radius(24.)
                    .horizontal_alignment(CENTER),
                heading(t!("APP_SHORTCUT")).horizontal_alignment(CENTER),
                hint(t!("APPS_HINT")).horizontal_alignment(CENTER),
                rounded(load, BLUE).horizontal_alignment(CENTER),
            ))
            .spacing(16.)
            .vertical_alignment(MID),
        )
    };
    page(
        t!("MANAGE"),
        Element::Empty,
        split(tools, apps, [FILL, GridLength::Star(1.16)]),
    )
}

fn preference(title: &str, control: impl Into<Element>) -> Grid {
    grid((
        label(t!(title))
            .font_size(16.)
            .wrap()
            .vertical_alignment(MID),
        Border::new(control).vertical_alignment(MID).grid_column(1),
    ))
    .columns([FILL, AUTO])
    .column_spacing(14.)
    .min_height(48.)
}

pub fn settings(app: AppState) -> Element {
    let matching = ToggleSwitch::new(app.partial.0)
        .on_content("")
        .off_content("")
        .min_width(0.)
        .width(52.)
        .automation_name(t!("PARTIAL"))
        .on_toggled({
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
    let modes = [
        RequestedTheme::Light,
        RequestedTheme::Dark,
        RequestedTheme::Default,
    ];
    let current = modes.iter().position(|m| *m == app.theme.0).unwrap_or(2);
    let theme = segments(["LIGHT", "DARK", "SYSTEM"], current, move |i| {
        super::head::change_theme(&app.theme.1, modes[i])
    })
    .width(288.);
    let lang = segments(
        ["ZH_NAME", "EN_NAME"],
        usize::from(!rust_i18n::locale().starts_with("zh")),
        move |i| {
            let locale = if i == 0 { "zh" } else { "en" };
            if &*rust_i18n::locale() != locale {
                rust_i18n::set_locale(locale);
                app.revision.1.call(app.revision.0 + 1);
            }
        },
    )
    .width(204.);
    let appearance = card(
        vstack((
            preference("COLOR_MODE", theme),
            divider(),
            preference("LANGUAGE", lang),
        ))
        .spacing(12.),
    );
    let matching =
        card(vstack((preference("PARTIAL", matching), hint(t!("MATCH_HINT")))).spacing(4.));
    let content = vstack((
        hint(t!("APPEARANCE")).semibold(),
        appearance,
        hint(t!("SESSION_HINT")),
        hint(t!("MATCH")).semibold().margin(Thickness {
            top: 14.,
            ..0.0.into()
        }),
        matching,
    ))
    .spacing(12.)
    .max_width(900.)
    .horizontal_alignment(STRETCH);
    page(t!("SETTINGS"), Element::Empty, scroll_viewer(content))
}

pub fn help() -> Element {
    let topics = [
        ("QUICK", "QUICK_HELP", "\u{E70F}", BLUE),
        ("MATCH", "MATCH_HELP", "\u{E895}", hex(0x27b87d)),
        ("RESTORE", "RESTORE_HELP", "\u{E7A7}", hex(0xff9638)),
        ("APP_SHORTCUT", "TOOLS_HELP", "\u{E71D}", hex(0x8d72ef)),
    ];
    let items = topics
        .into_iter()
        .map(|(title, key, icon, color)| {
            card(
                grid((
                    tile(icon, color).vertical_alignment(VerticalAlignment::Top),
                    vstack((
                        heading(t!(title)),
                        hint(t!(key)).font_size(14.).selectable(),
                    ))
                    .spacing(8.)
                    .grid_column(1),
                ))
                .columns([AUTO, FILL])
                .column_spacing(16.),
            )
            .into()
        })
        .collect::<Vec<Element>>();
    page(
        t!("HELP"),
        hint(format!("LinkEcho   {}", env!("CARGO_PKG_VERSION"))),
        scroll_viewer(vstack(items).spacing(14.)),
    )
}
