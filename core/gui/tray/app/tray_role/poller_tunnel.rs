//! The "Virtual network" checkbox in the poller: a `GET` → `PUT` round with `tunnel.enabled`, and a second round on failure.
//! Whatever the outcome, the last model is forgotten so the next tick shows the node's fact, not the click.

use crate::gui::tray::app::local_api::{self, Reply};

use super::config_doc::ConfigDoc;
use super::poller::Poller;
use crate::gui::tray::tunnel_item::body;

impl Poller {
    pub(super) async fn send_tunnel(&mut self, on: bool) {
        let done = self.try_tunnel_once(on).await || self.try_tunnel_once(on).await;
        self.last_exit_menu = None;
        if !done {
            self.say("tunnel: edit was not applied".to_string());
        }
    }

    async fn try_tunnel_once(&mut self, on: bool) -> bool {
        let token = super::run::read_token(&self.token_path);
        let Ok(Reply::Ok(current)) = local_api::get_config(self.port, &token, None).await else {
            return false;
        };
        let Some(rev) = ConfigDoc::from_value(&current).rev else {
            return false;
        };
        matches!(
            local_api::put_config(self.port, &token, None, &body(rev, on)).await,
            Ok(Reply::Ok(_))
        )
    }
}
