use gpui_kit::{App, AppContext as _, Entity, Global};
use klab_daemon_client::service::DaemonService;
use std::path::PathBuf;

use crate::DaemonModel;
use crate::model::log::LogModel;

pub struct AppState {
    pub daemon: Entity<DaemonModel>,
    pub logs: Entity<LogModel>,
    pub kotlinc_sources: Option<PathBuf>,
}

impl Global for AppState {}

impl AppState {
    pub fn init(service: DaemonService, kotlinc_sources: Option<PathBuf>, cx: &mut App) {
        let daemon = cx.new(|cx| DaemonModel::new(service, cx));
        let logs = cx.new(|_| LogModel::new());
        cx.set_global(Self {
            daemon,
            logs,
            kotlinc_sources,
        });
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}
