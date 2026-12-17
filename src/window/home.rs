use super::{actions::*, card, edit, heading, hint};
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
    button(format!(
        "{}  ▾",
        if name.chars().count() > 14 {
            format!("{}…", name.chars().take(12).collect::<String>())
        } else {
            name
        }
    ))
    .icon(Symbol::Folder)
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

fn image_of(info: &LinkInfo, size: f64) -> Image {
    Image::new(
        info.icon_surface()
            .clone()
            .map_or(ImageSource::None, ImageSource::Surface),
    )
    .stretch(Stretch::Uniform)
    .width(size)
    .height(size)
}

fn row(info: &LinkInfo, app: &std::rc::Rc<AppState>) -> Grid {
    let path = info.path().clone();
    let checked = &app.checked.0;
    let owner = app.clone();
    let set = app.checked.1.clone();
    let check = CheckBox::new(checked.contains(&path))
        .width(34.)
        .min_width(0.)
        .on_checked(move |value: bool| {
            let mut next = owner.checked.0.clone();
            if value {
                next.insert(path.clone());
            } else {
                next.remove(&path);
            }
            set.call(next)
        });
    let status = if is_managed(info) {
        t!("MANAGED").to_string()
    } else {
        String::new()
    };
    let title = text_block(info.name())
        .semibold()
        .text_trimming(TextTrimming::CharacterEllipsis);
    let details = text_block(info.path())
        .font_size(12.)
        .foreground(ThemeRef::SecondaryText)
        .text_trimming(TextTrimming::CharacterEllipsis);
    grid((
        check,
        image_of(info, 34.).grid_column(1),
        vstack((title, details)).spacing(3.).grid_column(2),
        text_block(status)
            .font_size(12.)
            .foreground(ThemeRef::AccentText)
            .vertical_alignment(VerticalAlignment::Center)
            .grid_column(3),
    ))
    .columns([
        GridLength::Pixel(38.),
        GridLength::Pixel(52.),
        GridLength::Star(1.),
        GridLength::Auto,
    ])
    .padding(Thickness::xy(6., 9.))
    .tooltip(info.path())
}

fn detail(app: AppState, info: &LinkInfo) -> Element {
    let path = info.path().clone();
    let change = button(t!("CUSTOM"))
        .icon(Symbol::Edit)
        .accent()
        .horizontal_alignment(HorizontalAlignment::Stretch)
        .on_click({
            let app = app.clone();
            let path = path.clone();
            move || edit::open_shortcut(&app, &path)
        });
    let pick = button(t!("CHANGE")).icon(Symbol::Pictures).on_click({
        let app = app.clone();
        let path = path.clone();
        move || {
            if let Some(icon) = edit::choose_image() {
                edit::open_image(&app, icon, vec![path.clone()])
            }
        }
    });
    let restore_one = button(t!("RESTORE"))
        .icon(Symbol::Undo)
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
    let folder = button(t!("LOCATION"))
        .icon(Symbol::Folder)
        .tooltip(&path)
        .on_click(move || {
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
    card(scroll_viewer(
        vstack((
            image_of(info, 86.)
                .horizontal_alignment(HorizontalAlignment::Center)
                .margin(8.),
            text_block(info.name())
                .font_size(18.)
                .semibold()
                .wrap()
                .horizontal_alignment(HorizontalAlignment::Center),
            hint(status).horizontal_alignment(HorizontalAlignment::Center),
            change,
            hstack((pick, restore_one))
                .spacing(8.)
                .horizontal_alignment(HorizontalAlignment::Center),
            hint(icon).tooltip(icon),
            folder,
        ))
        .spacing(12.),
    ))
    .into()
}

pub fn home_content(app: AppState) -> Element {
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
    let scope = if chosen.is_empty() {
        visible.clone()
    } else {
        chosen.clone()
    };
    let index = app.selected.0.min(count.saturating_sub(1));
    let side = if !chosen.is_empty() {
        let paths = chosen.iter().map(|i| i.path().clone()).collect::<Vec<_>>();
        let style = button(t!("STYLE_SELECTED"))
            .accent()
            .icon(Symbol::Edit)
            .on_click({
                let app = app.clone();
                move || edit::open_group(&app, paths.clone())
            });
        card(scroll_viewer(
            vstack((
                heading(format!("{}  {}", t!("CHECKED"), chosen.len())),
                hint(t!("STYLE_HINT")),
                style,
                button(t!("CLEAR")).on_click(app.checked.1.setter(Default::default())),
                hint(
                    chosen
                        .iter()
                        .take(10)
                        .map(|i| i.name().clone())
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
            ))
            .spacing(14.),
        ))
        .into()
    } else if let Some(selected) = visible.get(index) {
        detail(app.clone(), selected)
    } else {
        card(hint(t!("EMPTY"))).into()
    };

    let filter = ToggleButton::new(t!("MANAGED"), app.changed_only.0).on_checked({
        let app = app.clone();
        move |value: bool| {
            if value != app.changed_only.0 {
                app.filter(app.query.0.clone(), value)
            }
        }
    });
    let all = button(if chosen.len() == count && count > 0 {
        t!("CLEAR")
    } else {
        t!("SELECT_ALL")
    })
    .enabled(count > 0)
    .on_click(app.checked.1.setter(if chosen.len() == count {
        Default::default()
    } else {
        visible.iter().map(|i| i.path().clone()).collect()
    }));
    let reload = button("")
        .icon(Symbol::Refresh)
        .tooltip(t!("REFRESH"))
        .on_click({
            let app = app.clone();
            move || app.refresh()
        });
    let toolbar = hstack((folder_button(app.clone()), reload, filter, all)).spacing(8.);
    let bulk = button(t!("MATCH"))
        .icon(Symbol::RepeatAll)
        .enabled(!scope.is_empty())
        .on_click({
            let app = app.clone();
            let scope = scope.clone();
            move || match_folder(&app, &scope)
        });
    let scope_count = scope.len();
    let undo = button(t!("RESTORE_BATCH"))
        .icon(Symbol::Undo)
        .enabled(scope.iter().any(is_managed))
        .on_click({
            let app = app.clone();
            move || restore(&app, &scope, false)
        });
    let actions = hstack((bulk, undo))
        .spacing(8.)
        .horizontal_alignment(HorizontalAlignment::Right)
        .grid_column(1);
    let header = grid((toolbar, actions)).columns([GridLength::Star(1.), GridLength::Auto]);
    let list: Element = if count == 0 {
        hint(t!("NO_RESULTS"))
            .horizontal_alignment(HorizontalAlignment::Center)
            .vertical_alignment(VerticalAlignment::Center)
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
    let list = Border::new(list)
        .background(ThemeRef::CardBackground)
        .corner_radius(12.)
        .padding(4.);
    let body = grid((list, Border::new(side).grid_column(2))).columns([
        GridLength::Star(1.),
        GridLength::Pixel(14.),
        GridLength::Pixel(268.),
    ]);
    let summary = format!(
        "{}  {}     ·     {}  {}     ·     {}",
        t!("SHORTCUT"),
        count,
        if chosen.is_empty() {
            t!("SCOPE")
        } else {
            t!("CHECKED")
        },
        scope_count,
        t!("DROP_HINT")
    );
    grid((
        header,
        body.grid_row(1),
        hint(summary)
            .grid_row(2)
            .vertical_alignment(VerticalAlignment::Bottom),
    ))
    .with_key("shortcuts")
    .columns([GridLength::Star(1.)])
    .rows([
        GridLength::Pixel(46.),
        GridLength::Star(1.),
        GridLength::Pixel(28.),
    ])
    .padding(Thickness::xy(18., 14.))
    .into()
}
