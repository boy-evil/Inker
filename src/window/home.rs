use super::{Result, actions::file_name, pixels};
use crate::{
    Shortcut, Store,
    link::{LinkInfo, info::get_link_info_map_from_dirs, library, shell_folders::SystemLinkDirs},
};
use rust_i18n::t;
use slint::{Model, VecModel};
use std::{path::Path, rc::Rc};

#[derive(Default)]
pub struct Library {
    dirs: Vec<String>,
    all: Vec<Shortcut>,
    visible: Rc<VecModel<Shortcut>>,
}

fn shortcut(info: &LinkInfo) -> Shortcut {
    let source = info
        .icon_path()
        .as_ref()
        .map(|s| s.as_ref())
        .filter(|p| !p.is_empty());
    Shortcut {
        path: info.path().as_str().into(),
        name: info.name().as_str().into(),
        source: source.unwrap_or(info.target_path()).into(),
        icon: info
            .icon()
            .as_ref()
            .map(|rgba| pixels(rgba))
            .unwrap_or_default(),
        managed: source.is_some_and(library::managed),
        external: *info.status(),
        restorable: *info.status() || source.is_some(),
        checked: false,
    }
}

impl Library {
    pub fn open(&mut self, ui: &Store, index: i32) -> Result<()> {
        self.dirs = match index {
            0 => SystemLinkDirs::Desktop.get_path()?,
            1 => SystemLinkDirs::StartMenu.get_path()?,
            2 => SystemLinkDirs::StartUp.get_path()?,
            _ => {
                let Some(path) = rfd::FileDialog::new()
                    .set_title(t!("OPEN_SHORTCUT_FOLDER"))
                    .pick_folder()
                else {
                    return Ok(());
                };
                let path = path.to_string_lossy().into_owned();
                ui.set_custom_folder(file_name(&path).into());
                vec![path]
            }
        };
        ui.set_folder(index);
        ui.set_query(Default::default());
        ui.set_modified(false);
        self.reload(ui);
        Ok(())
    }
    pub fn reload(&mut self, ui: &Store) {
        self.all = get_link_info_map_from_dirs(self.dirs.clone())
            .values()
            .map(shortcut)
            .collect();
        ui.set_managed_count(self.all.iter().filter(|s| s.managed).count() as i32);
        self.filter(ui);
    }
    pub fn filter(&mut self, ui: &Store) {
        let query = ui.get_query().trim().to_lowercase();
        let managed = ui.get_modified();
        self.visible = Rc::new(VecModel::from(
            self.all
                .iter()
                .filter(|s| (!managed || s.managed) && s.name.to_lowercase().contains(&query))
                .cloned()
                .collect::<Vec<_>>(),
        ));
        ui.set_current(0);
        ui.set_links(self.visible.clone().into());
        ui.set_revision(ui.get_revision().wrapping_add(1));
        self.sync(ui);
    }
    pub fn current(&self, ui: &Store) -> Option<Shortcut> {
        self.visible.row_data(ui.get_current() as usize)
    }
    pub fn select(&self, ui: &Store, index: i32) {
        if (index as usize) < self.visible.row_count() {
            ui.set_current(index);
        }
    }
    pub fn toggle(&self, ui: &Store, index: usize) {
        if let Some(mut item) = self.visible.row_data(index) {
            item.checked = !item.checked;
            self.visible.set_row_data(index, item);
            self.sync(ui);
        }
    }
    pub fn check_all(&self, ui: &Store, value: bool) {
        for (i, mut item) in self.visible.iter().enumerate() {
            if item.checked != value {
                item.checked = value;
                self.visible.set_row_data(i, item);
            }
        }
        self.sync(ui);
    }
    fn sync(&self, ui: &Store) {
        let selected = self
            .visible
            .iter()
            .filter(|s| s.checked)
            .collect::<Vec<_>>();
        let count = if selected.is_empty() {
            self.visible.iter().filter(|s| s.managed).count()
        } else {
            selected.iter().filter(|s| s.managed).count()
        };
        ui.set_restore_count(count as i32);
        ui.set_selection(Rc::new(VecModel::from(selected)).into());
    }
    pub fn scope(&self) -> Vec<Shortcut> {
        scope(self.visible.iter())
    }
    pub fn location(&self, ui: &Store) -> Result<()> {
        if let Some(s) = self.current(ui)
            && let Some(dir) = Path::new(s.path.as_str()).parent()
        {
            opener::open(dir)?;
        }
        Ok(())
    }
}

fn scope(rows: impl Iterator<Item = Shortcut>) -> Vec<Shortcut> {
    let mut rows = rows.collect::<Vec<_>>();
    if rows.iter().any(|s| s.checked) {
        rows.retain(|s| s.checked)
    }
    rows
}

#[test]
fn batches_use_checked_items_or_filtered_results() {
    let mut items = [
        Shortcut::default(),
        Shortcut {
            managed: true,
            ..Default::default()
        },
    ];
    assert_eq!(scope(items.iter().cloned()).len(), 2);
    items[0].checked = true;
    let result = scope(items.iter().cloned());
    assert_eq!(result.len(), 1);
    assert!(!result[0].managed);
}
