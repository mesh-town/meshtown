//! The change of the app list as a plain function: the old list and an action give the new list or a refusal.

/// What a command does to the list.
pub(super) enum Action<'a> {
    Add(&'a [String]),
    Remove(&'a [String]),
}

/// Why a change is refused.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    /// An app name is empty.
    Empty,
    /// These apps to remove are not in the list.
    Missing(Vec<String>),
}

impl Refusal {
    /// The text for the person, one line for each missing app.
    pub(super) fn text(&self) -> String {
        match self {
            Refusal::Empty => "An app name cannot be empty.".to_string(),
            Refusal::Missing(apps) => apps
                .iter()
                .map(|a| format!("{a} is not in the list"))
                .collect::<Vec<_>>()
                .join("\n"),
        }
    }
}

/// The new list and the notes to print.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Plan {
    pub(super) list: Vec<String>,
    pub(super) notes: Vec<String>,
}

/// The text of an app in one spelling: the same as the matching of the tunnel does.
fn same_key(text: &str) -> String {
    text.trim().replace('/', "\\").to_lowercase()
}

fn position(list: &[String], app: &str) -> Option<usize> {
    let key = same_key(app);
    list.iter().position(|a| same_key(a) == key)
}

/// Applies `action` to `old`. An empty name, or a name to remove that is not in the list, is a refusal.
pub(super) fn plan(old: &[String], action: Action) -> Result<Plan, Refusal> {
    match action {
        Action::Add(apps) => add(old, apps),
        Action::Remove(apps) => remove(old, apps),
    }
}

fn add(old: &[String], apps: &[String]) -> Result<Plan, Refusal> {
    let mut list = old.to_vec();
    let mut notes = Vec::new();
    for app in apps {
        if app.trim().is_empty() {
            return Err(Refusal::Empty);
        }
        match position(&list, app) {
            Some(_) => notes.push(format!("{app} is already in the list")),
            None => list.push(app.trim().to_string()),
        }
    }
    Ok(Plan { list, notes })
}

fn remove(old: &[String], apps: &[String]) -> Result<Plan, Refusal> {
    let mut list = old.to_vec();
    let mut missing = Vec::new();
    for app in apps {
        match position(&list, app) {
            Some(at) => {
                list.remove(at);
            }
            None => missing.push(app.clone()),
        }
    }
    match missing.is_empty() {
        true => Ok(Plan {
            list,
            notes: Vec::new(),
        }),
        false => Err(Refusal::Missing(missing)),
    }
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
