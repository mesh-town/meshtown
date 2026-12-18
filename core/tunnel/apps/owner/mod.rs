//! The owner of a connection: the program behind a local address and port. Windows, macOS and Linux; elsewhere nobody is found.
//!
//! Other modules:
//! - `linux_table` — linux socket tables and process list: the program behind a local end
//! - `mac_image` — executable path of a process on macOS
//! - `mac_sys` — the `libproc` calls; the only `unsafe` of the macOS owner lookup
//! - `mac_table` — sockets of all processes on macOS: the process behind a local end
//! - `pick` — chooses the row of a connection table, apart from system calls
//! - `win_image` — executable path of a process, with a short cache by process id
//! - `win_table` — windows connection tables: the process behind a local end

use std::net::SocketAddr;

use tun2proxy::Proto;

use super::OwnerLookup;

#[cfg(any(target_os = "linux", all(test, unix)))]
mod linux_table;
#[cfg(target_os = "macos")]
mod mac_image;
#[cfg(target_os = "macos")]
mod mac_sys;
#[cfg(target_os = "macos")]
mod mac_table;
mod pick;
#[cfg(windows)]
pub(crate) mod win_image;
#[cfg(windows)]
mod win_table;

/// Asks the system: the connection tables give the process id, the process gives its executable's path.
#[derive(Default)]
pub(crate) struct SystemOwners {
    #[cfg(windows)]
    images: win_image::ImageCache,
}

#[cfg(windows)]
impl OwnerLookup for SystemOwners {
    fn image_of(&self, src: SocketAddr, proto: Proto) -> Option<String> {
        let pid = win_table::owner_pid(src, proto)?;
        self.images.image_of(pid)
    }
}

#[cfg(target_os = "macos")]
impl OwnerLookup for SystemOwners {
    fn image_of(&self, src: SocketAddr, proto: Proto) -> Option<String> {
        let pid = mac_table::owner_pid(src, proto)?;
        mac_image::image_of(pid)
    }
}

#[cfg(target_os = "linux")]
impl OwnerLookup for SystemOwners {
    fn image_of(&self, src: SocketAddr, proto: Proto) -> Option<String> {
        linux_table::image_of(std::path::Path::new("/proc"), src, proto)
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
impl OwnerLookup for SystemOwners {
    fn image_of(&self, _src: SocketAddr, _proto: Proto) -> Option<String> {
        None
    }
}
