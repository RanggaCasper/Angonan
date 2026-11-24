//! adb smart-socket protocol, client side.

use angonan_core::{AppError, AppResult, DeviceId};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub async fn connect(port: u16) -> AppResult<TcpStream> {
    let sock = TcpStream::connect(("127.0.0.1", port)).await.map_err(AppError::adb)?;
    let _ = sock.set_nodelay(true);
    Ok(sock)
}

/// Sends one request and consumes its OKAY, or turns FAIL into an error.
pub async fn request(sock: &mut TcpStream, req: &str, id: Option<&DeviceId>) -> AppResult<()> {
    let msg = format!("{:04x}{req}", req.len());
    sock.write_all(msg.as_bytes()).await.map_err(AppError::adb)?;
    let mut status = [0u8; 4];
    sock.read_exact(&mut status).await.map_err(AppError::adb)?;
    match &status {
        b"OKAY" => Ok(()),
        b"FAIL" => {
            let reason = read_block(sock).await.unwrap_or_default();
            Err(classify(&reason, id))
        }
        other => Err(AppError::adb(format!("unexpected status {other:?}"))),
    }
}

pub async fn read_block(sock: &mut TcpStream) -> AppResult<String> {
    let mut len = [0u8; 4];
    sock.read_exact(&mut len).await.map_err(AppError::adb)?;
    let len = std::str::from_utf8(&len)
        .ok()
        .and_then(|s| usize::from_str_radix(s, 16).ok())
        .ok_or_else(|| AppError::adb("bad length"))?;
    let mut buf = vec![0; len];
    sock.read_exact(&mut buf).await.map_err(AppError::adb)?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

pub async fn open_device(port: u16, id: &DeviceId, service: &str) -> AppResult<TcpStream> {
    let mut sock = connect(port).await?;
    request(&mut sock, &format!("host:transport:{id}"), Some(id)).await?;
    request(&mut sock, service, Some(id)).await?;
    Ok(sock)
}

fn classify(reason: &str, id: Option<&DeviceId>) -> AppError {
    let Some(id) = id.cloned() else {
        return AppError::adb(reason);
    };
    let r = reason.to_ascii_lowercase();
    if r.contains("unauthorized") || r.contains("authorizing") {
        AppError::Unauthorized { id }
    } else if r.contains("not found") {
        AppError::DeviceNotFound { id }
    } else if r.contains("offline") {
        AppError::DeviceOffline { id }
    } else {
        AppError::internal(format!("{id}: {reason}"))
    }
}

/// One line of `track-devices-l`: serial, state and `key:value` attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub serial: String,
    pub state: String,
    pub model: Option<String>,
}

pub fn parse_devices(list: &str) -> Vec<Entry> {
    list.lines()
        .filter_map(|line| {
            let (serial, rest) = line.trim_end().split_once([' ', '\t'])?;
            let rest = rest.trim_start();
            // "no permissions (...)" is the only multi-word state.
            let state = if rest.starts_with("no permissions") {
                "no permissions"
            } else {
                rest.split_whitespace().next()?
            };
            let model = rest
                .split_whitespace()
                .find_map(|p| p.strip_prefix("model:"))
                .map(|m| m.replace('_', " "));
            Some(Entry { serial: serial.to_owned(), state: state.to_owned(), model })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_long_and_short_lists() {
        let list = "R58M123ABCD            device usb:1-1 product:a52 model:SM_A525F device:a52 transport_id:3\n\
                    192.168.1.5:5555       offline transport_id:4\n\
                    ZY22\tunauthorized\n\
                    X1                     no permissions (udev); see [http://x] usb:1 transport_id:9\n";
        let d = parse_devices(list);
        assert_eq!(d.len(), 4);
        assert_eq!(d[0], Entry { serial: "R58M123ABCD".into(), state: "device".into(), model: Some("SM A525F".into()) });
        assert_eq!((d[1].serial.as_str(), d[1].state.as_str()), ("192.168.1.5:5555", "offline"));
        assert_eq!(d[2].state, "unauthorized");
        assert_eq!(d[3].state, "no permissions");
        assert!(parse_devices("").is_empty());
    }

    #[test]
    fn classifies_adb_failures() {
        let id = DeviceId::new("x");
        assert_eq!(classify("device 'x' not found", Some(&id)), AppError::DeviceNotFound { id: id.clone() });
        assert_eq!(classify("device offline", Some(&id)), AppError::DeviceOffline { id: id.clone() });
        assert_eq!(
            classify("device unauthorized.\nThis adb server's...", Some(&id)),
            AppError::Unauthorized { id }
        );
        assert!(matches!(classify("boom", None), AppError::AdbUnavailable { .. }));
    }
}
