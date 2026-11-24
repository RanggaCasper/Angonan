//! Video role of the realtime socket.

use angonan_core::DeviceId;
use bytes::{BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProfileKind {
    Thumb,
    Full,
}

/// Messages from a decoder worker. `handle` is chosen by the client and tags
/// every binary message of that subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum VideoClientMsg {
    Sub {
        id: DeviceId,
        handle: u16,
        profile: ProfileKind,
    },
    Unsub {
        handle: u16,
    },
    /// The decoder lost sync and needs a keyframe.
    Refresh {
        handle: u16,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FrameKind {
    Session = 0,
    Config = 1,
    Key = 2,
    Delta = 3,
}

const VERSION: u8 = 1;
pub const HEADER: usize = 12;

/// `u8 version, u8 kind, u16 handle, u64 pts, payload`, big-endian.
pub fn encode(kind: FrameKind, handle: u16, pts: u64, payload: &[u8]) -> Bytes {
    let mut b = BytesMut::with_capacity(HEADER + payload.len());
    b.put_u8(VERSION);
    b.put_u8(kind as u8);
    b.put_u16(handle);
    b.put_u64(pts);
    b.put_slice(payload);
    b.freeze()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_the_documented_layout() {
        let b = encode(FrameKind::Key, 0x0102, 0x0304, &[9, 8]);
        assert_eq!(&b[..], &[1, 2, 1, 2, 0, 0, 0, 0, 0, 0, 3, 4, 9, 8]);
    }

    #[test]
    fn parses_client_messages() {
        let m: VideoClientMsg =
            serde_json::from_str(r#"{"t":"sub","id":"A","handle":3,"profile":"thumb"}"#).unwrap();
        assert_eq!(m, VideoClientMsg::Sub { id: DeviceId::new("A"), handle: 3, profile: ProfileKind::Thumb });
    }
}
