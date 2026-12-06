use angonan_core::{Battery, DeviceId, Transport};

/// One shell round trip for everything the device list shows.
pub const PROPS_COMMAND: &str = "getprop ro.product.model; getprop ro.product.manufacturer; \
     getprop ro.build.version.release; getprop ro.build.version.sdk; \
     getprop gsm.sim.operator.alpha; dumpsys battery";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Props {
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub android_version: Option<String>,
    pub api_level: Option<u32>,
    pub sims: Vec<String>,
    pub battery: Option<Battery>,
}

pub fn parse(output: &str) -> Props {
    let mut lines = output.lines().map(str::trim);
    let mut next = || lines.next().filter(|l| !l.is_empty()).map(str::to_owned);
    let (model, manufacturer, android_version) = (next(), next(), next());
    let api_level = next().and_then(|s| s.parse().ok());
    let sims = next().map(|s| parse_sims(&s)).unwrap_or_default();
    Props { model, manufacturer, android_version, api_level, sims, battery: parse_battery(output) }
}

/// Operator names of the inserted SIM cards. Dual-SIM phones list one per slot, separated
/// by commas, and leave an empty slot blank.
fn parse_sims(value: &str) -> Vec<String> {
    value.split(',').map(str::trim).filter(|n| !n.is_empty()).map(str::to_owned).collect()
}

fn parse_battery(output: &str) -> Option<Battery> {
    let field = |name: &str| {
        output.lines().find_map(|l| {
            let (k, v) = l.trim().split_once(':')?;
            (k == name).then(|| v.trim().parse::<i64>().ok()).flatten()
        })
    };
    let level = field("level")?.clamp(0, 100) as u8;
    // BatteryManager: 2 = charging, 5 = full.
    let charging = matches!(field("status"), Some(2 | 5));
    // Zero is what phones without a sensor report.
    let temperature = field("temperature").filter(|t| *t != 0 && (-300..=1500).contains(t)).map(|t| t as i16);
    Some(Battery { level, charging, temperature })
}

pub fn transport_of(id: &DeviceId) -> Transport {
    let s = id.as_str();
    if s.starts_with("emulator-") {
        Transport::Emulator
    } else if s.contains(':') || s.contains("._adb-tls-connect.") {
        Transport::Tcp
    } else {
        Transport::Usb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_props_and_battery() {
        let out = "SM-A525F\r\nsamsung\r\n6.0.1\r\n23\r\nTelkomsel,\r\nCurrent Battery Service state:\r\n  AC powered: false\r\n  Max charging current: 0\r\n  status: 5\r\n  health: 2\r\n  level: 100\r\n  scale: 100\r\n  temperature: 287\r\n";
        assert_eq!(
            parse(out),
            Props {
                model: Some("SM-A525F".into()),
                manufacturer: Some("samsung".into()),
                android_version: Some("6.0.1".into()),
                api_level: Some(23),
                sims: vec!["Telkomsel".into()],
                battery: Some(Battery { level: 100, charging: true, temperature: Some(287) }),
            }
        );
    }

    #[test]
    fn tolerates_missing_values() {
        let p = parse("\n\n\n\n\n");
        assert_eq!(p, Props::default());
        assert_eq!(parse(""), Props::default());
    }

    #[test]
    fn reads_sim_operators() {
        assert_eq!(parse_sims("Telkomsel"), ["Telkomsel"]);
        assert_eq!(parse_sims("Telkomsel,XL Axiata"), ["Telkomsel", "XL Axiata"]);
        assert_eq!(parse_sims(",IM3"), ["IM3"]);
        assert!(parse_sims(",").is_empty());
        assert!(parse_sims("").is_empty());
    }

    #[test]
    fn recognises_transports() {
        assert_eq!(transport_of(&DeviceId::new("emulator-5554")), Transport::Emulator);
        assert_eq!(transport_of(&DeviceId::new("10.0.0.2:5555")), Transport::Tcp);
        assert_eq!(transport_of(&DeviceId::new("adb-R5-x._adb-tls-connect._tcp")), Transport::Tcp);
        assert_eq!(transport_of(&DeviceId::new("R58M1")), Transport::Usb);
    }
}
