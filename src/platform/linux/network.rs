use crate::platform::parse_mac_address;
use crate::proto::NetworkCard;
use serde::Deserialize;
use std::net::Ipv4Addr;
use std::path::Path;
use std::process::Command;

#[derive(Deserialize)]
struct Interface {
    ifname: String,
    #[serde(default)]
    address: String,
    #[serde(default)]
    addr_info: Vec<Address>,
}

#[derive(Deserialize)]
struct Address {
    broadcast: Option<Ipv4Addr>,
}

pub fn lan_cards() -> Vec<NetworkCard> {
    Command::new("ip")
        .args(["-j", "-4", "addr"])
        .output()
        .map(|o| cards_in(&o.stdout, is_hardware))
        .unwrap_or_default()
}

fn is_hardware(interface: &str) -> bool {
    Path::new("/sys/class/net")
        .join(interface)
        .join("device")
        .exists()
}

fn cards_in(json: &[u8], can_wake: impl Fn(&str) -> bool) -> Vec<NetworkCard> {
    let interfaces: Vec<Interface> = serde_json::from_slice(json).unwrap_or_default();
    let mut cards = vec![];
    for interface in interfaces.iter().filter(|i| can_wake(&i.ifname)) {
        let Some(mac) = parse_mac_address(&interface.address) else {
            continue;
        };
        cards.extend(interface.addr_info.iter().filter_map(|a| {
            Some(NetworkCard {
                mac,
                broadcast: a.broadcast?.octets(),
            })
        }));
    }
    cards
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cards_of_local_networks() {
        let json = br#"[
            {"ifname":"lo","address":"00:00:00:00:00:00","addr_info":[{"local":"127.0.0.1"}]},
            {"ifname":"enp1s0","address":"a0:b1:c2:d3:e4:05","addr_info":[{"broadcast":"192.168.0.255"},{}]},
            {"ifname":"docker0","address":"a0:b1:c2:d3:e4:06","addr_info":[{"broadcast":"172.17.255.255"}]},
            {"ifname":"tailscale0","addr_info":[{"local":"100.64.0.1"}]}
        ]"#;
        assert_eq!(
            cards_in(json, |name| name != "docker0"),
            [NetworkCard {
                mac: [0xa0, 0xb1, 0xc2, 0xd3, 0xe4, 5],
                broadcast: [192, 168, 0, 255],
            }]
        );
        assert!(cards_in(b"not json", |_| true).is_empty());
    }
}
