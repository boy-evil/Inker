pub mod actions;
pub mod edit;
pub mod head;
pub mod home;
pub mod navigation;
pub mod setting;

use windows_reactor::*;
pub fn card(child: impl Into<Element>) -> Border {
    Border::new(child)
        .corner_radius(12.)
        .background(ThemeRef::CardBackground)
        .border_thickness(1.0.into())
        .border_brush(ThemeRef::CardStroke)
        .padding(16.)
}
pub fn hint(s: impl Into<String>) -> TextBlock {
    text_block(s)
        .foreground(ThemeRef::SecondaryText)
        .font_size(12.)
        .wrap()
}
pub fn heading(s: impl Into<String>) -> TextBlock {
    text_block(s).font_size(20.).semibold()
}
