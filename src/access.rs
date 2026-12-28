use crate::config::Config;
use crate::t;
use crate::tailnet::{Node, Status, is_tailnet};
use std::fmt;
use std::net::IpAddr;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refusal {
    OutsideTheTailnet,
    TailscaleIsOff,
    SameComputer,
    UnknownDevice,
    Blocked,
    Tagged,
    SomeoneElses,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Refusal::OutsideTheTailnet => t!("fora da tailnet", "outside the tailnet"),
            Refusal::TailscaleIsOff => t!("Tailscale desconectado", "Tailscale is disconnected"),
            Refusal::SameComputer => t!("este próprio computador", "this same computer"),
            Refusal::UnknownDevice => t!("dispositivo desconhecido", "unknown device"),
            Refusal::Blocked => t!("bloqueado nas configurações", "blocked in settings"),
            Refusal::Tagged => t!("dispositivo com tag", "tagged device"),
            Refusal::SomeoneElses => t!("pertence a outra pessoa", "belongs to someone else"),
        })
    }
}

pub fn authorize<'a>(
    status: &'a Status,
    from: IpAddr,
    cfg: &Config,
    allow_self: bool,
) -> Result<&'a Node, Refusal> {
    let from = from.to_canonical();
    if !is_tailnet(from) {
        return Err(Refusal::OutsideTheTailnet);
    }
    let me = status.me.as_ref().ok_or(Refusal::TailscaleIsOff)?;
    if me.ips().contains(&from) {
        return allow_self.then_some(me).ok_or(Refusal::SameComputer);
    }
    let node = status
        .peers()
        .find(|n| n.ips().contains(&from))
        .ok_or(Refusal::UnknownDevice)?;
    if cfg.blocked.contains(&node.id) {
        return Err(Refusal::Blocked);
    }
    if node.is_tagged() {
        return Err(Refusal::Tagged);
    }
    let mine = node.user_id == me.user_id && !me.is_tagged() && me.user_id != 0;
    let invited = || {
        status
            .login_of(node)
            .is_some_and(|login| cfg.allow_users.contains(login))
    };
    if mine || invited() {
        Ok(node)
    } else {
        Err(Refusal::SomeoneElses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tailnet::sample_status;

    #[test]
    fn only_my_devices() {
        let (status, cfg) = (sample_status(), Config::default());
        let answer =
            |ip: &str| authorize(&status, ip.parse().unwrap(), &cfg, false).map(|n| &*n.id);
        assert_eq!(answer("100.64.0.2"), Ok("mine"));
        assert_eq!(answer("fd7a:115c:a1e0::2"), Ok("mine"));
        assert_eq!(answer("::ffff:100.64.0.2"), Ok("mine"));
        for (ip, why) in [
            ("100.64.0.3", Refusal::Tagged),
            ("100.64.0.4", Refusal::SomeoneElses),
            ("100.64.0.9", Refusal::UnknownDevice),
            ("100.64.0.1", Refusal::SameComputer),
            ("192.168.0.2", Refusal::OutsideTheTailnet),
            ("127.0.0.1", Refusal::OutsideTheTailnet),
            ("::1", Refusal::OutsideTheTailnet),
            ("8.8.8.8", Refusal::OutsideTheTailnet),
        ] {
            assert_eq!(answer(ip), Err(why), "{ip}");
        }
    }

    #[test]
    fn settings_invite_and_block() {
        let status = sample_status();
        let mut cfg = Config::default();
        let may_enter =
            |cfg: &Config, ip: &str| authorize(&status, ip.parse().unwrap(), cfg, false).is_ok();
        cfg.allow_users.insert("ana@x".into());
        assert!(may_enter(&cfg, "100.64.0.4"));
        cfg.blocked.insert("other".into());
        cfg.blocked.insert("mine".into());
        assert!(!may_enter(&cfg, "100.64.0.4"), "blocking wins");
        assert!(!may_enter(&cfg, "100.64.0.2"));
    }

    #[test]
    fn a_computer_without_an_owner_vouches_for_nobody() {
        let mut status = sample_status();
        status.me.as_mut().unwrap().user_id = 0;
        let from = "100.64.0.2".parse().unwrap();
        assert!(authorize(&status, from, &Config::default(), false).is_err());
    }
}
