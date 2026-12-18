//! `SystemOwners`: the owner lookup that asks the system of this computer.

use std::net::SocketAddr;

use tun2proxy::Proto;

use super::super::OwnerLookup;

#[cfg(target_os = "linux")]
use super::linux_table;
#[cfg(target_os = "macos")]
use super::{mac_image, mac_table};
#[cfg(windows)]
use super::{win_image, win_table};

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
