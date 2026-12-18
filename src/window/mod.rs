mod actions;
mod edit;
mod home;
mod setting;

use crate::{Action, AppWindow, Shortcut, Store, image::design::Design, link::library};
use actions::{Job, Pending, dialog, error};
use rust_i18n::t;
use slint::{
    ComponentHandle, Image, Model, SharedPixelBuffer, Timer, TimerMode, VecModel,
    winit_030::{
        EventResult, WinitWindowAccessor,
        winit::{event::WindowEvent, window::Theme},
    },
};
use std::{cell::RefCell, rc::Rc, time::Duration};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn pixels(data: &image::RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::clone_from_slice(
        data.as_raw(),
        data.width(),
        data.height(),
    ))
}

#[derive(Default)]
struct Controller {
    library: home::Library,
    editor: edit::Editor,
    pending: Option<Pending>,
    apps: Vec<(String, String)>,
    app_indices: Vec<usize>,
}

impl Controller {
    fn filter_apps(&mut self, ui: &Store) {
        let q = ui.get_app_query().trim().to_lowercase();
        self.app_indices = (0..self.apps.len())
            .filter(|&i| self.apps[i].0.to_lowercase().contains(&q))
            .collect();
        ui.set_apps(
            Rc::new(VecModel::from(
                self.app_indices
                    .iter()
                    .map(|&i| self.apps[i].0.as_str().into())
                    .collect::<Vec<_>>(),
            ))
            .into(),
        );
    }

    fn dispatch(&mut self, w: &AppWindow, action: Action, i: i32) -> Result<()> {
        let ui = w.global::<Store>();
        let ui = &ui;
        if ui.get_total() > 0
            || (ui.get_modal() && !matches!(action, Action::Accept | Action::Cancel))
        {
            return Ok(());
        }
        match action {
            Action::Folder => self.library.open(ui, i)?,
            Action::Refresh => self.library.reload(ui),
            Action::Filter => self.library.filter(ui),
            Action::SelectRow => self.library.select(ui, i),
            Action::Check => self.library.toggle(ui, i as usize),
            Action::SelectAll => self.library.check_all(
                ui,
                ui.get_selection().row_count() != ui.get_links().row_count(),
            ),
            Action::Clear => self.library.check_all(ui, false),
            Action::Location => self.library.location(ui)?,
            Action::Customize => {
                if let Some(s) = self.library.current(ui) {
                    self.editor.group(ui, vec![s.path.to_string()])?
                }
            }
            Action::ReplaceImage => {
                if let Some(s) = self.library.current(ui)
                    && let Some(icon) = edit::choose_image()?
                {
                    self.editor.image(ui, icon, Some(vec![s.path.to_string()]))
                }
            }
            Action::EditSet => self.editor.group(
                ui,
                ui.get_selection()
                    .iter()
                    .map(|s| s.path.to_string())
                    .collect(),
            )?,
            Action::MatchFolder => self.pending = actions::match_folder(ui, &self.library.scope())?,
            Action::Restore | Action::RestoreSet => {
                let single = action == Action::Restore;
                let items: Vec<Shortcut> = if single {
                    self.library.current(ui).into_iter().collect()
                } else {
                    self.library.scope()
                };
                let jobs = items
                    .iter()
                    .filter(|s| single || s.managed)
                    .map(|s| Job::Restore(s.path.to_string()))
                    .collect();
                let reason = if single {
                    t!("RESTORE_ONE_HINT")
                } else {
                    t!("RESTORE_HINT")
                };
                self.pending = actions::prepare(ui, jobs, Design::default(), &reason);
            }
            Action::PickLink => {
                if let Some(p) = edit::pick_shortcut()? {
                    self.editor.group(ui, vec![p])?
                }
            }
            Action::PickImage => {
                if let Some(icon) = edit::choose_image()? {
                    self.editor
                        .image(ui, icon, (ui.get_page() != 1).then(Vec::new));
                }
            }
            Action::Reset => {
                ui.set_design(Design::default().into());
                self.editor.render(ui, ui.get_design());
            }
            Action::Discard => self.editor.clear(ui),
            Action::Save => self.editor.save(ui)?,
            Action::Apply => {
                if self.editor.apply(ui, &mut self.pending)? {
                    self.library.reload(ui)
                }
            }
            Action::OpenStore => setting::open_store()?,
            Action::ViewManaged => {
                ui.set_modified(true);
                ui.set_query(Default::default());
                self.library.filter(ui);
                ui.set_page(0);
            }
            Action::Arrows => {
                self.pending = Some(Pending::Arrow(i == 1));
                dialog(ui, t!("ARROWS"), t!("ARROW_WARNING"), true);
            }
            Action::LoadApps => {
                self.apps = library::installed_apps()?;
                ui.set_apps_loaded(true);
                self.filter_apps(ui);
            }
            Action::SearchApps => self.filter_apps(ui),
            Action::CreateLink => {
                if let Some(&index) = self.app_indices.get(i as usize) {
                    let (name, id) = &self.apps[index];
                    setting::create(ui, name, id)?;
                }
            }
            Action::TogglePartial => {
                let next = !ui.get_partial();
                setting::save_partial(next)?;
                ui.set_partial(next);
            }
            Action::Language => {
                rust_i18n::set_locale(if i == 0 { "zh" } else { "en" });
                ui.set_zh(i == 0);
                if ui.get_editing() {
                    self.editor.render(ui, ui.get_design());
                }
            }
            Action::Accept | Action::Cancel => {
                let pending = self.pending.take();
                ui.set_message(Default::default());
                if action == Action::Accept
                    && let Some(task) = pending
                {
                    match task {
                        Pending::Arrow(hide) => setting::arrow(ui, hide)?,
                        Pending::Batch(jobs, style) => actions::start(w, jobs, style),
                    }
                }
            }
            Action::Finished => {
                self.library.reload(ui);
                if i == 1 {
                    self.editor.clear(ui);
                    ui.set_page(0);
                }
            }
        }
        Ok(())
    }
}

pub fn run() -> Result<()> {
    let window = AppWindow::new()?;
    if let Ok(icon) = image::load_from_memory(include_bytes!("../../assets/logo.ico")) {
        window.set_app_icon(pixels(&icon.to_rgba8()));
    }
    let ui = window.global::<Store>();
    ui.set_zh(rust_i18n::locale().starts_with("zh"));
    ui.set_partial(setting::partial_default());
    ui.on_translate(|key, zh| {
        t!(key.as_str(), locale = if zh { "zh" } else { "en" })
            .as_ref()
            .into()
    });
    let state = Rc::new(RefCell::new(Controller::default()));
    state.borrow_mut().editor.clear(&ui);
    let weak = window.as_weak();
    ui.on_change_theme({
        let weak = weak.clone();
        move |mode| {
            if let Some(w) = weak.upgrade() {
                w.window().with_winit_window(|native| {
                    native.set_theme(match mode {
                        0 => Some(Theme::Light),
                        1 => Some(Theme::Dark),
                        _ => None,
                    });
                    if mode == 2 {
                        w.global::<Store>()
                            .set_system_dark(native.theme() == Some(Theme::Dark));
                    }
                });
            }
        }
    });
    ui.on_perform({
        let state = state.clone();
        let weak = weak.clone();
        move |a, i| {
            if let Some(w) = weak.upgrade()
                && let Ok(mut s) = state.try_borrow_mut()
                && let Err(e) = s.dispatch(&w, a, i)
            {
                error(&w.global::<Store>(), e)
            }
        }
    });
    ui.on_render({
        let state = state.clone();
        let weak = weak.clone();
        move |design| {
            if let Some(w) = weak.upgrade()
                && let Ok(s) = state.try_borrow()
            {
                s.editor.render(&w.global::<Store>(), design)
            }
        }
    });

    // Winit reports a separate DroppedFile for each item in a single drop.
    let paths = Rc::new(RefCell::new(Vec::new()));
    let timer = Timer::default();
    window.window().on_winit_window_event(move |_, event| {
        let Some(w) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        let ui = w.global::<Store>();
        match event {
            WindowEvent::ThemeChanged(theme) => ui.set_system_dark(*theme == Theme::Dark),
            WindowEvent::HoveredFile(_) => ui.set_hovering(!ui.get_modal()),
            WindowEvent::HoveredFileCancelled => ui.set_hovering(false),
            WindowEvent::DroppedFile(file) => {
                ui.set_hovering(false);
                if !ui.get_modal() && !file.is_dir() {
                    paths.borrow_mut().push(file.to_string_lossy().into_owned());
                    let paths = paths.clone();
                    let state = state.clone();
                    let weak = weak.clone();
                    timer.start(
                        TimerMode::SingleShot,
                        Duration::from_millis(70),
                        move || {
                            let batch = std::mem::take(&mut *paths.borrow_mut());
                            if let Some(w) = weak.upgrade() {
                                let ui = w.global::<Store>();
                                if !ui.get_modal()
                                    && let Ok(mut s) = state.try_borrow_mut()
                                    && let Err(e) = s.editor.dropped(&ui, batch)
                                {
                                    error(&ui, e)
                                }
                            }
                        },
                    );
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
    let close = window.as_weak();
    window.window().on_close_requested(move || {
        if close
            .upgrade()
            .is_some_and(|w| w.global::<Store>().get_total() > 0)
        {
            slint::CloseRequestResponse::KeepWindowShown
        } else {
            slint::CloseRequestResponse::HideWindow
        }
    });
    window.show()?;
    window
        .window()
        .with_winit_window(|native| ui.set_system_dark(native.theme() == Some(Theme::Dark)));
    ui.invoke_perform(Action::Folder, 0);
    slint::run_event_loop()?;
    Ok(())
}
