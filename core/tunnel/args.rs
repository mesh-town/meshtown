//! Arguments of `tunnel-helper`. The control token is read from a file (0600, written by the node), not taken
//! from the command line, where any local user would see it in the process list.

use std::path::{Path, PathBuf};

/// What the helper was asked to do.
pub(crate) enum Mode {
    /// Bring the tunnel up and keep it until it is stopped.
    Run(RunSpec),
    /// Put the DNS back after a crash, from the state file.
    Restore { state: PathBuf },
}

/// Parameters of a run.
pub(crate) struct RunSpec {
    pub(crate) socks: u16,
    pub(crate) parent: u32,
    pub(crate) state: PathBuf,
    pub(crate) control: u16,
    pub(crate) token_file: PathBuf,
    /// The file with the applications that go into the mesh; none — all of them.
    pub(crate) apps: Option<PathBuf>,
    /// Keep the chosen applications offline after the tunnel is stopped, until the VPN is turned off (the
    /// Windows service does; the other platforms take the flag and ignore it).
    pub(crate) hold: bool,
}

#[derive(clap::Args, Clone, Debug)]
pub(crate) struct HelperArgs {
    /// Port of the node's SOCKS proxy on 127.0.0.1.
    #[arg(
        long,
        value_name = "PORT",
        required_unless_present = "restore",
        conflicts_with = "restore"
    )]
    socks: Option<u16>,
    /// Process id of the node; the helper stops when it is gone.
    #[arg(
        long,
        value_name = "PID",
        required_unless_present = "restore",
        conflicts_with = "restore"
    )]
    parent: Option<u32>,
    /// The state file the helper writes (and `--restore` reads).
    #[arg(long, value_name = "PATH")]
    state: PathBuf,
    /// Port of the control channel on 127.0.0.1.
    #[arg(
        long,
        value_name = "PORT",
        required_unless_present = "restore",
        conflicts_with = "restore"
    )]
    control: Option<u16>,
    /// File with the control channel token.
    #[arg(
        long,
        value_name = "PATH",
        required_unless_present = "restore",
        conflicts_with = "restore"
    )]
    token_file: Option<PathBuf>,
    /// File with the applications that go into the mesh, one per line (a bare `.exe` name or a full path); the
    /// rest of the traffic goes out directly. No file, or an empty one — every application goes into the mesh.
    #[arg(long, value_name = "PATH", conflicts_with = "restore")]
    apps: Option<PathBuf>,
    /// Keep the applications offline while the VPN is on, whatever happens to the tunnel; ignored off Windows.
    #[arg(long, conflicts_with = "restore")]
    hold: bool,
    /// Put the DNS back from the state file of a helper that died, and exit.
    #[arg(long)]
    restore: bool,
}

impl HelperArgs {
    /// The arguments of a run.
    pub(crate) fn run(spec: RunSpec) -> Self {
        Self {
            socks: Some(spec.socks),
            parent: Some(spec.parent),
            state: spec.state,
            control: Some(spec.control),
            token_file: Some(spec.token_file),
            apps: spec.apps,
            hold: spec.hold,
            restore: false,
        }
    }

    /// The arguments of `--restore`.
    pub(crate) fn restore(state: PathBuf) -> Self {
        Self {
            socks: None,
            parent: None,
            state,
            control: None,
            token_file: None,
            apps: None,
            hold: false,
            restore: true,
        }
    }

    /// The command line the helper is started with, subcommand name first. Only values of this struct end up in
    /// it, so no user-supplied text reaches the elevation prompt.
    #[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
    pub(crate) fn argv(&self) -> Vec<String> {
        let path = |p: &Path| p.to_string_lossy().into_owned();
        let mut v = vec![
            "tunnel-helper".to_string(),
            "--state".into(),
            path(&self.state),
        ];
        if let Some(n) = self.socks {
            v.extend(["--socks".into(), n.to_string()]);
        }
        if let Some(n) = self.parent {
            v.extend(["--parent".into(), n.to_string()]);
        }
        if let Some(n) = self.control {
            v.extend(["--control".into(), n.to_string()]);
        }
        if let Some(t) = &self.token_file {
            v.extend(["--token-file".into(), path(t)]);
        }
        if let Some(a) = &self.apps {
            v.extend(["--apps".into(), path(a)]);
        }
        if self.hold {
            v.push("--hold".into());
        }
        if self.restore {
            v.push("--restore".into());
        }
        v
    }

    /// The SOCKS port, the apps file and the hold flag of a run; none for `--restore`.
    pub(crate) fn run_parts(&self) -> Option<(u16, Option<&Path>, bool)> {
        let socks = self.socks?;
        Some((socks, self.apps.as_deref(), self.hold))
    }

    pub(crate) fn mode(self) -> Mode {
        match (self.socks, self.parent, self.control, self.token_file) {
            (Some(socks), Some(parent), Some(control), Some(token_file)) => Mode::Run(RunSpec {
                socks,
                parent,
                state: self.state,
                control,
                token_file,
                apps: self.apps,
                hold: self.hold,
            }),
            _ => Mode::Restore { state: self.state },
        }
    }
}

/// The token from its file: the first line, trimmed; an empty or missing file is an error.
pub(crate) fn read_token(path: &Path) -> anyhow::Result<String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("cannot read the token file: {e}"))?;
    let token = text.lines().next().unwrap_or("").trim().to_string();
    anyhow::ensure!(!token.is_empty(), "the token file is empty");
    Ok(token)
}
