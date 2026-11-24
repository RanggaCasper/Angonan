//! scrcpy 5.0.1 video stream, device to computer.

use angonan_core::Size;
use bytes::Bytes;
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt};

pub const CODEC_H264: u32 = 0x6832_3634;
/// Control message that asks for a new capture session (and so a keyframe).
pub const RESET_VIDEO: [u8; 1] = [17];

const FLAG_SESSION: u64 = 1 << 63;
const FLAG_CONFIG: u64 = 1 << 62;
const FLAG_KEY: u64 = 1 << 61;
const MAX_PACKET: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Packet {
    Session(Size),
    Config(Bytes),
    Frame { pts: u64, key: bool, data: Bytes },
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

pub async fn read_codec(r: &mut (impl AsyncRead + Unpin + ?Sized)) -> io::Result<()> {
    match r.read_u32().await? {
        CODEC_H264 => Ok(()),
        0 => Err(bad("device disabled the video stream")),
        1 => Err(bad("device could not configure the encoder")),
        other => Err(bad(format!("unexpected codec {other:#010x}"))),
    }
}

pub async fn read_packet(r: &mut (impl AsyncRead + Unpin + ?Sized)) -> io::Result<Packet> {
    let mut head = [0u8; 12];
    r.read_exact(&mut head).await?;
    let first = u64::from_be_bytes(head[..8].try_into().expect("8 bytes"));
    let last = u32::from_be_bytes(head[8..].try_into().expect("4 bytes"));
    if first & FLAG_SESSION != 0 {
        return Ok(Packet::Session(Size::new(first as u32, last)));
    }
    let len = last as usize;
    if len > MAX_PACKET {
        return Err(bad(format!("packet of {len} bytes")));
    }
    let mut data = vec![0; len];
    r.read_exact(&mut data).await?;
    let data = Bytes::from(data);
    if first & FLAG_CONFIG != 0 {
        return Ok(Packet::Config(data));
    }
    Ok(Packet::Frame { pts: first & (FLAG_KEY - 1), key: first & FLAG_KEY != 0, data })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reads_session_config_and_frames() {
        // Byte layout from scrcpy doc/develop.md.
        let mut raw: Vec<u8> = b"h264".to_vec();
        raw.extend([0x80, 0, 0, 0, 0, 0, 0x04, 0x38, 0, 0, 0x09, 0x60]);
        raw.extend([0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0xAA, 0xBB]);
        raw.extend([0x20, 0, 0, 0, 0, 0, 0x01, 0x00, 0, 0, 0, 1, 0xCC]);
        raw.extend([0x00, 0, 0, 0, 0, 0, 0x02, 0x00, 0, 0, 0, 1, 0xDD]);
        let mut r = raw.as_slice();
        read_codec(&mut r).await.unwrap();
        assert_eq!(read_packet(&mut r).await.unwrap(), Packet::Session(Size::new(1080, 2400)));
        assert_eq!(read_packet(&mut r).await.unwrap(), Packet::Config(Bytes::from_static(&[0xAA, 0xBB])));
        assert_eq!(
            read_packet(&mut r).await.unwrap(),
            Packet::Frame { pts: 256, key: true, data: Bytes::from_static(&[0xCC]) }
        );
        assert_eq!(
            read_packet(&mut r).await.unwrap(),
            Packet::Frame { pts: 512, key: false, data: Bytes::from_static(&[0xDD]) }
        );
        assert!(read_packet(&mut r).await.is_err());
    }

    #[tokio::test]
    async fn rejects_other_codecs_and_huge_packets() {
        assert!(read_codec(&mut b"h265".as_slice()).await.is_err());
        assert!(read_codec(&mut [0, 0, 0, 1].as_slice()).await.is_err());
        let huge = [0, 0, 0, 0, 0, 0, 0, 1, 0xFF, 0xFF, 0xFF, 0xFF];
        assert!(read_packet(&mut huge.as_slice()).await.is_err());
    }
}
