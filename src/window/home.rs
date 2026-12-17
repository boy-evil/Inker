use super::{actions::*, edit, ui::*};
use crate::{
    AppState,
    link::{LinkInfo, shell_folders::SystemLinkDirs},
};
use rust_i18n::t;
use windows_reactor::*;

fn folder_button(app: AppState) -> Button {
    let names = ["DESKTOP", "START_MENU", "START_UP", "OTHER"].map(|key| t!(key).to_string());
    let items = names.iter().map(menu_item).collect::<Vec<_>>();
    let dirs = app.link_folder_path.0.clone();
    let name = [
        SystemLinkDirs::Desktop,
        SystemLinkDirs::StartMenu,
        SystemLinkDirs::StartUp,
    ]
    .iter()
    .position(|d| d.get_path().ok().as_ref() == Some(&dirs))
    .map(|i| names[i].clone())
    .unwrap_or_else(|| {
        dirs.first()
            .map(|p| file_name(p).to_owned())
            .unwrap_or_default()
    });
    pill(format!(
        "{}  ▾",
        if name.chars().count() > 14 {
            format!("{}…", name.chars().take(12).collect::<String>())
        } else {
            name
        }
    ))
    .icon(Icon::font("\u{E8B7}"))
    .max_width(166.)
    .tooltip(dirs.join("\n"))
    .menu_flyout(items)
    .on_item_clicked(move |name: String| {
        let dirs = match names.iter().position(|n| n == &name) {
            Some(0) => SystemLinkDirs::Desktop.get_path().ok(),
            Some(1) => SystemLinkDirs::StartMenu.get_path().ok(),
            Some(2) => SystemLinkDirs::StartUp.get_path().ok(),
            _ => rfd::FileDialog::new()
                .set_title(t!("OPEN_SHORTCUT_FOLDER"))
                .pick_folder()
                .map(|p| vec![p.to_string_lossy().into_owned()]),
        };
        if let Some(dirs) = dirs {
            app.filter(String::new(), false);
            app.load(dirs)
        }
    })
}

fn image_of(info: &LinkInfo, size: f64) -> Element {
    match info.icon_surface() {
        Some(surface) => Image::new(ImageSource::Surface(surface.clone()))
            .stretch(Stretch::Uniform)
            .width(size)
            .height(size)
            .horizontal_alignment(CENTER)
            .vertical_alignment(MID)
            .into(),
        None => glyph("\u{E8A5}", size * 0.7, muted())
            .tooltip(t!("NO_PREVIEW"))
            .into(),
    }
}

fn row(info: &LinkInfo, app: &std::rc::Rc<AppState>) -> Grid {
    let path = info.path().clone();
    let owner = app.clone();
    let check = CheckBox::new(app.checked.0.contains(&path))
        .automation_name(info.name())
        .width(30.)
        .min_width(0.)
        .vertical_alignment(MID)
        .on_checked(move |value: bool| {
            let mut next = owner.checked.0.clone();
            if value {
                next.insert(path.clone());
            } else {
                next.remove(&path);
            }
            owner.checked.1.call(next)
        });
    let title = trimmed(info.name()).font_size(15.).semibold();
    let details = trimmed(info.path()).font_size(12.).foreground(muted());
    let status = if is_managed(info) {
        badge(t!("MANAGED"))
    } else {
        Border::default()
    };
    grid((
        Border::new(image_of(info, 38.)).width(42.),
        vstack((title, details))
            .spacing(3.)
            .vertical_alignment(MID)
            .grid_column(1),
        status.grid_column(2),
        check.grid_column(3),
    ))
    .columns([AUTO, FILL, AUTO, AUTO])
    .column_spacing(10.)
    .padding(Thickness::xy(4., 11.))
}

fn detail(app: AppState, info: &LinkInfo, compact: bool) -> Element {
    let path = info.path().clone();
    let change = primary(t!("CUSTOM"))
        .icon(Icon::font("\u{E70F}"))
        .horizontal_alignment(STRETCH)
        .on_click({
            let app = app.clone();
            let path = path.clone();
            move || edit::open_shortcut(&app, &path)
        });
    let pick = pill(t!("CHANGE"))
        .padding(Thickness::xy(6., 0.))
        .icon(Icon::font("\u{E91B}"))
        .horizontal_alignment(STRETCH)
        .on_click({
            let app = app.clone();
            let path = path.clone();
            move || {
                if let Some(icon) = edit::choose_image() {
                    edit::open_image(&app, icon, vec![path.clone()])
                }
            }
        });
    let restore_one = pill(t!("RESTORE"))
        .padding(Thickness::xy(6., 0.))
        .icon(Icon::font("\u{E7A7}"))
        .horizontal_alignment(STRETCH)
        .enabled(
            *info.status()
                || info
                    .icon_path()
                    .as_ref()
                    .is_some_and(|p| !p.as_ref().is_empty()),
        )
        .on_click({
            let info = info.clone();
            move || restore(&app, std::slice::from_ref(&info), true)
        });
    let folder = circle("\u{E8B7}", t!("LOCATION")).on_click(move || {
        if let Some(dir) = std::path::Path::new(&path).parent() {
            open_dir(dir)
        }
    });
    let icon = info
        .icon_path()
        .as_ref()
        .map(|i| i.as_ref())
        .filter(|p| !p.is_empty())
        .unwrap_or(info.target_path());
    let status = if is_managed(info) {
        t!("MANAGED")
    } else if *info.status() {
        t!("EXTERNAL")
    } else {
        t!("DEFAULT_ICON")
    };
    let size = if compact { 76. } else { 100. };
    let halo = |side: f64, color| {
        Shape::ellipse()
            .width(side)
            .height(side)
            .fill(color)
            .horizontal_alignment(CENTER)
            .vertical_alignment(MID)
    };
    let preview = grid((
        halo(size * 1.65, tone(0xf3f7ff, 0x212a38)),
        halo(size * 1.32, tone(0xe6efff, 0x293a53)),
        image_of(info, size),
    ))
    .horizontal_alignment(CENTER);
    let meta = |key: &str, value: &str| {
        vstack((
            hint(t!(key)).font_size(12.),
            trimmed(if value.is_empty() { "—" } else { value })
                .font_size(13.)
                .max_lines(1)
                .selectable(),
        ))
        .spacing(4.)
    };
    let header =
        grid((heading(t!("PREVIEW")), secondary(folder).grid_column(1))).columns([FILL, AUTO]);
    let body = vstack((
        preview,
        trimmed(info.name())
            .font_size(20.)
            .semibold()
            .horizontal_alignment(CENTER),
        badge(status),
        vstack((
            rounded(change, BLUE),
            grid((secondary(pick), secondary(restore_one).grid_column(1)))
                .columns([FILL, FILL])
                .column_spacing(10.),
        ))
        .spacing(10.)
        .margin(Thickness::xy(0., 6.)),
        divider(),
        meta("ICON_SOURCE", icon),
        meta("SHORTCUT_PATH", info.path()),
    ))
    .spacing(if compact { 10. } else { 16. });
    card(
        grid((header, scroll_viewer(body).grid_row(1)))
            .rows([AUTO, FILL])
            .row_spacing(12.),
    )
    .into()
}

fn selection(app: &AppState, items: &[LinkInfo]) -> Element {
    let paths = items.iter().map(|i| i.path().clone()).collect::<Vec<_>>();
    let style = primary(t!("STYLE_SELECTED"))
        .icon(Icon::font("\u{E70F}"))
        .horizontal_alignment(STRETCH)
        .on_click({
            let app = app.clone();
            move || edit::open_group(&app, paths.clone())
        });
    let header = grid((
        heading(format!("{}  {}", t!("CHECKED"), items.len())),
        link(t!("CLEAR"))
            .on_click(app.checked.1.setter(Default::default()))
            .grid_column(1),
    ))
    .columns([FILL, AUTO]);
    let list = list_view(items.to_vec(), |info, _| {
        grid((
            image_of(info, 28.),
            trimmed(info.name()).vertical_alignment(MID).grid_column(1),
        ))
        .columns([AUTO, FILL])
        .column_spacing(10.)
        .padding(Thickness::xy(0., 6.))
    })
    .selection_mode(SelectionMode::None);
    card(
        grid((
            header,
            list.grid_row(1),
            vstack((divider(), hint(t!("STYLE_HINT")), rounded(style, BLUE)))
                .spacing(12.)
                .grid_row(2),
        ))
        .rows([AUTO, FILL, AUTO])
        .row_spacing(12.),
    )
    .into()
}

fn batch_bar(app: &AppState, visible: &[LinkInfo], chosen: &[LinkInfo]) -> StackPanel {
    let scope = if chosen.is_empty() { visible } else { chosen };
    let scope_label = format!(
        "{}  {}",
        if chosen.is_empty() {
            t!("SCOPE")
        } else {
            t!("CHECKED")
        },
        scope.len()
    );
    let all_checked = chosen.len() == visible.len();
    let all = link(if all_checked && !visible.is_empty() {
        t!("CLEAR")
    } else {
        t!("SELECT_ALL")
    })
    .enabled(!visible.is_empty())
    .on_click(app.checked.1.setter(if all_checked {
        Default::default()
    } else {
        visible.iter().map(|i| i.path().clone()).collect()
    }));
    let bulk = pill(t!("MATCH"))
        .tooltip(&scope_label)
        .icon(Icon::font("\u{E895}"))
        .enabled(!scope.is_empty())
        .on_click({
            let app = app.clone();
            let scope = scope.to_vec();
            move || match_folder(&app, &scope)
        });
    let undo = pill(t!("RESTORE_BATCH"))
        .tooltip(format!(
            "{}  {}",
            t!("TO_PROCESS"),
            scope.iter().filter(|i| is_managed(i)).count()
        ))
        .icon(Icon::font("\u{E7A7}"))
        .enabled(scope.iter().any(is_managed))
        .on_click({
            let app = app.clone();
            let scope = scope.to_vec();
            move || restore(&app, &scope, false)
        });
    let bar = grid((
        all,
        hstack((secondary(bulk), secondary(undo)))
            .spacing(8.)
            .grid_column(1),
    ))
    .columns([FILL, AUTO])
    .padding(Thickness::xy(12., 0.));
    vstack((divider(), bar)).spacing(12.)
}

pub fn home_content(app: AppState, size: WindowSize) -> Element {
    let query = app.query.0.trim().to_lowercase();
    let visible: Vec<_> = app
        .link_info_map
        .borrow()
        .values()
        .filter(|info| {
            (!app.changed_only.0 || is_managed(info)) && info.name().to_lowercase().contains(&query)
        })
        .cloned()
        .collect();
    let count = visible.len();
    let chosen: Vec<_> = visible
        .iter()
        .filter(|i| app.checked.0.contains(i.path()))
        .cloned()
        .collect();
    let index = app.selected.0.min(count.saturating_sub(1));
    let input = search(app.query.0.clone(), t!("SEARCH"), {
        let app = app.clone();
        move |q| {
            if q != app.query.0 {
                app.filter(q, app.changed_only.0)
            }
        }
    })
    .width((size.width * 0.27).clamp(216., 380.));
    let reload = circle("\u{E72C}", t!("REFRESH")).on_click({
        let app = app.clone();
        move || app.refresh()
    });
    let filter = segments(["ALL", "MANAGED"], app.changed_only.0 as usize, {
        let app = app.clone();
        move |i| {
            if (i == 1) != app.changed_only.0 {
                app.filter(app.query.0.clone(), i == 1)
            }
        }
    })
    .width(162.);
    let header = grid((
        hstack((
            secondary(folder_button(app.clone())),
            hint(format!("{count} {}", t!("ITEMS"))).vertical_alignment(MID),
        ))
        .spacing(12.),
        filter.grid_column(1),
    ))
    .columns([FILL, AUTO])
    .padding(Thickness::xy(14., 0.));
    let footer = batch_bar(&app, &visible, &chosen);
    let side = if !chosen.is_empty() {
        selection(&app, &chosen)
    } else if let Some(selected) = visible.get(index) {
        detail(app.clone(), selected, size.height < 680.)
    } else {
        card(
            vstack((
                tile("\u{E91B}", BLUE).horizontal_alignment(CENTER),
                heading(t!("CREATE_ICON")).horizontal_alignment(CENTER),
                hint(t!("DROP_HINT")).horizontal_alignment(CENTER),
                rounded(
                    primary(t!("PICK_ICON")).on_click({
                        let app = app.clone();
                        move || {
                            if let Some(icon) = edit::choose_image() {
                                edit::open_image(&app, icon, vec![])
                            }
                        }
                    }),
                    BLUE,
                )
                .horizontal_alignment(CENTER),
            ))
            .spacing(16.)
            .vertical_alignment(MID),
        )
        .into()
    };
    let list: Element = if count == 0 {
        let reset: Element = if app.changed_only.0 || !app.query.0.is_empty() {
            link(t!("RESET_FILTER"))
                .on_click(move || app.filter(String::new(), false))
                .into()
        } else {
            hint(t!("EMPTY_FOLDER")).into()
        };
        vstack((
            glyph("\u{E721}", 38., muted()),
            heading(t!("NO_RESULTS")).horizontal_alignment(CENTER),
            Border::new(reset).horizontal_alignment(CENTER),
        ))
        .spacing(12.)
        .vertical_alignment(MID)
        .horizontal_alignment(CENTER)
        .into()
    } else {
        let state = std::rc::Rc::new(app.clone());
        list_view(visible, move |info, _| row(info, &state))
            .selected_index(index as i32)
            .on_selection_changed(move |i: i32| {
                if i >= 0 && (i as usize) < count {
                    app.selected.1.call(i as usize)
                }
            })
            .into()
    };
    let library = card(
        grid((header, Border::new(list).grid_row(1), footer.grid_row(2)))
            .rows([AUTO, FILL, AUTO])
            .row_spacing(12.),
    )
    .padding(Thickness::xy(6., 16.));
    let side_width = (size.width * 0.285).clamp(272., 376.);
    page(
        t!("HOME"),
        hstack((input, rounded(reload, surface()))).spacing(10.),
        split(library, side, [FILL, GridLength::Pixel(side_width)]),
    )
}
