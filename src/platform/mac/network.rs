use crate::platform::parse_mac_address;
use crate::proto::NetworkCard;
use std::net::Ipv4Addr;
use std::process::Command;

pub fn lan_cards() -> Vec<NetworkCard> {
    Command::new("/sbin/ifconfig")
        .output()
        .map(|o| parse_ifconfig(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

fn parse_ifconfig(text: &str) -> Vec<NetworkCard> {
    let mut cards = Vec::new();
    let mut mac = None;
    for line in text.lines() {
        if !line.starts_with(['\t', ' ']) {
            mac = None;
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        match words[..] {
            ["ether", address, ..] => mac = parse_mac_address(address),
            ["inet", ref rest @ ..] => {
                if let (Some(mac), Some(broadcast)) = (mac, broadcast_in(rest)) {
                    cards.push(NetworkCard {
                        mac,
                        broadcast: broadcast.octets(),
                    });
                }
            }
            _ => {}
        }
    }
    cards
}

fn broadcast_in(words: &[&str]) -> Option<Ipv4Addr> {
    let at = words.iter().position(|w| *w == "broadcast")?;
    words.get(at + 1)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_cards_of_local_networks() {
        let text = "lo0: flags=8049\n\tinet 127.0.0.1 netmask 0xff000000\n\
            en0: flags=8863\n\tether a0:b1:c2:d3:e4:05\n\tinet 192.168.0.7 netmask 0xffffff00 broadcast 192.168.0.255\n\
            utun4: flags=1\n\tinet 100.64.0.1 --> 100.64.0.1 netmask 0xffffffff\n";
        assert_eq!(
            parse_ifconfig(text),
            [NetworkCard {
                mac: [0xa0, 0xb1, 0xc2, 0xd3, 0xe4, 5],
                broadcast: [192, 168, 0, 255],
            }]
        );
    }
}
