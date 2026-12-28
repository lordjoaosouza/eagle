mod daemon;

pub use daemon::status;

use crate::msg;
use crate::proto::{Os, PORT};
use serde::Deserialize;
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::time::Duration;

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase")]
pub struct Node {
    #[serde(rename = "ID")]
    pub id: String,
    #[serde(default)]
    host_name: String,
    #[serde(rename = "DNSName", default)]
    dns_name: String,
    #[serde(rename = "OS", default)]
    os: String,
    #[serde(rename = "UserID", default)]
    pub user_id: i64,
    #[serde(rename = "TailscaleIPs", default)]
    ips: Option<Vec<IpAddr>>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(default)]
    pub online: bool,
    #[serde(default)]
    cur_addr: String,
}

impl Node {
    pub fn tailnet_name(&self) -> String {
        match self.dns_name.split('.').next() {
            Some(label) if !label.is_empty() => label.to_string(),
            _ => self.host_name.clone(),
        }
    }

    pub fn full_dns_name(&self) -> &str {
        self.dns_name.trim_end_matches('.')
    }

    pub fn ips(&self) -> &[IpAddr] {
        self.ips.as_deref().unwrap_or_default()
    }

    pub fn ip(&self) -> Option<IpAddr> {
        let ips = self.ips();
        ips.iter().find(|i| i.is_ipv4()).or(ips.first()).copied()
    }

    pub fn addr(&self) -> Option<SocketAddr> {
        self.ip().map(|ip| SocketAddr::new(ip, PORT))
    }

    pub fn is_tagged(&self) -> bool {
        self.tags.as_ref().is_some_and(|t| !t.is_empty())
    }

    pub fn is_direct(&self) -> bool {
        !self.cur_addr.is_empty()
    }

    pub fn os_guess(&self) -> Os {
        match self.os.as_str() {
            "macOS" => Os::Mac,
            "windows" => Os::Windows,
            "iOS" | "tvOS" => Os::Ios,
            "android" => Os::Android,
            _ if self.host_name == "homeassistant" => Os::HomeAssistant,
            _ => Os::Linux,
        }
    }

    pub fn is_computer(&self) -> bool {
        matches!(self.os.as_str(), "macOS" | "windows" | "linux")
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct User {
    #[serde(default)]
    login_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Status {
    backend_state: String,
    #[serde(rename = "Self")]
    pub me: Option<Node>,
    #[serde(default)]
    peer: Option<HashMap<String, Node>>,
    #[serde(default)]
    user: Option<HashMap<String, User>>,
}

impl Status {
    pub fn peers(&self) -> impl Iterator<Item = &Node> {
        self.peer.iter().flat_map(HashMap::values)
    }

    pub fn is_running(&self) -> bool {
        self.backend_state == "Running"
    }

    pub fn my_ips(&self) -> &[IpAddr] {
        self.me.as_ref().map_or(&[], Node::ips)
    }

    pub fn login_of(&self, node: &Node) -> Option<&str> {
        let user = self.user.as_ref()?.get(&node.user_id.to_string())?;
        Some(user.login_name.as_str()).filter(|l| !l.is_empty())
    }
}

pub fn is_tailnet(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => v.octets()[0] == 100 && (64..128).contains(&v.octets()[1]),
        IpAddr::V6(v) => v.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

pub fn dial(addr: SocketAddr, timeout: Duration) -> io::Result<TcpStream> {
    let is_a_test_server = cfg!(test) && addr.ip().is_loopback();
    if !is_tailnet(addr.ip()) && !is_a_test_server {
        return Err(msg!(
            "Esse endereço está fora da tailnet",
            "That address is outside the tailnet"
        )
        .into());
    }
    let s = TcpStream::connect_timeout(&addr, timeout)?;
    s.set_nodelay(true)?;
    Ok(s)
}

#[cfg(test)]
pub fn sample_status() -> Status {
    serde_json::from_str(
        r#"{"BackendState":"Running",
        "Self":{"ID":"me","HostName":"mac","DNSName":"mac.x.ts.net.","OS":"macOS","UserID":1,"TailscaleIPs":["100.64.0.1","fd7a:115c:a1e0::1"],"Online":true},
        "Peer":{
          "a":{"ID":"mine","HostName":"pc","DNSName":"pc.x.ts.net.","OS":"linux","UserID":1,"TailscaleIPs":["fd7a:115c:a1e0::2","100.64.0.2"],"Online":true},
          "b":{"ID":"tag","HostName":"vps","DNSName":"vps.x.ts.net.","OS":"linux","UserID":1,"Tags":["tag:server"],"TailscaleIPs":["100.64.0.3"],"Online":true},
          "c":{"ID":"other","HostName":"ana","DNSName":"ana.x.ts.net.","OS":"macOS","UserID":2,"TailscaleIPs":["100.64.0.4"],"Online":true}},
        "User":{"1":{"LoginName":"eu@x"},"2":{"LoginName":"ana@x"}}}"#,
    )
    .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dial_refuses_other_networks() {
        let addr = "192.168.0.10:47110".parse().unwrap();
        assert!(dial(addr, Duration::from_millis(50)).is_err());
    }

    #[test]
    fn prefers_ipv4() {
        let s = sample_status();
        let pc = s.peers().find(|n| n.id == "mine").unwrap();
        assert_eq!(pc.addr().unwrap().to_string(), "100.64.0.2:47110");
    }

    #[test]
    fn only_the_ranges_of_tailscale() {
        for (ip, inside) in [
            ("100.64.0.0", true),
            ("100.127.255.255", true),
            ("100.63.255.255", false),
            ("100.128.0.0", false),
            ("fd7a:115c:a1e0::1", true),
            ("fd7a:115c:a1e1::1", false),
        ] {
            assert_eq!(is_tailnet(ip.parse().unwrap()), inside, "{ip}");
        }
    }
}
