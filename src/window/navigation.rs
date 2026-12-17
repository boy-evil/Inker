use super::{edit::edit_content, home::home_content, setting, ui::*};
use crate::AppState;
use rust_i18n::t;
use windows_reactor::*;

#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub enum Tag {
    #[default]
    Home,
    Edit,
    Manage,
    Help,
    Setting,
}

fn item(app: &AppState, tag: Tag, compact: bool) -> Border {
    let (icon, key) = match tag {
        Tag::Home => ("\u{ECA5}", "HOME"),
        Tag::Edit => ("\u{E70F}", "EDIT"),
        Tag::Manage => ("\u{E90F}", "MANAGE"),
        Tag::Help => ("\u{E897}", "HELP"),
        Tag::Setting => ("\u{E713}", "SETTINGS"),
    };
    let active = tag == app.selected_tag.0;
    let color = if active { accent() } else { ink() };
    let symbol = glyph(icon, 20., color);
    let name = t!(key).to_string();
    let text = label(&name)
        .foreground(color)
        .font_weight(if active { 600 } else { 400 });
    let content = if compact {
        vstack((symbol, text.font_size(12.).horizontal_alignment(CENTER)))
            .spacing(6.)
            .horizontal_alignment(CENTER)
    } else {
        hstack((symbol, text.font_size(15.).vertical_alignment(MID)))
            .spacing(16.)
            .padding(Thickness::xy(16., 0.))
    };
    let hit = button("")
        .subtle()
        .padding(0.)
        .automation_name(&name)
        .horizontal_alignment(STRETCH)
        .vertical_alignment(VerticalAlignment::Stretch)
        .on_click(app.selected_tag.1.setter(tag));
    Border::new(grid((content.vertical_alignment(MID), hit)))
        .corner_radius(16.)
        .background(if active { tint() } else { Color::transparent() })
        .height(if compact { 68. } else { 52. })
}

pub fn navigation_view(app: AppState, size: WindowSize) -> Element {
    let compact = size.width < 1030.;
    let brand = tile("\u{E71B}", BLUE);
    let logo: Element = if compact {
        brand.horizontal_alignment(CENTER).into()
    } else {
        hstack((brand, heading("LinkEcho").font_size(22.)))
            .spacing(11.)
            .padding(Thickness::xy(10., 0.))
            .into()
    };
    let nav = |tag| item(&app, tag, compact);
    let rail = grid((
        Border::new(logo).vertical_alignment(MID),
        vstack((nav(Tag::Home), nav(Tag::Edit), nav(Tag::Manage)))
            .spacing(6.)
            .grid_row(1),
        vstack((nav(Tag::Help), nav(Tag::Setting)))
            .spacing(4.)
            .grid_row(2),
    ))
    .rows([GridLength::Pixel(48.), FILL, AUTO])
    .row_spacing(18.);
    let key = format!("{:?}", app.selected_tag.0);
    let page = match app.selected_tag.0 {
        Tag::Home => home_content(app, size),
        Tag::Edit => edit_content(app),
        Tag::Manage => setting::manage(app),
        Tag::Help => setting::help(),
        Tag::Setting => setting::settings(app),
    };
    let width = if compact {
        80.
    } else {
        (size.width * 0.16).clamp(166., 210.)
    };
    grid((rail, Border::new(page).with_key(key).grid_column(1)))
        .columns([GridLength::Pixel(width), FILL])
        .column_spacing(if compact { 14. } else { 24. })
        .padding(Thickness {
            left: 16.,
            top: 8.,
            right: 22.,
            bottom: 22.,
        })
        .into()
}
