use crate::config::{self, Config};
use crate::msg;
use crate::proto::{Computer, Os};
use crate::tailnet::{self, Node, Status};
use std::io;
use std::net::SocketAddr;

#[derive(Clone)]
pub struct Target {
    pub name: String,
    pub addr: SocketAddr,
    pub os: Os,
}

pub fn find<'a>(status: &'a Status, cfg: &Config, who: &str) -> Option<&'a Node> {
    let wanted = who.trim_end_matches('.').to_lowercase();
    status.peers().chain(status.me.iter()).find(|n| {
        n.id == who
            || cfg.name_of(n).to_lowercase() == wanted
            || n.tailnet_name().to_lowercase() == wanted
            || n.full_dns_name().to_lowercase() == wanted
            || n.ips().iter().any(|i| i.to_string() == wanted)
    })
}

pub fn resolve(who: &str) -> io::Result<Target> {
    let status = tailnet::status()?;
    if !status.is_running() {
        return Err(msg!("O Tailscale está desconectado", "Tailscale is disconnected").into());
    }
    let cfg = config::load();
    let node = find(&status, &cfg, who).ok_or_else(|| {
        io::Error::from(msg!(
            "\"{who}\" não está na sua tailnet",
            "\"{who}\" is not in your tailnet"
        ))
    })?;
    let addr = node.addr().ok_or_else(|| {
        io::Error::from(msg!(
            "Esse computador não tem endereço",
            "That computer has no address"
        ))
    })?;
    Ok(Target {
        name: cfg.name_of(node),
        addr,
        os: cfg.os_of(node),
    })
}

pub fn with_eagle(status: &Status, cfg: &Config) -> Vec<Computer> {
    let describe = |n: &Node, os: Os, online: bool| {
        Some(Computer {
            id: n.id.clone(),
            name: cfg.name_of(n),
            os,
            address: n.ip()?.to_string(),
            online,
        })
    };
    let me = status
        .me
        .as_ref()
        .and_then(|m| describe(m, Os::current(), true));
    let mut others: Vec<Computer> = status
        .peers()
        .filter_map(|n| describe(n, *cfg.known.get(&n.id)?, n.online))
        .collect();
    others.sort_by_key(|c| c.name.to_lowercase());
    me.into_iter().chain(others).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tailnet::sample_status;

    #[test]
    fn finds_by_any_name_or_address() {
        let status = sample_status();
        let mut cfg = Config::default();
        cfg.names.insert("mine".into(), "Escritório".into());
        let id = |who: &str| find(&status, &cfg, who).map(|n| n.id.as_str());
        for who in ["PC", "pc.x.ts.net", "pc.x.ts.net.", "escritório", "mine"] {
            assert_eq!(id(who), Some("mine"), "{who}");
        }
        assert_eq!(id("100.64.0.4"), Some("other"));
        assert_eq!(id("nada"), None);
    }

    #[test]
    fn lists_itself_and_those_seen_running_eagle() {
        let mut cfg = Config::default();
        cfg.known.insert("mine".into(), Os::Ubuntu);
        let list = with_eagle(&sample_status(), &cfg);
        let ids: Vec<_> = list.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["me", "mine"]);
        assert_eq!(list[1].os, Os::Ubuntu);
        assert_eq!(list[1].address, "100.64.0.2");
    }
}
