use super::{actions::*, navigation::Tag, ui::*};
use crate::{
    AppState,
    image::{design::Design, icon::IconImage, surface::ImageSurfaceContext},
    link::{
        IconResourceType,
        info::replace_icon,
        library::{FORMATS, supported},
    },
};
use rust_i18n::t;
use std::{path::Path, rc::Rc};
use windows_reactor::*;
use winsafe::{co, prelude::*};

type EditResult<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Clone, Default, PartialEq)]
pub struct CustomIcon {
    paths: Vec<String>,
    source: Option<Rc<IconImage>>,
    style: Design,
    tab: i32,
    common_source: bool,
    dark_canvas: Option<bool>,
}

pub fn open_image(app: &AppState, icon: IconImage, paths: Vec<String>) {
    app.custom_icon.1.call(CustomIcon {
        source: Some(Rc::new(icon)),
        paths,
        common_source: true,
        ..Default::default()
    });
    app.selected_tag.1.call(Tag::Edit);
}
pub fn open_shortcut(app: &AppState, path: &str) {
    open_group(app, vec![path.to_owned()])
}
pub fn open_group(app: &AppState, paths: Vec<String>) {
    let Some(path) = paths.first() else { return };
    match IconImage::new(path, None) {
        Ok(icon) => {
            app.custom_icon.1.call(CustomIcon {
                source: Some(Rc::new(icon)),
                paths,
                ..Default::default()
            });
            app.selected_tag.1.call(Tag::Edit);
        }
        Err(e) => error(e),
    }
}
pub fn choose_image() -> Option<IconImage> {
    let path = rfd::FileDialog::new()
        .set_title(t!("PICK_ICON"))
        .add_filter(t!("ICON_FILE"), FORMATS)
        .pick_file()?;
    IconImage::new(&path.to_string_lossy(), None)
        .map_err(error)
        .ok()
}
pub fn open_dropped(app: &AppState, paths: Vec<String>) {
    if paths.iter().all(|s| {
        Path::new(s)
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
    }) {
        open_group(app, paths)
    } else if paths.len() == 1 && supported(Path::new(&paths[0])) {
        match IconImage::new(&paths[0], None) {
            Ok(icon) => {
                if app.selected_tag.0 == Tag::Edit {
                    app.custom_icon.1.call(CustomIcon {
                        source: Some(Rc::new(icon)),
                        common_source: true,
                        ..app.custom_icon.0.clone()
                    });
                } else {
                    open_image(app, icon, vec![])
                }
            }
            Err(e) => error(e),
        }
    } else {
        error(t!("DROP_HINT"))
    }
}

fn pick_shortcut() -> EditResult<Option<String>> {
    // A normal Windows file picker may return the link's target instead of the .lnk.
    let dialog = winsafe::CoCreateInstance::<winsafe::IFileOpenDialog>(
        &co::CLSID::FileOpenDialog,
        None::<&winsafe::IUnknown>,
        co::CLSCTX::INPROC_SERVER,
    )?;
    dialog.SetOptions(
        dialog.GetOptions()? | co::FOS::NODEREFERENCELINKS | co::FOS::FORCEFILESYSTEM,
    )?;
    dialog.SetFileTypes(&[(t!("SHORTCUT").as_ref(), "*.lnk")])?;
    dialog.SetTitle(&t!("PICK_SHORTCUT"))?;
    if !dialog.Show(&winsafe::HWND::GetActiveWindow().unwrap_or(winsafe::HWND::NULL))? {
        return Ok(None);
    }
    let path = dialog.GetResult()?.GetDisplayName(co::SIGDN::FILESYSPATH)?;
    if !Path::new(&path)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
    {
        return Err(t!("PICK_SHORTCUT").to_string().into());
    }
    Ok(Some(path))
}

fn preview(icon: &IconImage) -> EditResult<SurfaceImageSource> {
    thread_local! {
        static CONTEXT: Result<ImageSurfaceContext> = ImageSurfaceContext::new();
    }
    let mut rgba = icon.image.to_rgba8();
    for pixel in rgba.pixels_mut() {
        let alpha = pixel[3] as u16;
        for channel in &mut pixel.0[..3] {
            *channel = ((*channel as u16 * alpha + 127) / 255) as u8;
        }
    }
    CONTEXT.with(|context| {
        let context = context.as_ref().map_err(|err| err.to_string())?;
        Ok(context.build_surface_from_buffer(icon.width, icon.height, &rgba)?)
    })
}

fn apply(
    app: &AppState,
    path: &str,
    icon: &IconImage,
    surface: &SurfaceImageSource,
) -> EditResult<()> {
    let icon_path = replace_icon(path, icon)?;
    let links = app.link_info_map();
    if let Some(link) = links.borrow_mut().get_mut(path) {
        link.set_icon_path(Some(IconResourceType::Icon(icon_path)))
            .set_icon_surface(Some(surface.clone()))
            .set_status(true);
    }
    app.checked.1.call(Default::default());
    app.custom_icon().1.call(CustomIcon::default());
    app.selected_tag().1.call(Tag::Home);
    rfd::MessageDialog::new()
        .set_title("LinkEcho")
        .set_description(format!("{}\n{}", t!("ICON_REPLACED"), path))
        .show();
    Ok(())
}

fn save_as(icon: &IconImage) -> EditResult<()> {
    let Some(path) = rfd::FileDialog::new()
        .set_title(t!("SAVE_ICO"))
        .add_filter("ICO", &["ico"])
        .set_file_name("custom.ico")
        .save_file()
    else {
        return Ok(());
    };
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("ico"))
    {
        return Err(t!("ICO_REQUIRED").to_string().into());
    }
    icon.save_to_ico(path)
}

fn controls(draft: &CustomIcon, set: SetState<CustomIcon>) -> Element {
    let tabs = segments(
        ["FOREGROUND", "BACKGROUND", "TRANSFORM"],
        draft.tab as usize,
        {
            let set = set.clone();
            let draft = draft.clone();
            move |tab| {
                set.call(CustomIcon {
                    tab: tab as i32,
                    ..draft.clone()
                })
            }
        },
    );
    let mut fields: Vec<Element> = vec![];
    let style = &draft.style;
    macro_rules! slider {
        ($field:ident,$label:literal,$unit:literal,$min:expr,$max:expr) => {{
            let set = set.clone();
            let d = draft.clone();
            let header = grid((
                label(t!($label)).vertical_alignment(MID),
                badge(format!("{}{}", style.$field, $unit)).grid_column(1),
            ))
            .columns([FILL, AUTO]);
            fields.push(
                vstack((
                    header,
                    Slider::new(style.$field as f64)
                        .automation_name(t!($label))
                        .range($min, $max)
                        .step(1.)
                        .on_value_changed(move |v: f64| {
                            let mut next = d.clone();
                            next.style.$field = v.round() as i32;
                            if next != d {
                                set.call(next)
                            }
                        }),
                ))
                .spacing(4.)
                .into(),
            );
        }};
    }
    match draft.tab {
        1 => {
            fields.push(
                segments(
                    ["TRANSPARENT", "SOLID", "LINEAR", "RADIAL"],
                    style.fill as usize,
                    {
                        let set = set.clone();
                        let d = draft.clone();
                        move |i| {
                            let mut next = d.clone();
                            next.style.fill = i as i32;
                            set.call(next)
                        }
                    },
                )
                .into(),
            );
            if style.fill == 0 {
                fields.push(hint(t!("TRANSPARENT_HINT")).into());
            }
            if style.fill > 0 {
                let mut colors: Vec<Element> = Vec::new();
                for i in 0..if style.fill == 1 { 1 } else { 2 } {
                    let d = draft.clone();
                    let set = set.clone();
                    let name = if i == 0 { t!("COLOR") } else { t!("END_COLOR") };
                    let input = text_box(if i == 0 { &style.start } else { &style.end })
                        .automation_name(name.as_ref())
                        .border_thickness(0.0.into())
                        .background(Color::transparent())
                        .height(36.)
                        .on_text_changed(move |v: String| {
                            let mut next = d.clone();
                            if i == 0 {
                                next.style.start = v
                            } else {
                                next.style.end = v
                            }
                            if next != d {
                                set.call(next)
                            }
                        });
                    colors.push(
                        vstack((
                            hint(name),
                            Border::new(input).corner_radius(12.).background(soft()),
                        ))
                        .spacing(6.)
                        .grid_column(i)
                        .into(),
                    );
                }
                fields.push(
                    grid(colors)
                        .columns([FILL, FILL])
                        .column_spacing(10.)
                        .into(),
                );
                let swatches: Vec<Element> = [
                    (0x4578f2, 0x8b5cf6),
                    (0xff8a42, 0xe64175),
                    (0x0f9c86, 0x82daca),
                    (0x303447, 0x78869d),
                    (0xffda64, 0xff8642),
                    (0xffffff, 0xd0e4ff),
                ]
                .into_iter()
                .map(|(a, b)| {
                    let mut next = draft.clone();
                    next.style.start = format!("#{a:06X}");
                    next.style.end = format!("#{b:06X}");
                    let selected = style.start.eq_ignore_ascii_case(&next.style.start)
                        && (style.fill == 1 || style.end.eq_ignore_ascii_case(&next.style.end));
                    let name = if style.fill == 1 {
                        next.style.start.clone()
                    } else {
                        format!("#{a:06X} · #{b:06X}")
                    };
                    rounded(
                        button("")
                            .subtle()
                            .width(32.)
                            .height(32.)
                            .padding(0.)
                            .automation_name(&name)
                            .tooltip(name)
                            .on_click(set.setter(next)),
                        hex(a),
                    )
                    .border_brush(if selected { accent() } else { soft() })
                    .border_thickness(if selected { 2.0.into() } else { 1.0.into() })
                    .into()
                })
                .collect();
                fields.push(hstack(swatches).spacing(8.).into());
                if style.fill == 2 {
                    slider!(direction, "DIRECTION", "°", 0., 360.);
                }
                slider!(opacity, "OPACITY", "%", 0., 100.);
                slider!(background_size, "BG_SIZE", "%", 0., 100.);
                slider!(background_radius, "BG_RADIUS", " px", 0., 128.);
            }
        }
        2 => {
            slider!(angle, "ROTATION", "°", -180., 180.);
            slider!(x, "OFFSET_X", " px", -128., 128.);
            slider!(y, "OFFSET_Y", " px", -128., 128.);
        }
        _ => {
            slider!(scale, "ICON_SCALE", "%", 0., 100.);
            slider!(radius, "ICON_RADIUS", " px", 0., 128.);
            fields.push(hint(t!("EDIT_TIP")).into());
        }
    }
    let reset = link(t!("RESET"))
        .icon(Symbol::Undo)
        .on_click(set.setter(CustomIcon {
            style: Design::default(),
            ..draft.clone()
        }));
    let title = grid((
        heading(t!("ADJUST")),
        reset
            .horizontal_alignment(HorizontalAlignment::Right)
            .grid_column(1),
    ))
    .columns([GridLength::Star(1.), GridLength::Auto]);
    let panel = vstack(fields)
        .with_key(format!("options-{}-{}", draft.tab, style.fill))
        .spacing(16.)
        .margin(Thickness::xy(2., 18.));
    card(
        grid((title, tabs.grid_row(1), scroll_viewer(panel).grid_row(2))).rows([
            GridLength::Pixel(46.),
            GridLength::Auto,
            GridLength::Star(1.),
        ]),
    )
    .into()
}

pub fn edit_content(app: AppState) -> Element {
    let (draft, set) = app.custom_icon();
    let select = pill(t!("PICK_SHORTCUT"))
        .icon(Icon::font("\u{E8B7}"))
        .on_click({
            let app = app.clone();
            move || match pick_shortcut() {
                Ok(Some(path)) => open_shortcut(&app, &path),
                Ok(None) => (),
                Err(e) => error(e),
            }
        });
    let image_button = primary(t!("PICK_ICON"))
        .icon(Icon::font("\u{E91B}"))
        .on_click({
            let draft = draft.clone();
            let set = set.clone();
            move || {
                if let Some(icon) = choose_image() {
                    set.call(CustomIcon {
                        source: Some(Rc::new(icon)),
                        common_source: true,
                        ..draft.clone()
                    })
                }
            }
        });
    let Some(source) = &draft.source else {
        let choices = hstack((secondary(select), rounded(image_button, BLUE)))
            .spacing(12.)
            .horizontal_alignment(CENTER);
        let art = grid((
            Shape::ellipse().width(122.).height(122.).fill(tint()),
            Border::new(glyph("\u{E91B}", 40., WHITE))
                .width(76.)
                .height(76.)
                .background(BLUE)
                .corner_radius(23.)
                .vertical_alignment(MID)
                .horizontal_alignment(CENTER),
            Border::new(glyph("\u{E710}", 16., WHITE))
                .width(34.)
                .height(34.)
                .corner_radius(18.)
                .background(hex(0x25bc86))
                .border_brush(surface())
                .border_thickness(3.0.into())
                .horizontal_alignment(HorizontalAlignment::Right)
                .vertical_alignment(VerticalAlignment::Bottom)
                .margin(9.),
        ))
        .horizontal_alignment(CENTER);
        let empty = vstack((
            art,
            heading(t!("CREATE_ICON"))
                .font_size(24.)
                .horizontal_alignment(CENTER),
            hint(t!("EDIT_HINT"))
                .font_size(15.)
                .horizontal_alignment(CENTER),
            choices,
            hint("ICO   PNG   SVG   BMP   WEBP   TIFF   EXE")
                .font_size(12.)
                .horizontal_alignment(CENTER),
        ))
        .spacing(18.)
        .vertical_alignment(MID);
        return page(
            t!("EDIT"),
            hint(t!("DROP_HINT")),
            card(scroll_viewer(empty)),
        );
    };
    let buttons = hstack((rounded(select, surface()), rounded(image_button, BLUE))).spacing(10.);
    let render = source
        .design(&draft.style)
        .and_then(|icon| Ok((preview(&icon)?, Rc::new(icon))));
    let right = controls(&draft, set.clone());
    let target = match draft.paths.len() {
        0 => t!("NO_SHORTCUT").to_string(),
        1 => file_name(&draft.paths[0]).to_owned(),
        n => format!(
            "{}  {n} · {}",
            if draft.common_source {
                t!("SAME_IMAGE")
            } else {
                t!("STYLE_SELECTED")
            },
            file_name(&draft.paths[0])
        ),
    };
    let dark = draft
        .dark_canvas
        .unwrap_or(current_color_scheme() == ColorScheme::Dark);
    let canvas = if dark { hex(0x30333b) } else { hex(0xf0f3f9) };
    let swatch = |is_dark: bool| {
        let name = if is_dark { t!("DARK") } else { t!("LIGHT") };
        let background = if is_dark { hex(0x30333b) } else { WHITE };
        rounded(
            button("")
                .subtle()
                .width(26.)
                .height(26.)
                .padding(0.)
                .automation_name(name.as_ref())
                .tooltip(name)
                .on_click(set.setter(CustomIcon {
                    dark_canvas: Some(is_dark),
                    ..draft.clone()
                })),
            background,
        )
        .border_thickness(2.0.into())
        .border_brush(if is_dark == dark {
            BLUE
        } else {
            tone(0xdfe1e6, 0x494d56)
        })
    };
    let header = grid((
        heading(t!("PREVIEW")),
        hstack((swatch(false), swatch(true)))
            .spacing(8.)
            .grid_column(1),
    ))
    .columns([FILL, AUTO]);
    let center = HorizontalAlignment::Center;
    let main: Element = match render {
        Err(e) => hint(e.to_string())
            .foreground(tone(0xc02b26, 0xff948a))
            .horizontal_alignment(center)
            .vertical_alignment(MID)
            .into(),
        Ok((surface, icon)) => {
            let preview = Image::new(ImageSource::Surface(surface.clone()))
                .stretch(Stretch::Uniform)
                .height(178.)
                .width(178.)
                .horizontal_alignment(center);
            let save = pill(t!("SAVE_ICO")).on_click({
                let icon = icon.clone();
                move || {
                    if let Err(e) = save_as(&icon) {
                        error(e)
                    }
                }
            });
            let group = draft.paths.len() > 1;
            let apply_btn = primary(if group {
                t!("APPLY_BATCH")
            } else {
                t!("REPLACE_ICON")
            })
            .on_click({
                let draft = draft.clone();
                move || {
                    if group {
                        let jobs = draft
                            .paths
                            .iter()
                            .map(|path| {
                                Job::Apply(
                                    path.clone(),
                                    if draft.common_source {
                                        icon.path()
                                    } else {
                                        path.clone()
                                    },
                                )
                            })
                            .collect();
                        let reason = if draft.common_source {
                            t!("SAME_IMAGE")
                        } else {
                            t!("STYLE_HINT")
                        };
                        return start(&app, jobs, draft.style.clone(), &reason);
                    }
                    let path = match draft.paths.first() {
                        Some(p) => p.clone(),
                        None => match pick_shortcut() {
                            Ok(Some(p)) => p,
                            Ok(None) => return,
                            Err(e) => return error(e),
                        },
                    };
                    if let Err(e) = apply(&app, &path, &icon, &surface) {
                        error(e)
                    }
                }
            });
            let actions = grid((
                rounded(apply_btn, BLUE),
                secondary(save.height(42.)).grid_column(1),
            ))
            .columns([GridLength::Star(1.25), FILL])
            .column_spacing(10.);
            grid((
                Border::new(preview.vertical_alignment(MID))
                    .min_height(198.)
                    .background(canvas)
                    .corner_radius(16.),
                trimmed(target)
                    .max_lines(1)
                    .tooltip(draft.paths.join("\n"))
                    .horizontal_alignment(CENTER)
                    .foreground(muted())
                    .grid_row(1),
                actions.grid_row(2),
            ))
            .rows([FILL, AUTO, AUTO])
            .row_spacing(14.)
            .into()
        }
    };
    let clear = link(t!("NEW_EDIT"))
        .on_click(set.setter(CustomIcon::default()))
        .horizontal_alignment(CENTER);
    let left = card(
        grid((header, Border::new(main).grid_row(1), clear.grid_row(2)))
            .rows([GridLength::Pixel(46.), FILL, AUTO])
            .row_spacing(10.),
    );
    page(t!("EDIT"), buttons, split(left, right, [FILL, FILL]))
}
