//! Temperatures and battery current, read through `dumpsys` and world-readable sysfs files.

use serde::{Deserialize, Serialize};
use specta::Type;

const SECTION: &str = "@@angonan:";

/// One shell round trip. Every part may be missing on a given phone.
pub const HEALTH_COMMAND: &str = "dumpsys battery; \
     echo @@angonan:current; cat /sys/class/power_supply/battery/current_now 2>/dev/null \
     || cat /sys/class/power_supply/bms/current_now 2>/dev/null; \
     echo @@angonan:thermal; dumpsys thermalservice 2>/dev/null; \
     echo @@angonan:zones; grep . /sys/class/thermal/thermal_zone*/type /sys/class/thermal/thermal_zone*/temp 2>/dev/null";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Charger {
    Ac,
    Usb,
    Wireless,
    Dock,
}

/// A live reading. `None` means the phone does not expose that value to adb.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceHealth {
    pub battery_temp_c: Option<f32>,
    /// Hottest CPU sensor.
    pub cpu_temp_c: Option<f32>,
    /// Hottest GPU sensor.
    pub gpu_temp_c: Option<f32>,
    /// Battery current in mA: positive flows into the battery, negative out of it.
    pub current_ma: Option<i32>,
    pub voltage_mv: Option<u32>,
    pub charging: bool,
    pub charger: Option<Charger>,
}

pub fn parse(output: &str) -> DeviceHealth {
    let (mut battery, mut current, mut thermal, mut zones) = ("", "", "", "");
    let mut rest = output;
    let mut name = "battery";
    loop {
        let (part, next) = match rest.find(SECTION) {
            Some(i) => (&rest[..i], Some(&rest[i + SECTION.len()..])),
            None => (rest, None),
        };
        match name {
            "battery" => battery = part,
            "current" => current = part,
            "thermal" => thermal = part,
            "zones" => zones = part,
            _ => {}
        }
        let Some(next) = next else { break };
        let (label, after) = next.split_once('\n').unwrap_or((next, ""));
        name = label.trim();
        rest = after;
    }

    let field = |key: &str| {
        battery.lines().find_map(|l| {
            let (k, v) = l.trim().split_once(':')?;
            (k.trim() == key).then(|| v.trim().to_owned())
        })
    };
    let status = field("status").and_then(|v| v.parse::<u32>().ok());
    let charger = [
        ("AC powered", Charger::Ac),
        ("USB powered", Charger::Usb),
        ("Wireless powered", Charger::Wireless),
        ("Dock powered", Charger::Dock),
    ]
    .into_iter()
    .find(|(k, _)| field(k).as_deref() == Some("true"))
    .map(|(_, c)| c);
    // BatteryManager: 2 = charging, 5 = full.
    let charging = matches!(status, Some(2 | 5));
    let hal = parse_thermal(thermal);
    let sysfs = parse_zones(zones);

    DeviceHealth {
        battery_temp_c: field("temperature")
            .and_then(|v| v.parse::<i32>().ok())
            .map(|t| t as f32 / 10.0)
            .filter(|t| plausible(*t))
            .or(hal.battery),
        cpu_temp_c: hal.cpu.or(sysfs.cpu),
        gpu_temp_c: hal.gpu.or(sysfs.gpu),
        current_ma: current.trim().parse::<i64>().ok().map(|raw| {
            // Vendors disagree on both unit and sign. Most report µA; a few old ones mA.
            let ma = if raw.abs() >= 10_000 { raw.abs() / 1000 } else { raw.abs() };
            let into_battery = charger.is_some() && status != Some(3);
            (if into_battery { ma } else { -ma }) as i32
        }),
        voltage_mv: field("voltage").and_then(|v| v.parse().ok()).filter(|v| *v > 0),
        charging,
        charger,
    }
}

#[derive(Default)]
struct Temps {
    cpu: Option<f32>,
    gpu: Option<f32>,
    battery: Option<f32>,
}

impl Temps {
    fn add(slot: &mut Option<f32>, t: f32) {
        if plausible(t) {
            *slot = Some(slot.map_or(t, |s| s.max(t)));
        }
    }
}

fn plausible(t: f32) -> bool {
    t.is_finite() && (-30.0..=150.0).contains(&t) && t != 0.0
}

/// `dumpsys thermalservice` (Android 10+). Prefers the live HAL values over the cached ones.
fn parse_thermal(dump: &str) -> Temps {
    let lines: Vec<&str> = dump.lines().map(str::trim).collect();
    let live = lines.iter().position(|l| l.starts_with("Current temperatures from HAL"));
    let pick: Vec<&str> = match live {
        Some(i) => lines[i + 1..].iter().take_while(|l| l.starts_with("Temperature{")).copied().collect(),
        None => lines.iter().filter(|l| l.starts_with("Temperature{")).copied().collect(),
    };
    let mut temps = Temps::default();
    for line in pick {
        let value = |key: &str| {
            let start = line.find(key)? + key.len();
            let end = line[start..].find([',', '}']).map_or(line.len(), |e| start + e);
            Some(line[start..end].trim())
        };
        let (Some(t), Some(kind)) = (value("mValue=").and_then(|v| v.parse::<f32>().ok()), value("mType="))
        else {
            continue;
        };
        // android.os.Temperature: 0 CPU, 1 GPU, 2 battery.
        match kind {
            "0" => Temps::add(&mut temps.cpu, t),
            "1" => Temps::add(&mut temps.gpu, t),
            "2" => Temps::add(&mut temps.battery, t),
            _ => {}
        }
    }
    temps
}

/// `grep . thermal_zone*/type thermal_zone*/temp`, for phones whose HAL lists no CPU or GPU.
fn parse_zones(out: &str) -> Temps {
    use std::collections::BTreeMap;
    let mut zones: BTreeMap<&str, (Option<String>, Option<f32>)> = BTreeMap::new();
    for line in out.lines() {
        let Some((path, value)) = line.trim().split_once(':') else { continue };
        let Some((zone, file)) = path.rsplit_once('/') else { continue };
        let entry = zones.entry(zone).or_default();
        match file {
            "type" => entry.0 = Some(value.trim().to_ascii_lowercase()),
            "temp" => {
                entry.1 = value.trim().parse::<f32>().ok().map(|v| match v.abs() {
                    a if a >= 1000.0 => v / 1000.0,
                    a if a >= 200.0 => v / 10.0,
                    _ => v,
                })
            }
            _ => {}
        }
    }
    let mut temps = Temps::default();
    for (kind, t) in zones.into_values().filter_map(|(k, t)| Some((k?, t?))) {
        if kind.contains("gpu") {
            Temps::add(&mut temps.gpu, t);
        } else if kind.contains("cpu") || kind.contains("cluster") {
            Temps::add(&mut temps.cpu, t);
        }
    }
    temps
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIXEL: &str = "Current Battery Service state:\n  AC powered: false\n  USB powered: true\n  Wireless powered: false\n  \
        Max charging current: 500000\n  status: 2\n  health: 2\n  present: true\n  level: 64\n  scale: 100\n  voltage: 4012\n  \
        temperature: 312\n  technology: Li-ion\n\
        @@angonan:current\n-1234567\n\
        @@angonan:thermal\nIsStatusOverride: false\nThermal Status: 0\nCached temperatures:\n\
        \tTemperature{mValue=30.1, mType=3, mName=skin, mStatus=0}\n\
        \tTemperature{mValue=99.0, mType=0, mName=stale, mStatus=0}\nHAL Ready: true\n\
        Current temperatures from HAL:\n\
        \tTemperature{mValue=41.5, mType=0, mName=cpu0, mStatus=0}\n\
        \tTemperature{mValue=44.25, mType=0, mName=cpu7, mStatus=0}\n\
        \tTemperature{mValue=38.0, mType=1, mName=gpu, mStatus=0}\n\
        \tTemperature{mValue=31.0, mType=2, mName=battery, mStatus=0}\n\
        Current cooling devices from HAL:\n\
        \tCoolingDevice{mValue=0, mType=2, mName=cpu}\n\
        @@angonan:zones\n/sys/class/thermal/thermal_zone0/type:cpu-0-0-usr\n/sys/class/thermal/thermal_zone0/temp:70000\n";

    #[test]
    fn reads_battery_hal_and_current() {
        let h = parse(PIXEL);
        assert_eq!(h.battery_temp_c, Some(31.2));
        assert_eq!(h.cpu_temp_c, Some(44.25));
        assert_eq!(h.gpu_temp_c, Some(38.0));
        // Negative while charging on Pixels: normalised to into the battery.
        assert_eq!(h.current_ma, Some(1234));
        assert_eq!(h.voltage_mv, Some(4012));
        assert!(h.charging);
        assert_eq!(h.charger, Some(Charger::Usb));
    }

    #[test]
    fn falls_back_to_thermal_zones() {
        let out = "  AC powered: false\n  USB powered: false\n  status: 3\n  temperature: 287\n\
            @@angonan:current\n420\n@@angonan:thermal\n@@angonan:zones\n\
            /sys/class/thermal/thermal_zone0/type:mtktscpu\n/sys/class/thermal/thermal_zone1/type:gpu_therm\n\
            /sys/class/thermal/thermal_zone2/type:battery\n/sys/class/thermal/thermal_zone3/type:cpu-1-usr\n\
            /sys/class/thermal/thermal_zone0/temp:48250\n/sys/class/thermal/thermal_zone1/temp:39\n\
            /sys/class/thermal/thermal_zone2/temp:28000\n/sys/class/thermal/thermal_zone3/temp:0\n";
        let h = parse(out);
        assert_eq!(h.battery_temp_c, Some(28.7));
        assert_eq!(h.cpu_temp_c, Some(48.25));
        assert_eq!(h.gpu_temp_c, Some(39.0));
        // Unplugged: out of the battery, in mA already.
        assert_eq!(h.current_ma, Some(-420));
        assert!(!h.charging);
        assert_eq!(h.charger, None);
    }

    #[test]
    fn missing_everything_is_none() {
        let h = parse("");
        assert_eq!(
            h,
            DeviceHealth {
                battery_temp_c: None,
                cpu_temp_c: None,
                gpu_temp_c: None,
                current_ma: None,
                voltage_mv: None,
                charging: false,
                charger: None,
            }
        );
    }
}
