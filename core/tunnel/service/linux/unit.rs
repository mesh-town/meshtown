//! The systemd unit that starts the tunnel service at boot and keeps it running.

/// The text of the unit for the service program at `helper`. The service runs as root and has no sandbox
/// options: `tun2proxy` mounts a file over `/etc/resolv.conf`, and the service reads the `/proc/<pid>/fd` of
/// other users' programs. `PATH` holds only system folders: the service runs programs by their short name.
pub(crate) fn unit_text(helper: &str) -> String {
    format!(
        "[Unit]\n\
         Description=Mesh Town tunnel service\n\
         After=network.target\n\
         \n\
         [Service]\n\
         Environment=PATH=/usr/sbin:/usr/bin:/sbin:/bin\n\
         ExecStart={helper} tunnel-service run\n\
         Restart=always\n\
         \n\
         [Install]\n\
         WantedBy=multi-user.target\n"
    )
}

#[cfg(test)]
#[path = "unit_tests.rs"]
mod tests;
