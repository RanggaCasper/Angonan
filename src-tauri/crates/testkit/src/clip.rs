#[derive(Debug, Clone)]
pub struct Packet {
    pub config: bool,
    pub key: bool,
    pub data: Vec<u8>,
}

/// Encoded video played in a loop by fake phones.
#[derive(Debug, Clone)]
pub struct Clip {
    pub packets: Vec<Packet>,
}

impl Clip {
    /// Not decodable; enough for protocol tests.
    pub fn synthetic() -> Self {
        let mut packets = vec![Packet {
            config: true,
            key: false,
            data: vec![0, 0, 0, 1, 0x67, 0x42, 0xe0, 0x1e, 0, 0, 0, 1, 0x68, 0xce],
        }];
        for i in 0..10u8 {
            let key = i == 0;
            packets.push(Packet {
                config: false,
                key,
                data: vec![0, 0, 0, 1, if key { 0x65 } else { 0x41 }, i],
            });
        }
        Self { packets }
    }

    /// Splits an Annex B H.264 file (one slice per frame) the way MediaCodec does:
    /// SPS+PPS as a config packet, then one packet per frame.
    pub fn from_annexb(bytes: &[u8]) -> Self {
        let mut starts = Vec::new();
        let mut i = 0;
        while i + 3 < bytes.len() {
            if bytes[i..i + 3] == [0, 0, 1] {
                starts.push(i);
                i += 3;
            } else {
                i += 1;
            }
        }
        let mut config = Vec::new();
        let mut frames = Vec::new();
        for (k, &s) in starts.iter().enumerate() {
            let mut end = starts.get(k + 1).copied().unwrap_or(bytes.len());
            while end > s + 4 && bytes[end - 1] == 0 && k + 1 < starts.len() {
                end -= 1;
            }
            let mut nal = vec![0];
            nal.extend(&bytes[s..end]);
            match bytes[s + 3] & 0x1f {
                7 | 8 if frames.is_empty() => config.extend(nal),
                5 => frames.push(Packet { config: false, key: true, data: nal }),
                1 => frames.push(Packet { config: false, key: false, data: nal }),
                _ => {}
            }
        }
        let mut packets = vec![Packet { config: true, key: false, data: config }];
        packets.extend(frames);
        Self { packets }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_annexb_into_config_and_frames() {
        let raw = [
            0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2, 0, 0, 1, 0x06, 9, 0, 0, 1, 0x65, 3, 0, 0, 1, 0x41, 4,
        ];
        let c = Clip::from_annexb(&raw);
        assert_eq!(c.packets.len(), 3);
        assert_eq!(c.packets[0].data, [0, 0, 0, 1, 0x67, 1, 0, 0, 0, 1, 0x68, 2]);
        assert!(c.packets[0].config && c.packets[1].key && !c.packets[2].key);
        assert_eq!(c.packets[2].data, [0, 0, 0, 1, 0x41, 4]);
    }
}
