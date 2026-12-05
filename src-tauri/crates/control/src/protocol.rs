//! scrcpy 5.0.1 control socket.

use angonan_core::Size;
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt};

pub const KEYCODE_HOME: u32 = 3;
pub const KEYCODE_VOLUME_UP: u32 = 24;
pub const KEYCODE_VOLUME_DOWN: u32 = 25;
pub const KEYCODE_POWER: u32 = 26;
pub const KEYCODE_APP_SWITCH: u32 = 187;

pub const ACTION_DOWN: u8 = 0;
pub const ACTION_UP: u8 = 1;
pub const ACTION_MOVE: u8 = 2;

pub const TEXT_MAX: usize = 300;
pub const CLIPBOARD_MAX: usize = (1 << 18) - 14;
const DEVICE_MESSAGE_MAX: usize = 1 << 18;

#[derive(Debug, Clone, PartialEq)]
pub enum ControlMsg {
    Key { action: u8, keycode: u32, repeat: u32, meta: u32 },
    Text(String),
    Touch { action: u8, pointer: u64, x: i32, y: i32, screen: Size, pressure: f32 },
    Scroll { x: i32, y: i32, screen: Size, dx: f32, dy: f32 },
    BackOrScreenOn { action: u8 },
    SetClipboard { sequence: u64, paste: bool, text: String },
    // Turns the display on or off; the device keeps running (scrcpy's --turn-screen-off).
    SetDisplayPower { on: bool },
    Rotate,
}

impl ControlMsg {
    pub fn write(&self, b: &mut Vec<u8>) {
        match self {
            Self::Key { action, keycode, repeat, meta } => {
                b.extend([0, *action]);
                for v in [keycode, repeat, meta] {
                    b.extend(v.to_be_bytes());
                }
            }
            Self::Text(text) => {
                b.push(1);
                string(b, text);
            }
            Self::Touch { action, pointer, x, y, screen, pressure } => {
                b.extend([2, *action]);
                b.extend(pointer.to_be_bytes());
                position(b, *x, *y, *screen);
                b.extend(u16_fixed(*pressure).to_be_bytes());
                // Finger input has no buttons.
                b.extend([0; 8]);
            }
            Self::Scroll { x, y, screen, dx, dy } => {
                b.push(3);
                position(b, *x, *y, *screen);
                b.extend(i16_fixed(dx / 16.0).to_be_bytes());
                b.extend(i16_fixed(dy / 16.0).to_be_bytes());
                b.extend([0; 4]);
            }
            Self::BackOrScreenOn { action } => b.extend([4, *action]),
            Self::SetClipboard { sequence, paste, text } => {
                b.push(9);
                b.extend(sequence.to_be_bytes());
                b.push(*paste as u8);
                string(b, text);
            }
            Self::SetDisplayPower { on } => b.extend([10, *on as u8]),
            Self::Rotate => b.push(11),
        }
    }
}

fn string(b: &mut Vec<u8>, s: &str) {
    b.extend((s.len() as u32).to_be_bytes());
    b.extend(s.as_bytes());
}

fn position(b: &mut Vec<u8>, x: i32, y: i32, screen: Size) {
    b.extend(x.to_be_bytes());
    b.extend(y.to_be_bytes());
    b.extend((screen.width as u16).to_be_bytes());
    b.extend((screen.height as u16).to_be_bytes());
}

fn u16_fixed(f: f32) -> u16 {
    ((f.clamp(0.0, 1.0) * 65536.0) as u32).min(0xffff) as u16
}

fn i16_fixed(f: f32) -> i16 {
    ((f.clamp(-1.0, 1.0) * 32768.0) as i32).min(0x7fff) as i16
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceMsg {
    AckClipboard(u64),
    Other,
}

pub async fn read_device_msg(r: &mut (impl AsyncRead + Unpin + ?Sized)) -> io::Result<DeviceMsg> {
    let skip = match r.read_u8().await? {
        0 => r.read_u32().await? as usize,
        1 => return Ok(DeviceMsg::AckClipboard(r.read_u64().await?)),
        2 => {
            r.read_u16().await?;
            r.read_u16().await? as usize
        }
        t => return Err(io::Error::new(io::ErrorKind::InvalidData, format!("device message {t}"))),
    };
    if skip > DEVICE_MESSAGE_MAX {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "device message too long"));
    }
    r.read_exact(&mut vec![0; skip]).await?;
    Ok(DeviceMsg::Other)
}

/// Pieces of at most `max` bytes, never splitting a character.
pub fn chunks(text: &str, max: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while rest.len() > max {
        let cut = (1..=max).rev().find(|i| rest.is_char_boundary(*i)).unwrap_or(rest.len());
        let (head, tail) = rest.split_at(cut);
        out.push(head);
        rest = tail;
    }
    if !rest.is_empty() {
        out.push(rest);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(m: ControlMsg) -> Vec<u8> {
        let mut b = Vec::new();
        m.write(&mut b);
        b
    }

    // Expected bytes follow scrcpy's app/tests/test_control_msg_serialize.c (v5.0.1).
    #[test]
    fn keycode() {
        assert_eq!(
            bytes(ControlMsg::Key { action: ACTION_UP, keycode: 66, repeat: 5, meta: 0x41 }),
            [0, 1, 0, 0, 0, 0x42, 0, 0, 0, 5, 0, 0, 0, 0x41]
        );
    }

    #[test]
    fn text() {
        let mut want = vec![1, 0, 0, 0, 0x0d];
        want.extend(b"hello, world!");
        assert_eq!(bytes(ControlMsg::Text("hello, world!".into())), want);
    }

    #[test]
    fn touch() {
        assert_eq!(
            bytes(ControlMsg::Touch {
                action: ACTION_DOWN,
                pointer: 0x1234567887654321,
                x: 100,
                y: 200,
                screen: Size::new(1080, 1920),
                pressure: 1.0,
            }),
            [
                2, 0, 0x12, 0x34, 0x56, 0x78, 0x87, 0x65, 0x43, 0x21, 0, 0, 0, 0x64, 0, 0, 0, 0xc8, 0x04,
                0x38, 0x07, 0x80, 0xff, 0xff, 0, 0, 0, 0, 0, 0, 0, 0
            ]
        );
    }

    #[test]
    fn scroll() {
        assert_eq!(
            bytes(ControlMsg::Scroll { x: 260, y: 1026, screen: Size::new(1080, 1920), dx: 16.0, dy: -16.0 }),
            [3, 0, 0, 0x01, 0x04, 0, 0, 0x04, 0x02, 0x04, 0x38, 0x07, 0x80, 0x7f, 0xff, 0x80, 0, 0, 0, 0, 0]
        );
    }

    #[test]
    fn clipboard_and_simple_messages() {
        let mut want = vec![9, 1, 2, 3, 4, 5, 6, 7, 8, 1, 0, 0, 0, 4];
        want.extend("🙂".as_bytes());
        assert_eq!(
            bytes(ControlMsg::SetClipboard {
                sequence: 0x0102030405060708, paste: true, text: "🙂".into()
            }),
            want
        );
        assert_eq!(bytes(ControlMsg::BackOrScreenOn { action: ACTION_UP }), [4, 1]);
        assert_eq!(bytes(ControlMsg::SetDisplayPower { on: false }), [10, 0]);
        assert_eq!(bytes(ControlMsg::SetDisplayPower { on: true }), [10, 1]);
        assert_eq!(bytes(ControlMsg::Rotate), [11]);
    }

    #[tokio::test]
    async fn reads_device_messages() {
        let raw = [
            0, 0, 0, 0, 2, b'h', b'i', // clipboard
            1, 0, 0, 0, 0, 0, 0, 0, 9, // ack
            2, 0, 1, 0, 1, 5, // uhid output
        ];
        let mut r = raw.as_slice();
        assert_eq!(read_device_msg(&mut r).await.unwrap(), DeviceMsg::Other);
        assert_eq!(read_device_msg(&mut r).await.unwrap(), DeviceMsg::AckClipboard(9));
        assert_eq!(read_device_msg(&mut r).await.unwrap(), DeviceMsg::Other);
        assert!(read_device_msg(&mut [77u8].as_slice()).await.is_err());
    }

    #[test]
    fn splits_text_on_character_boundaries() {
        assert_eq!(chunks("", 4), Vec::<&str>::new());
        assert_eq!(chunks("abcdef", 4), ["abcd", "ef"]);
        assert_eq!(chunks("aé🙂b", 4), ["aé", "🙂", "b"]);
    }
}
