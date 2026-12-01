//! The owner of a connection: the program behind a local address and port. Windows and macOS; elsewhere nobody is found.

use std::net::SocketAddr;

use tun2proxy::Proto;

use super::OwnerLookup;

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

#[cfg(not(any(windows, target_os = "macos")))]
impl OwnerLookup for SystemOwners {
    fn image_of(&self, _src: SocketAddr, _proto: Proto) -> Option<String> {
        None
    }
}
