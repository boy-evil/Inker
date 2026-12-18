use super::{
    Result,
    actions::{self, Job, Pending, dialog, file_name},
    pixels,
};
use crate::{
    DesignValues, Store,
    image::{design::Design, icon::IconImage},
    link::{
        info::replace_icon,
        library::{FORMATS, supported},
    },
};
use rust_i18n::t;
use std::path::Path;
use winsafe::{co, prelude::*};

#[derive(Default)]
pub struct Editor {
    source: Option<IconImage>,
    paths: Vec<String>,
    common: bool,
}

impl From<DesignValues> for Design {
    fn from(v: DesignValues) -> Self {
        Self {
            scale: v.scale,
            radius: v.radius,
            angle: v.angle,
            x: v.x,
            y: v.y,
            fill: v.fill,
            solid: v.solid.to_string(),
            start: v.start.to_string(),
            end: v.end.to_string(),
            direction: v.direction,
            opacity: v.opacity,
            background_size: v.bg_size,
            background_radius: v.bg_radius,
        }
    }
}
impl From<Design> for DesignValues {
    fn from(v: Design) -> Self {
        Self {
            scale: v.scale,
            radius: v.radius,
            angle: v.angle,
            x: v.x,
            y: v.y,
            fill: v.fill,
            solid: v.solid.into(),
            start: v.start.into(),
            end: v.end.into(),
            direction: v.direction,
            opacity: v.opacity,
            bg_size: v.background_size,
            bg_radius: v.background_radius,
        }
    }
}

pub fn choose_image() -> Result<Option<IconImage>> {
    let Some(path) = rfd::FileDialog::new()
        .set_title(t!("PICK_ICON"))
        .add_filter(t!("ICON_FILE"), FORMATS)
        .pick_file()
    else {
        return Ok(None);
    };
    Ok(Some(IconImage::new(&path.to_string_lossy(), None)?))
}

pub fn pick_shortcut() -> Result<Option<String>> {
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

fn save_as(icon: &IconImage) -> Result<()> {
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

impl Editor {
    pub fn clear(&mut self, ui: &Store) {
        *self = Self::default();
        ui.set_editing(false);
        ui.set_preview(Default::default());
        ui.set_preview_error(Default::default());
        ui.set_tab(0);
        ui.set_canvas(-1);
        ui.set_design(Design::default().into());
        ui.set_target_count(0);
        ui.set_target(Default::default());
        ui.set_common_source(false);
    }
    pub fn group(&mut self, ui: &Store, paths: Vec<String>) -> Result<()> {
        let Some(first) = paths.first() else {
            return Ok(());
        };
        let icon = IconImage::new(first, None)?;
        self.clear(ui);
        self.paths = paths;
        self.open(ui, icon, false);
        Ok(())
    }
    pub fn image(&mut self, ui: &Store, icon: IconImage, targets: Option<Vec<String>>) {
        if let Some(paths) = targets {
            self.clear(ui);
            self.paths = paths;
        }
        self.open(ui, icon, true);
    }
    fn open(&mut self, ui: &Store, icon: IconImage, common: bool) {
        self.common = common;
        ui.set_target_count(self.paths.len() as i32);
        ui.set_target(
            file_name(&self.paths.first().cloned().unwrap_or_else(|| icon.path())).into(),
        );
        ui.set_common_source(common);
        self.source = Some(icon);
        ui.set_editing(true);
        self.render(ui, ui.get_design());
        ui.set_page(1);
    }
    pub fn render(&self, ui: &Store, v: DesignValues) {
        let Some(source) = &self.source else { return };
        match source.design(&v.into()) {
            Ok(icon) => {
                ui.set_preview(pixels(&icon.image.to_rgba8()));
                ui.set_preview_error(Default::default());
            }
            Err(e) => ui.set_preview_error(e.to_string().into()),
        }
    }
    pub fn dropped(&mut self, ui: &Store, paths: Vec<String>) -> Result<()> {
        if paths.iter().all(|s| {
            Path::new(s)
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
        }) {
            self.group(ui, paths)
        } else if paths.len() == 1 && supported(Path::new(&paths[0])) {
            self.image(
                ui,
                IconImage::new(&paths[0], None)?,
                (ui.get_page() != 1).then(Vec::new),
            );
            Ok(())
        } else {
            Err(t!("DROP_HINT").to_string().into())
        }
    }

    pub fn save(&self, ui: &Store) -> Result<()> {
        if let Some(source) = &self.source {
            save_as(&source.design(&ui.get_design().into())?)?
        }
        Ok(())
    }
    pub fn apply(&mut self, ui: &Store, pending: &mut Option<Pending>) -> Result<bool> {
        let Some(source) = &self.source else {
            return Ok(false);
        };
        let design: Design = ui.get_design().into();
        let icon = source.design(&design)?;
        if self.paths.len() > 1 {
            let jobs = self
                .paths
                .iter()
                .map(|p| {
                    Job::Apply(
                        p.clone(),
                        if self.common {
                            source.path()
                        } else {
                            p.clone()
                        },
                    )
                })
                .collect();
            let reason = if self.common {
                t!("SAME_IMAGE")
            } else {
                t!("STYLE_HINT")
            };
            *pending = actions::prepare(ui, jobs, design, &reason);
            return Ok(false);
        }
        let path = if let Some(path) = self.paths.first() {
            path.clone()
        } else if let Some(path) = pick_shortcut()? {
            path
        } else {
            return Ok(false);
        };
        replace_icon(&path, &icon)?;
        self.clear(ui);
        ui.set_page(0);
        dialog(
            ui,
            "LinkEcho",
            format!("{}\n{path}", t!("ICON_REPLACED")),
            false,
        );
        Ok(true)
    }
}

#[test]
fn all_editor_controls_round_trip() {
    let design = Design {
        scale: 62,
        radius: 19,
        angle: -15,
        x: 17,
        y: -21,
        fill: 2,
        solid: "#ABCDEF".into(),
        start: "#AABBCC".into(),
        end: "#113355".into(),
        direction: 80,
        opacity: 52,
        background_size: 95,
        background_radius: 101,
    };
    let controls = DesignValues::from(design.clone());
    assert_eq!(Design::from(controls), design);
}
