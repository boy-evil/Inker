use super::{navigation::Tag, ui::*};
use crate::AppState;
use rust_i18n::t;
use windows_reactor::*;

pub fn change_theme(set: &SetState<RequestedTheme>, theme: RequestedTheme) {
    set.call(theme);
    set_requested_theme(theme);
}

pub fn head_view(app: &AppState) -> TitleBar {
    let dark = current_color_scheme() == ColorScheme::Dark;
    let back = app.selected_tag.0 != Tag::Home && app.progress.0 == super::actions::Progress::Idle;
    let set = app.theme.1.clone();
    TitleBar::new("")
        .footer(
            circle(if dark { "\u{E706}" } else { "\u{E708}" }, t!("THEME"))
                .background(Color::transparent())
                .height(30.)
                .on_click(move || {
                    change_theme(
                        &set,
                        if dark {
                            RequestedTheme::Light
                        } else {
                            RequestedTheme::Dark
                        },
                    )
                }),
        )
        .back_button_visible(back)
        .back_button_enabled(back)
        .on_back_requested(app.selected_tag.1.setter(Tag::Home))
}
