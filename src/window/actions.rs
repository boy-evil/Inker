use crate::{
    AppState,
    image::{design::Design, icon::IconImage},
    link::{
        LinkInfo,
        info::{replace_icon, restore_icon},
        library,
    },
};
use rfd::{MessageButtons, MessageDialog, MessageDialogResult};
use rust_i18n::t;
use std::path::Path;
use windows_reactor::*;

pub fn error(e: impl std::fmt::Display) {
    MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(t!("ICON_ERROR"))
        .set_description(e.to_string())
        .show();
}
pub fn message(text: impl Into<String>) {
    MessageDialog::new()
        .set_title("LinkEcho")
        .set_description(text)
        .show();
}
pub fn confirm(title: impl Into<String>, text: impl Into<String>) -> bool {
    MessageDialog::new()
        .set_title(title)
        .set_description(text)
        .set_buttons(MessageButtons::OkCancel)
        .show()
        == MessageDialogResult::Ok
}
pub fn report(count: usize, errors: &[String]) {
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
    message(text);
}

#[derive(Clone, PartialEq, Debug)]
pub enum Progress {
    Idle,
    Working(usize, usize),
    Done { count: usize, errors: Vec<String> },
}
pub fn progress_view(progress: &Progress) -> Element {
    let (i, n) = match progress {
        Progress::Working(i, n) => (*i, *n),
        _ => (1, 1),
    };
    use super::ui::*;
    card(
        vstack((
            grid((
                heading(t!("WORKING")),
                badge(format!("{i} / {n}")).grid_column(1),
            ))
            .columns([FILL, AUTO]),
            ProgressBar::new(i as f64).range(0., n as f64),
        ))
        .spacing(20.),
    )
    .padding(28.)
    .width(420.)
    .horizontal_alignment(HorizontalAlignment::Center)
    .vertical_alignment(VerticalAlignment::Center)
    .into()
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

pub fn start(app: &AppState, jobs: Vec<Job>, style: Design, reason: &str) {
    if jobs.is_empty() {
        message(t!("NO_MATCH"));
        return;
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
    if !confirm(
        t!("CONFIRM_BATCH"),
        format!(
            "{reason}\n{}  {total}\n\n{preview}{extra}",
            t!("TO_PROCESS")
        ),
    ) {
        return;
    }
    let send = app.progress.1.clone();
    send.call(Progress::Working(0, total));
    std::thread::spawn(move || {
        let mut errors = Vec::new();
        for (index, job) in jobs.into_iter().enumerate() {
            if let Err(e) = job.run(&style) {
                errors.push(format!("{} · {e}", file_name(job.path())))
            }
            send.call(Progress::Working(index + 1, total));
        }
        send.call(Progress::Done {
            count: total - errors.len(),
            errors,
        });
    });
}
pub fn file_name(path: &str) -> &str {
    Path::new(path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
}

pub fn match_folder(app: &AppState, items: &[LinkInfo]) {
    let Some(dir) = rfd::FileDialog::new()
        .set_title(t!("MATCH_FOLDER"))
        .pick_folder()
    else {
        return;
    };
    let files = match library::candidates(&dir) {
        Ok(files) => files,
        Err(e) => return error(e),
    };
    let jobs: Vec<_> = items
        .iter()
        .filter_map(|link| {
            let icon = library::match_icon(link.name(), &files, app.partial.0)?;
            Some(Job::Apply(
                link.path().clone(),
                icon.to_string_lossy().into_owned(),
            ))
        })
        .collect();
    let reason = format!(
        "{}  {}\n{}",
        t!("SKIPPED"),
        items.len() - jobs.len(),
        dir.display()
    );
    start(app, jobs, Design::default(), &reason);
}
pub fn is_managed(info: &LinkInfo) -> bool {
    info.icon_path()
        .as_ref()
        .is_some_and(|icon| library::managed(icon.as_ref()))
}
pub fn restore(app: &AppState, items: &[LinkInfo], single: bool) {
    let jobs = items
        .iter()
        .filter(|i| single || is_managed(i))
        .map(|i| Job::Restore(i.path().clone()))
        .collect();
    start(
        app,
        jobs,
        Design::default(),
        &if single {
            t!("RESTORE_ONE_HINT")
        } else {
            t!("RESTORE_HINT")
        },
    );
}
pub fn open_dir(path: &Path) {
    if let Err(e) = opener::open(path) {
        error(e)
    }
}
