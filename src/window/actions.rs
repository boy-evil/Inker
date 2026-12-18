use super::Result;
use crate::{
    Action, AppWindow, Store,
    image::{design::Design, icon::IconImage},
    link::{
        info::{replace_icon, restore_icon},
        library,
    },
};
use rust_i18n::t;
use slint::ComponentHandle;
use std::path::Path;

pub fn dialog(ui: &Store, title: impl AsRef<str>, msg: impl ToString, confirm: bool) {
    ui.set_dialog_title(title.as_ref().into());
    ui.set_confirm(confirm);
    ui.set_failed(false);
    ui.set_message(msg.to_string().into());
}

pub fn error(ui: &Store, e: impl ToString) {
    dialog(ui, t!("ICON_ERROR"), e, false);
    ui.set_failed(true);
}

fn report(ui: &Store, count: usize, errors: &[String]) {
    let mut text = format!("{}  {}", t!("SUCCESS"), count);
    if !errors.is_empty() {
        text.push_str(&format!(
            "\n{}  {}\n{}",
            t!("FAILED"),
            errors.len(),
            errors
                .iter()
                .take(6)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }

    dialog(ui, "LinkEcho", text, false);
    ui.set_failed(!errors.is_empty());
}

pub enum Pending {
    Arrow(bool),
    Batch(Vec<Job>, Design),
}

pub enum Job {
    Restore(String),
    Apply(String, String),
}
impl Job {
    fn path(&self) -> &str {
        match self {
            Job::Restore(p) | Job::Apply(p, _) => p,
        }
    }
    fn run(&self, style: &Design) -> std::result::Result<(), Box<dyn std::error::Error>> {
        match self {
            Job::Restore(path) => restore_icon(path),
            Job::Apply(path, source) => {
                let icon = IconImage::new(source, None)?.design(style)?;
                replace_icon(path, &icon)?;
                Ok(())
            }
        }
    }
}

pub fn prepare(ui: &Store, jobs: Vec<Job>, style: Design, reason: &str) -> Option<Pending> {
    if jobs.is_empty() {
        dialog(ui, "LinkEcho", t!("NO_MATCH"), false);
        return None;
    }
    let preview = jobs
        .iter()
        .take(8)
        .map(|job| match job {
            Job::Apply(path, source) if path != source => {
                format!("{}  ←  {}", file_name(path), file_name(source))
            }
            _ => job.path().to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n");
    let total = jobs.len();
    let extra = if total > 8 { "\n…" } else { "" };

    dialog(
        ui,
        t!("CONFIRM_BATCH"),
        format!(
            "{reason}\n{}  {total}\n\n{preview}{extra}",
            t!("TO_PROCESS")
        ),
        true,
    );
    Some(Pending::Batch(jobs, style))
}

pub fn start(window: &AppWindow, jobs: Vec<Job>, style: Design) {
    let ui = window.global::<Store>();
    let total = jobs.len();
    ui.set_done(0);
    ui.set_total(total as i32);
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let mut errors = vec![];
        for (i, job) in jobs.into_iter().enumerate() {
            if let Err(e) = job.run(&style) {
                errors.push(format!("{} · {e}", file_name(job.path())));
            }
            let _ =
                weak.upgrade_in_event_loop(move |w| w.global::<Store>().set_done((i + 1) as i32));
        }
        let _ = weak.upgrade_in_event_loop(move |w| {
            let ui = w.global::<Store>();
            ui.set_total(0);
            ui.invoke_perform(Action::Finished, i32::from(errors.is_empty()));
            report(&ui, total - errors.len(), &errors);
        });
    });
}

pub fn file_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

pub fn match_folder(ui: &Store, items: &[crate::Shortcut]) -> Result<Option<Pending>> {
    let Some(dir) = rfd::FileDialog::new()
        .set_title(t!("MATCH_FOLDER"))
        .pick_folder()
    else {
        return Ok(None);
    };
    let files = library::candidates(&dir)?;
    let jobs: Vec<_> = items
        .iter()
        .filter_map(|item| {
            let path = library::match_icon(&item.name, &files, ui.get_partial())?;
            Some(Job::Apply(
                item.path.to_string(),
                path.to_string_lossy().into_owned(),
            ))
        })
        .collect();
    let reason = format!(
        "{}  {}\n{}",
        t!("SKIPPED"),
        items.len() - jobs.len(),
        dir.display()
    );
    Ok(prepare(ui, jobs, Design::default(), &reason))
}
