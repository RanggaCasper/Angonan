//! Stand-alone fake adb server for UI work and load measurements.
//! `cargo run -p angonan-testkit --bin fake-adb -- [port] [devices]`

use angonan_testkit::{Clip, FakeAdb, FakeDevice, control_messages};
use tokio::io::{AsyncBufReadExt, BufReader};

#[tokio::main]
async fn main() {
    let mut args = std::env::args().skip(1);
    let port = args.next().unwrap_or_else(|| "5600".into());
    let count: usize = args.next().and_then(|c| c.parse().ok()).unwrap_or(24);
    let models = ["SM-A525F", "Redmi Note 12", "CPH2471", "V2149", "Pixel 7a"];
    let devices = (0..count).map(|i| {
        let mut d = FakeDevice::new(&format!("FAKE{:04}", i + 1));
        d.model = models[i % models.len()].into();
        // A few troubled devices, as in real life.
        match i {
            3 => d.state = "unauthorized".into(),
            7 => d.state = "offline".into(),
            11 => (d.android, d.api, d.shell_v2) = ("6.0.1".into(), 23, false),
            _ => {}
        }
        d
    });
    let clip = Clip::from_annexb(include_bytes!("../../fixtures/thumb.h264"));
    let fake = FakeAdb::start_on(&format!("127.0.0.1:{port}"), devices, clip).await;
    println!("fake adb server with {count} devices on port {}", fake.port());
    // `SERIAL` on stdin answers with the number of control messages per type.
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    while let Ok(Some(serial)) = lines.next_line().await {
        let mut counts = [0usize; 23];
        for m in control_messages(&fake.recorded(serial.trim()).control) {
            counts[m[0] as usize] += 1;
        }
        println!("{counts:?}");
    }
    std::future::pending::<()>().await;
}
