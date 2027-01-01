//! Temporary tokens and sessions of the page: in memory only, a restart = everyone signed out.
//! Time is the `now` parameter, there are no clocks inside.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::{Duration, Instant};

use crate::web_gui::guard::ct_eq;

/// How long a temporary token lives, in seconds: the one source for the check, the API reply and the texts.
pub(crate) const TEMP_TTL_SECS: u64 = 600;
pub(crate) const TEMP_TTL: Duration = Duration::from_secs(TEMP_TTL_SECS);

/// The lifetime of a temporary token as a phrase for texts, for example `10 minutes`.
pub(crate) fn temp_ttl_text() -> String {
    format!("{} minutes", TEMP_TTL_SECS / 60)
}
pub(crate) const TEMP_MAX: usize = 8;
pub(crate) const SESSION_TTL: Duration = Duration::from_secs(604_800);
pub(crate) const SESSION_MAX: usize = 64;

/// How the credentials were obtained.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Via {
    PermanentToken,
    TempToken,
    Password,
}

impl Via {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Via::PermanentToken => "token",
            Via::TempToken => "temp",
            Via::Password => "password",
        }
    }
}

/// One open session. It answers only the client address that opened it.
struct Session {
    via: Via,
    client: IpAddr,
    born: Instant,
}

/// One temporary token that is not used yet.
struct Temp {
    token: String,
    /// What the session of this token counts as.
    via: Via,
    born: Instant,
}

pub(crate) struct Tickets {
    temps: Vec<Temp>,
    sessions: HashMap<String, Session>,
}

fn alive(born: Instant, ttl: Duration, now: Instant) -> bool {
    now.saturating_duration_since(born) < ttl
}

impl Tickets {
    pub(crate) fn new() -> Self {
        Tickets {
            temps: Vec::new(),
            sessions: HashMap::new(),
        }
    }

    fn sweep(&mut self, now: Instant) {
        self.temps.retain(|t| alive(t.born, TEMP_TTL, now));
        self.sessions.retain(|_, s| alive(s.born, SESSION_TTL, now));
    }

    pub(crate) fn issue_temp(&mut self, via: Via, now: Instant) -> Result<String, String> {
        let token = crate::web_gui::token::generate()?;
        self.sweep(now);
        if self.temps.len() >= TEMP_MAX {
            self.evict_oldest_temp();
        }
        let temp = Temp {
            token: token.clone(),
            via,
            born: now,
        };
        self.temps.push(temp);
        Ok(token)
    }

    fn evict_oldest_temp(&mut self) {
        let oldest = self
            .temps
            .iter()
            .enumerate()
            .min_by_key(|(_, t)| t.born)
            .map(|(i, _)| i);
        if let Some(i) = oldest {
            self.temps.remove(i);
        }
    }

    /// Compares against all live ones without an early exit; a matching one is deleted and gives its `via`.
    pub(crate) fn take_temp(&mut self, t: &str, now: Instant) -> Option<Via> {
        self.sweep(now);
        let mut found = None;
        for (i, temp) in self.temps.iter().enumerate() {
            if ct_eq(temp.token.as_bytes(), t.as_bytes()) {
                found = Some(i);
            }
        }
        found.map(|i| self.temps.remove(i).via)
    }

    pub(crate) fn open_session(
        &mut self,
        via: Via,
        client: IpAddr,
        now: Instant,
    ) -> Result<String, String> {
        let id = crate::web_gui::token::generate()?;
        self.sweep(now);
        if self.sessions.len() >= SESSION_MAX {
            self.evict_oldest_session();
        }
        let session = Session {
            via,
            client,
            born: now,
        };
        self.sessions.insert(id.clone(), session);
        Ok(id)
    }

    fn evict_oldest_session(&mut self) {
        let oldest = self
            .sessions
            .iter()
            .min_by_key(|(_, s)| s.born)
            .map(|(id, _)| id.clone());
        if let Some(id) = oldest {
            self.sessions.remove(&id);
        }
    }

    /// Another client address gets nothing, and the session stays for its own address.
    pub(crate) fn session(&self, id: &str, client: IpAddr, now: Instant) -> Option<Via> {
        let session = self.sessions.get(id)?;
        let own = session.client == client && alive(session.born, SESSION_TTL, now);
        own.then_some(session.via)
    }

    pub(crate) fn close_session(&mut self, id: &str) {
        self.sessions.remove(id);
    }

    /// Clears sessions only; temporary tokens live until expiry, `take_temp` or `drop_temp_tokens`.
    pub(crate) fn close_sessions_except(&mut self, keep_id: Option<&str>) {
        self.sessions.retain(|id, _| Some(id.as_str()) == keep_id);
    }

    pub(crate) fn drop_temp_tokens(&mut self) {
        self.temps.clear();
    }
}

#[cfg(test)]
#[path = "tickets_tests.rs"]
mod tests;
