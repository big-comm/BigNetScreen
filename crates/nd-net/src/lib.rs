//! Integration with the system's network services over D-Bus.
//!
//! - NetworkManager: Wi-Fi Direct discovery and groups for Miracast
//!   ([`p2p`]), and the LAN addresses DLNA discovery binds to.
//! - firewalld: the WFD ports, opened on the P2P interface's zone for the
//!   length of a session ([`firewall`]).
//! - The receiver round trip shown while streaming ([`probe`]).
//! - NetworkManager's D-Bus interfaces and LAN addresses, shared by the
//!   above (`networkmanager`).
//!
//! The system bus is unavailable under Flatpak, so the D-Bus parts degrade to
//! errors or no-ops there.

pub mod firewall;
mod networkmanager;
pub mod p2p;
pub mod probe;

/// Did the call fail because no one owns the service's bus name? zbus proxies
/// are lazy, so a missing service only shows up on the first call.
fn is_service_absent(err: &zbus::Error) -> bool {
    matches!(
        err,
        zbus::Error::MethodError(name, _, _)
            if name.as_str() == "org.freedesktop.DBus.Error.ServiceUnknown"
                || name.as_str() == "org.freedesktop.DBus.Error.NameHasNoOwner"
    )
}

#[cfg(test)]
mod tests {
    /// A D-Bus error reply named `name`, as a proxy call returns it.
    pub(crate) fn method_error(name: &str) -> zbus::Error {
        let call = zbus::Message::method_call("/", "Call")
            .unwrap()
            .build(&())
            .unwrap();
        zbus::Message::error(&call.header(), name)
            .unwrap()
            .build(&("detail",))
            .unwrap()
            .into()
    }
}
