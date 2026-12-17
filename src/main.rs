#![allow(non_snake_case)]
#![cfg(target_os = "windows")]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod image;
mod language;
mod link;
mod script;
mod window;

use crate::{
    link::{LinkInfo, info::get_link_info_map_from_dirs, shell_folders::SystemLinkDirs},
    window::{
        edit::CustomIcon,
        head::head_view,
        navigation::{Tag, navigation_view},
    },
};

use getset::CloneGetters;
use indexmap::IndexMap;
use windows_reactor::*;

rust_i18n::i18n!("locales");

use std::collections::BTreeSet;
use window::actions::Progress;
type State<T> = (T, SetState<T>);

#[derive(Clone, CloneGetters)]
#[getset(get_clone = "pub")]
pub struct AppState {
    link_info_map: HookRef<IndexMap<String, LinkInfo>>,
    link_folder_path: State<Vec<String>>,
    custom_icon: State<CustomIcon>,
    selected_tag: State<Tag>,
    selected: State<usize>,
    checked: State<BTreeSet<String>>,
    query: State<String>,
    changed_only: State<bool>,
    partial: State<bool>,
    apps: State<Vec<(String, String)>>,
    app_query: State<String>,
    progress: (Progress, AsyncSetState<Progress>),
    theme: State<RequestedTheme>,
    revision: State<usize>,
}

impl AppState {
    fn new(cx: &mut RenderCx) -> Self {
        let default_partial = cx.use_memo((), window::setting::partial_default);
        let app = Self {
            link_info_map: cx.use_ref(IndexMap::new()),
            link_folder_path: cx.use_state(Vec::new()),
            custom_icon: cx.use_state(CustomIcon::default()),
            selected_tag: cx.use_state(Tag::Home),
            selected: cx.use_state(0),
            checked: cx.use_state(BTreeSet::new()),
            query: cx.use_state(String::new()),
            changed_only: cx.use_state(false),
            partial: cx.use_state(default_partial),
            apps: cx.use_state(Vec::new()),
            app_query: cx.use_state(String::new()),
            progress: cx.use_async_state(Progress::Idle),
            theme: cx.use_state(RequestedTheme::Default),
            revision: cx.use_state(0),
        };
        if app.link_folder_path.0.is_empty()
            && let Ok(dirs) = SystemLinkDirs::Desktop.get_path()
        {
            app.load(dirs);
        }
        app
    }

    fn load(&self, dirs: Vec<String>) {
        self.link_folder_path.1.call(dirs.clone());
        self.link_info_map.set(get_link_info_map_from_dirs(dirs));
        self.checked.1.call(BTreeSet::new());
        self.selected.1.call(0);
        self.revision.1.call(self.revision.0 + 1);
    }
    fn refresh(&self) {
        self.load(self.link_folder_path.0.clone());
    }
    fn filter(&self, query: String, changed: bool) {
        self.query.1.call(query);
        self.changed_only.1.call(changed);
        self.selected.1.call(0);
        self.checked.1.call(BTreeSet::new());
    }
}

fn app(cx: &mut RenderCx) -> Element {
    let state = AppState::new(cx);
    let (dropped, send) = cx.use_async_state((0u64, Vec::<String>::new()));
    let receiver = state.clone();
    cx.use_effect(dropped.0, move || {
        if !dropped.1.is_empty() && receiver.progress.0 == Progress::Idle {
            window::edit::open_dropped(&receiver, dropped.1);
        }
    });
    let done = state.clone();
    cx.use_effect(state.progress.0.clone(), move || {
        if let Progress::Done { count, errors } = done.progress.0.clone() {
            done.refresh();
            if count > 0 && errors.is_empty() {
                done.custom_icon.1.call(CustomIcon::default());
                done.selected_tag.1.call(Tag::Home);
            }
            done.progress.1.call(Progress::Idle);
            window::actions::report(count, &errors);
        }
    });
    let head = head_view(&state);
    let content = match state.progress.0 {
        Progress::Idle => navigation_view(state, cx.use_inner_size()),
        _ => window::actions::progress_view(&state.progress.0),
    };
    grid((head.grid_row(0), Border::new(content).grid_row(1)))
        .rows([GridLength::Auto, GridLength::Star(1.)])
        .background(window::ui::canvas())
        .resource_overrides(window::ui::resources)
        .allow_drop(true)
        .drag_over(|ctx| {
            if ctx.has_storage_items {
                DragOperation::Copy
            } else {
                DragOperation::None
            }
        })
        .drag_drop(move |ctx| {
            let paths = ctx
                .storage_items()
                .into_iter()
                .filter(|i| !i.is_folder)
                .map(|i| i.path)
                .collect();
            send.call((fastrand::u64(..), paths));
            DragOperation::Copy
        })
        .into()
}

fn main() -> Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    language::set_locale();

    #[cfg(not(linkecho_portable))]
    windows_reactor::bootstrap()?;

    App::new()
        .title("LinkEcho")
        .inner_size(1140., 720.)
        .inner_constraints(InnerConstraints {
            min_width: Some(860.0),
            min_height: Some(560.0),
            ..Default::default()
        })
        .render(app)
}
