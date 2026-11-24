//! Wireless debugging through the adb server.

use crate::wire;
use angonan_core::{AppError, AppResult, DeviceId};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::time::timeout;

const TIMEOUT: Duration = Duration::from_secs(20);
pub const TCPIP_PORT: u16 = 5555;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WirelessKind {
    /// Waiting for a pairing code.
    Pairing,
    /// Paired devices can connect here (Android 11+).
    Connect,
    /// `adb tcpip`, no pairing.
    Legacy,
}

/// Found on the LAN through mDNS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WirelessService {
    pub name: String,
    pub kind: WirelessKind,
    pub address: String,
}

/// Accepts `host`, `host:port` and IPv4 only; adb itself would accept much more.
pub fn normalize(address: &str, default_port: Option<u16>) -> AppResult<String> {
    let bad = || AppError::validation("address", "ip:port");
    let address = address.trim();
    if let Ok(a) = address.parse::<SocketAddr>()
        && a.is_ipv4()
        && a.port() > 0
    {
        return Ok(a.to_string());
    }
    let ip: Ipv4Addr = address.parse().map_err(|_| bad())?;
    default_port.map(|p| format!("{ip}:{p}")).ok_or_else(bad)
}

async fn host(port: u16, request: &str) -> AppResult<String> {
    timeout(TIMEOUT, async {
        let mut sock = wire::connect(port).await?;
        wire::request(&mut sock, request, None).await?;
        wire::read_block(&mut sock).await
    })
    .await
    .unwrap_or_else(|_| Err(AppError::adb("timeout")))
}

/// adb reports most failures as an OKAY answer with a sentence.
fn check(answer: &str, good: &[&str]) -> AppResult<()> {
    if good.iter().any(|g| answer.to_ascii_lowercase().contains(g)) {
        Ok(())
    } else {
        Err(AppError::adb(answer.trim()))
    }
}

pub async fn connect(port: u16, address: &str) -> AppResult<()> {
    let answer = host(port, &format!("host:connect:{}", normalize(address, Some(TCPIP_PORT))?)).await?;
    // "failed to connect to", "cannot connect", "failed to authenticate".
    if answer.starts_with("connected to") || answer.starts_with("already connected") {
        return Ok(());
    }
    Err(AppError::adb(answer.trim()))
}

pub async fn disconnect(port: u16, address: &str) -> AppResult<()> {
    let answer = host(port, &format!("host:disconnect:{address}")).await?;
    check(&answer, &["disconnected"])
}

pub async fn pair(port: u16, address: &str, code: &str) -> AppResult<()> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(AppError::validation("code", "6 digits"));
    }
    let address = normalize(address, None)?;
    let answer = host(port, &format!("host:pair:{code}:{address}")).await?;
    check(&answer, &["successfully paired"])
}

pub async fn services(port: u16) -> AppResult<Vec<WirelessService>> {
    Ok(parse_services(&host(port, "host:mdns:services").await?))
}

/// Restarts adbd of a USB device in TCP mode and returns its address.
pub async fn enable(port: u16, id: &DeviceId, ip: Ipv4Addr) -> AppResult<String> {
    timeout(TIMEOUT, async {
        let mut sock = wire::open_device(port, id, &format!("tcpip:{TCPIP_PORT}")).await?;
        let mut answer = String::new();
        let _ = sock.read_to_string(&mut answer).await;
        if !answer.is_empty() {
            check(&answer, &["restarting in tcp mode"])?;
        }
        // adbd needs a moment to listen again.
        let address = format!("{ip}:{TCPIP_PORT}");
        let mut last = AppError::adb("not listening");
        for _ in 0..8 {
            tokio::time::sleep(Duration::from_millis(700)).await;
            match connect(port, &address).await {
                Ok(()) => return Ok(address),
                Err(e) => last = e,
            }
        }
        Err(last)
    })
    .await
    .unwrap_or_else(|_| Err(AppError::adb("timeout")))
}

/// WLAN address from `ip -f inet addr show`.
pub fn parse_wlan_ip(output: &str) -> Option<Ipv4Addr> {
    let mut wlan = false;
    for line in output.lines() {
        if line.starts_with(|c: char| c.is_ascii_digit()) {
            wlan = line.contains(": wlan") || line.contains(": wifi");
        } else if wlan && let Some(rest) = line.trim().strip_prefix("inet ") {
            let ip: Ipv4Addr = rest.split(['/', ' ']).next()?.parse().ok()?;
            if !ip.is_loopback() {
                return Some(ip);
            }
        }
    }
    None
}

fn parse_services(list: &str) -> Vec<WirelessService> {
    list.lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let (name, kind, address) = (f.next()?, f.next()?, f.next()?);
            let kind = match kind.trim_end_matches('.') {
                "_adb-tls-pairing._tcp" => WirelessKind::Pairing,
                "_adb-tls-connect._tcp" => WirelessKind::Connect,
                "_adb._tcp" => WirelessKind::Legacy,
                _ => return None,
            };
            let address = normalize(address, None).ok()?;
            Some(WirelessService { name: name.to_owned(), kind, address })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_plain_addresses() {
        assert_eq!(normalize(" 192.168.1.5:37001 ", None).unwrap(), "192.168.1.5:37001");
        assert_eq!(normalize("192.168.1.5", Some(5555)).unwrap(), "192.168.1.5:5555");
        for bad in ["192.168.1.5", "host:1", "1.2.3.4:0", "1.2.3.4:1:evil", "", "[::1]:5555", "1.2.3.4:99999"]
        {
            assert!(normalize(bad, None).is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_mdns_services() {
        let list = "adb-R58-x7Yz\t_adb-tls-connect._tcp\t192.168.1.5:37001\n\
                    adb-R58-x7Yz\t_adb-tls-pairing._tcp.\t192.168.1.5:41234\n\
                    old\t_adb._tcp\t10.0.0.9:5555\nnoise\t_http._tcp\t1.1.1.1:80\nbroken\n";
        let s = parse_services(list);
        assert_eq!(s.len(), 3);
        assert_eq!((s[0].kind, s[0].address.as_str()), (WirelessKind::Connect, "192.168.1.5:37001"));
        assert_eq!(s[1].kind, WirelessKind::Pairing);
        assert_eq!(s[2].kind, WirelessKind::Legacy);
    }

    #[test]
    fn finds_the_wlan_address() {
        let out = "1: lo: <LOOPBACK> mtu 65536\n    inet 127.0.0.1/8 scope host lo\n\
                   12: rmnet0: <UP>\n    inet 10.9.8.7/30 scope global rmnet0\n\
                   30: wlan0: <BROADCAST>\n    inet 192.168.1.23/24 brd 192.168.1.255 scope global wlan0\n";
        assert_eq!(parse_wlan_ip(out), Some(Ipv4Addr::new(192, 168, 1, 23)));
        assert_eq!(parse_wlan_ip("1: lo:\n    inet 127.0.0.1/8"), None);
    }

    #[test]
    fn failures_inside_okay_answers_are_errors() {
        assert!(check("Successfully paired to 1.2.3.4:5 [guid=x]", &["successfully paired"]).is_ok());
        assert!(
            check("Failed: Wrong password or connection was dropped.", &["successfully paired"]).is_err()
        );
    }
}
