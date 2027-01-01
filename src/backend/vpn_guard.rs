use crate::localization::tr;
use crate::state::{AppState, Client};
use gtk::glib;
use nix::ifaddrs::getifaddrs;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::Path;
use std::time::Duration;

const CHECK_EVERY: Duration = Duration::from_secs(1);
const NETWORK_DEVICES: &str = "/sys/class/net";
const PUBLIC_ADDRESSES: [(&str, &str); 2] = [
    ("0.0.0.0:0", "1.1.1.1:443"),
    ("[::]:0", "[2606:4700:4700::1111]:443"),
];

pub fn ensure_connected(state: &AppState) -> anyhow::Result<()> {
    anyhow::ensure!(
        !state.require_vpn() || everything_goes_through_a_vpn(),
        "Your VPN isn't on, so Roblox wasn't started. Connect it, or turn off \"Only play with my VPN on\" in Settings."
    );
    Ok(())
}

pub fn close_roblox_without_a_vpn(state: &AppState) {
    let state = state.clone();
    glib::timeout_add_local(CHECK_EVERY, move || {
        let nothing_left_to_close = Client::ALL
            .into_iter()
            .all(|client| !state.is_running(client) || state.is_stopping(client));
        if nothing_left_to_close {
            return glib::ControlFlow::Break;
        }
        if state.require_vpn() && !everything_goes_through_a_vpn() {
            for client in Client::ALL {
                super::stop(&state, client);
            }
            state.report_error(tr("Your VPN disconnected, so XylarBlox closed Roblox."));
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

fn everything_goes_through_a_vpn() -> bool {
    let devices: Vec<Option<String>> = PUBLIC_ADDRESSES
        .into_iter()
        .filter_map(|(any_address, public_address)| {
            address_used_to_reach(any_address, public_address)
        })
        .map(device_with)
        .collect();
    !devices.is_empty()
        && devices.iter().all(|device| {
            device
                .as_ref()
                .is_some_and(|device| is_vpn(&Path::new(NETWORK_DEVICES).join(device)))
        })
}

fn address_used_to_reach(any_address: &str, public_address: &str) -> Option<IpAddr> {
    let socket = UdpSocket::bind(any_address).ok()?;
    socket.connect(public_address).ok()?;
    socket.local_addr().ok().map(|address| address.ip())
}

fn device_with(address: IpAddr) -> Option<String> {
    getifaddrs()
        .ok()?
        .find(|interface| {
            interface.address.is_some_and(|interface_address| {
                let v4 = interface_address
                    .as_sockaddr_in()
                    .map(|address| SocketAddr::from(*address).ip());
                let v6 = interface_address
                    .as_sockaddr_in6()
                    .map(|address| SocketAddr::from(*address).ip());
                v4.or(v6) == Some(address)
            })
        })
        .map(|interface| interface.interface_name)
}

fn is_vpn(device: &Path) -> bool {
    device.join("tun_flags").exists()
        || std::fs::read_to_string(device.join("uevent"))
            .is_ok_and(|description| description.lines().any(|line| line == "DEVTYPE=wireguard"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn only_tunnels_count_as_a_vpn() {
        let devices = std::env::temp_dir().join(format!("xylarblox-net-{}", std::process::id()));
        for (device, file, contents) in [
            ("wlan0", "uevent", "DEVTYPE=wlan\nINTERFACE=wlan0\n"),
            ("wg0", "uevent", "DEVTYPE=wireguard\nINTERFACE=wg0\n"),
            ("tun0", "tun_flags", "0x1001\n"),
        ] {
            fs::create_dir_all(devices.join(device)).unwrap();
            fs::write(devices.join(device).join(file), contents).unwrap();
        }
        assert!(!is_vpn(&devices.join("wlan0")));
        assert!(is_vpn(&devices.join("wg0")));
        assert!(is_vpn(&devices.join("tun0")));
        fs::remove_dir_all(&devices).unwrap();
    }

    #[test]
    fn the_device_behind_an_address_is_found() {
        assert_eq!(
            device_with("127.0.0.1".parse().unwrap()).as_deref(),
            Some("lo")
        );
        assert_eq!(device_with("203.0.113.9".parse().unwrap()), None);
    }

    #[test]
    #[ignore = "needs a network whose only way out is a tunnel"]
    fn a_tunnel_that_carries_everything_is_enough() {
        assert!(everything_goes_through_a_vpn());
    }
}
