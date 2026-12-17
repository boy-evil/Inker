//! Shared desktop styling. Keep native buttons, focus and keyboard handling
//! inside the same rounded surfaces in both color schemes.
use windows_reactor::*;

pub const CENTER: HorizontalAlignment = HorizontalAlignment::Center;
pub const MID: VerticalAlignment = VerticalAlignment::Center;
pub const STRETCH: HorizontalAlignment = HorizontalAlignment::Stretch;
pub const AUTO: GridLength = GridLength::Auto;
pub const FILL: GridLength = GridLength::STAR;
pub const BLUE: Color = hex(0x1677ff);
pub const WHITE: Color = hex(0xffffff);

pub const fn hex(rgb: u32) -> Color {
    Color::rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub fn tone(light: u32, dark: u32) -> Color {
    hex(if current_color_scheme() == ColorScheme::Dark {
        dark
    } else {
        light
    })
}
pub fn canvas() -> Color {
    tone(0xf4f5f8, 0x101114)
}
pub fn surface() -> Color {
    tone(0xffffff, 0x1d1e22)
}
pub fn soft() -> Color {
    tone(0xf1f3f6, 0x2c2d32)
}
pub fn ink() -> Color {
    tone(0x191b21, 0xf5f6fa)
}
pub fn muted() -> Color {
    tone(0x676c77, 0xadb1bc)
}
pub fn accent() -> Color {
    tone(0x0866dd, 0x72adff)
}
pub fn tint() -> Color {
    tone(0xe4efff, 0x203552)
}

pub fn resources(r: ResourceBuilder) -> ResourceBuilder {
    r.set("AccentFillColorDefaultBrush", BLUE)
        .set("SliderTrackValueFill", BLUE)
        .set("SliderThumbBackground", BLUE)
        .set("CheckBoxCheckBackgroundFillChecked", BLUE)
        .set("CheckBoxCheckBackgroundStrokeChecked", BLUE)
        .set("ToggleSwitchFillOn", BLUE)
        .set("ToggleSwitchStrokeOn", BLUE)
        .set("ListViewItemBackgroundSelected", Color { a: 30, ..BLUE })
        .set(
            "ListViewItemBackgroundSelectedPointerOver",
            Color { a: 46, ..BLUE },
        )
        .set("ListViewItemSelectionIndicatorBrush", BLUE)
}

pub fn card(child: impl Into<Element>) -> Border {
    Border::new(child)
        .background(surface())
        .corner_radius(18.)
        .padding(20.)
}
pub fn label(s: impl Into<String>) -> TextBlock {
    text_block(s).font_size(14.).foreground(ink())
}
pub fn hint(s: impl Into<String>) -> TextBlock {
    label(s).foreground(muted()).font_size(13.).wrap()
}
pub fn heading(s: impl Into<String>) -> TextBlock {
    label(s).font_size(18.).semibold().vertical_alignment(MID)
}
pub fn trimmed(s: impl Into<String>) -> TextBlock {
    let s = s.into();
    label(&s)
        .text_trimming(TextTrimming::CharacterEllipsis)
        .tooltip(s)
}
pub fn glyph(code: &str, size: f64, color: Color) -> TextBlock {
    text_block(code)
        .font_family("Segoe Fluent Icons, Segoe MDL2 Assets")
        .font_size(size)
        .foreground(color)
        .horizontal_alignment(CENTER)
        .vertical_alignment(MID)
}
pub fn tile(code: &str, color: Color) -> Border {
    Border::new(glyph(code, 19., WHITE))
        .background(color)
        .width(38.)
        .height(38.)
        .corner_radius(12.)
        .vertical_alignment(MID)
}

pub fn divider() -> Border {
    Border::default()
        .height(1.)
        .background(tone(0xedeef2, 0x323338))
}

// Use a Border for the silhouette. WinUI resolves the button template's
// corner resource before Reactor applies per-element overrides.
pub fn rounded(button: Button, color: Color) -> Border {
    let enabled = button.is_enabled;
    Border::new(button.horizontal_alignment(STRETCH))
        .background(color)
        .corner_radius(22.)
        .opacity(if enabled { 1. } else { 0.55 })
        .vertical_alignment(MID)
}
pub fn secondary(button: Button) -> Border {
    rounded(button, soft())
}
pub fn pill(s: impl Into<String>) -> Button {
    button(s)
        .subtle()
        .background(Color::transparent())
        .foreground(ink())
        .height(38.)
        .padding(Thickness::xy(16., 0.))
        .font_size(14.)
}
pub fn primary(s: impl Into<String>) -> Button {
    pill(s)
        .foreground(WHITE)
        .height(42.)
        .resource_overrides(|r| {
            r.set("SubtleButtonForegroundPointerOver", WHITE)
                .set("SubtleButtonForegroundPressed", WHITE)
        })
}
pub fn link(s: impl Into<String>) -> Button {
    pill(s)
        .background(Color::transparent())
        .foreground(accent())
        .height(34.)
        .padding(Thickness::xy(10., 0.))
}
pub fn circle(code: &str, name: impl Into<String>) -> Button {
    let name = name.into();
    pill("")
        .icon(Icon::font(code))
        .width(38.)
        .padding(0.)
        .automation_name(&name)
        .tooltip(name)
}
pub fn badge(s: impl Into<String>) -> Border {
    Border::new(label(s).font_size(12.).semibold().foreground(accent()))
        .background(tint())
        .padding(Thickness::xy(10., 4.))
        .corner_radius(14.)
        .vertical_alignment(MID)
        .horizontal_alignment(CENTER)
}
pub fn search(
    value: String,
    placeholder: impl Into<String>,
    change: impl Fn(String) + 'static,
) -> Border {
    let name = placeholder.into();
    let input = text_box(value)
        .placeholder_text(&name)
        .automation_name(name)
        .background(Color::transparent())
        .border_thickness(0.0.into())
        .height(38.)
        .padding(Thickness::xy(8., 6.))
        .on_text_changed(change)
        .resource_overrides(|r| {
            r.set("TextControlBackgroundPointerOver", Color::transparent())
                .set("TextControlBackgroundFocused", Color::transparent())
        })
        .grid_column(1);
    Border::new(grid((glyph("\u{E721}", 16., muted()), input)).columns([AUTO, FILL]))
        .padding(Thickness {
            left: 15.,
            right: 6.,
            top: 1.,
            bottom: 1.,
        })
        .background(surface())
        .corner_radius(22.)
        .vertical_alignment(MID)
}

pub fn segments<const N: usize>(
    names: [&str; N],
    current: usize,
    change: impl Fn(usize) + 'static,
) -> Border {
    let change = std::rc::Rc::new(change);
    let items = names
        .into_iter()
        .enumerate()
        .map(|(i, key)| {
            let change = change.clone();
            let active = i == current;
            let button = pill(rust_i18n::t!(key))
                .height(32.)
                .font_size(13.)
                .padding(0.)
                .foreground(if active { accent() } else { muted() })
                .on_click(move || change(i));
            rounded(
                button,
                if active {
                    surface()
                } else {
                    Color::transparent()
                },
            )
            .grid_column(i as i32)
            .into()
        })
        .collect::<Vec<Element>>();
    Border::new(grid(items).columns([FILL; N]))
        .padding(3.)
        .corner_radius(20.)
        .background(soft())
        .vertical_alignment(MID)
}

pub fn split(left: impl Into<Element>, right: impl Into<Element>, widths: [GridLength; 2]) -> Grid {
    grid((Border::new(left), Border::new(right).grid_column(1)))
        .columns(widths)
        .column_spacing(16.)
}

pub fn page(
    title: impl Into<String>,
    tools: impl Into<Element>,
    content: impl Into<Element>,
) -> Element {
    let header = grid((
        label(title)
            .font_size(30.)
            .semibold()
            .vertical_alignment(MID),
        Border::new(tools)
            .horizontal_alignment(HorizontalAlignment::Right)
            .vertical_alignment(MID)
            .grid_column(1),
    ))
    .columns([FILL, AUTO]);
    grid((header, Border::new(content).grid_row(1)))
        .rows([GridLength::Pixel(48.), FILL])
        .row_spacing(18.)
        .into()
}
