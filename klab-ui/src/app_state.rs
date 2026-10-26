use gpui_kit::{App, AppContext as _, Entity, Global};
use klab_daemon_client::service::DaemonService;

use crate::DaemonModel;

pub struct AppState {
    pub daemon: Entity<DaemonModel>,
}

impl Global for AppState {}

impl AppState {
    pub fn init(service: DaemonService, cx: &mut App) {
        let daemon = cx.new(|cx| DaemonModel::new(service, cx));
        cx.set_global(Self { daemon });
    }

    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }
}
