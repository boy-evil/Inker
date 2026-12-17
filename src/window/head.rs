use super::navigation::Tag;
use crate::AppState;
use rust_i18n::t;
use windows_reactor::*;

pub fn head_view(cx: &mut RenderCx, app: AppState) -> TitleBar {
    let dark = matches!(cx.use_color_scheme(), ColorScheme::Dark);
    let home = app.selected_tag.0 == Tag::Home;
    let mut title = TitleBar::new("LinkEcho")
        .tall(true)
        .footer(
            button(if dark { "\u{E706}" } else { "\u{E708}" })
                .font_family("Segoe MDL2 Assets")
                .width(38.)
                .height(34.)
                .padding(0.)
                .tooltip(t!("THEME"))
                .on_click(move || {
                    set_requested_theme(if dark {
                        RequestedTheme::Light
                    } else {
                        RequestedTheme::Dark
                    })
                }),
        )
        .back_button_visible(!home)
        .back_button_enabled(!home)
        .on_back_requested(app.selected_tag.1.setter(Tag::Home));
    if home {
        title = title.content(
            text_box(app.query.0.clone())
                .placeholder_text(t!("SEARCH"))
                .min_width(190.)
                .on_text_changed(move |q: String| {
                    if q != app.query.0 {
                        app.filter(q, app.changed_only.0)
                    }
                }),
        );
    }
    title
}
