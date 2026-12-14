use super::*;

/// Answers by a script and writes the calls into a journal.
struct Script {
    facts: Facts,
    session_ok: bool,
    service_ok: bool,
    journal: Vec<&'static str>,
}

fn script(status: &str) -> Script {
    let facts = Facts {
        version: "1.0.0".into(),
        available: true,
        reason: String::new(),
        status: status.into(),
        no_apps: false,
    };
    Script {
        facts,
        session_ok: true,
        service_ok: true,
        journal: Vec::new(),
    }
}

impl Steps for Script {
    fn facts(&mut self) -> anyhow::Result<Facts> {
        self.journal.push("facts");
        Ok(Facts {
            version: self.facts.version.clone(),
            available: self.facts.available,
            reason: self.facts.reason.clone(),
            status: self.facts.status.clone(),
            no_apps: self.facts.no_apps,
        })
    }

    fn session(&mut self) -> anyhow::Result<()> {
        self.journal.push("session");
        anyhow::ensure!(self.session_ok, "ssh");
        Ok(())
    }

    fn service(&mut self) -> anyhow::Result<()> {
        self.journal.push("service");
        anyhow::ensure!(self.service_ok, "service");
        Ok(())
    }

    fn enable(&mut self) -> anyhow::Result<()> {
        self.journal.push("put");
        Ok(())
    }
}

#[test]
fn ssh_refusal_touches_nothing() {
    let mut s = script("off");
    s.session_ok = false;
    assert!(switch_on(&mut s, "1.0.0").is_err());
    assert_eq!(s.journal, ["facts", "session"]);
}

#[test]
fn already_on_changes_nothing() {
    let mut s = script("on");
    assert_eq!(switch_on(&mut s, "1.0.0").unwrap(), Outcome::AlreadyOn);
    assert_eq!(s.journal, ["facts"]);
}

#[test]
fn other_version_refused() {
    let mut s = script("off");
    let text = switch_on(&mut s, "1.0.1").unwrap_err().to_string();
    assert!(text.contains("Restart Mesh Town"), "{text}");
    assert!(text.contains("1.0.0") && text.contains("1.0.1"), "{text}");
    assert_eq!(s.journal, ["facts"]);
}

#[test]
fn unavailable_gives_reason() {
    let mut s = script("off");
    s.facts.available = false;
    s.facts.reason = "needs systemd".into();
    let text = switch_on(&mut s, "1.0.0").unwrap_err().to_string();
    assert_eq!(text, "needs systemd");
    assert_eq!(s.journal, ["facts"]);
}

#[test]
fn service_failure_sends_no_put() {
    let mut s = script("off");
    s.service_ok = false;
    assert!(switch_on(&mut s, "1.0.0").is_err());
    assert_eq!(s.journal, ["facts", "session", "service"]);
}

#[test]
fn order_is_session_service_put() {
    let mut s = script("error");
    let done = switch_on(&mut s, "1.0.0").unwrap();
    assert_eq!(
        done,
        Outcome::Enabled {
            first: "error".into()
        }
    );
    assert_eq!(s.journal, ["facts", "session", "service", "put"]);
}

#[test]
fn empty_app_list_refused_before_put() {
    let mut s = script("off");
    s.facts.no_apps = true;
    let text = switch_on(&mut s, "1.0.0").unwrap_err().to_string();
    assert!(text.contains("vpn apps add <APP>"), "{text}");
    assert_eq!(s.journal, ["facts"]);
}
