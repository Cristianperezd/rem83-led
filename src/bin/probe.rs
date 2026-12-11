//! Lists the keyboard HID interfaces and dumps their report descriptors.
//! Read-only: never sends anything to the keyboard.

use hidapi::HidApi;

const VID: u16 = 0x258A;
const PID: u16 = 0x0049;

fn main() -> anyhow::Result<()> {
    let api = HidApi::new()?;
    for info in api.device_list().filter(|d| d.vendor_id() == VID && d.product_id() == PID) {
        println!(
            "if={} usage_page=0x{:04X} usage=0x{:04X} product={:?}\n  path={}",
            info.interface_number(),
            info.usage_page(),
            info.usage(),
            info.product_string(),
            info.path().to_string_lossy()
        );
        match info.open_device(&api) {
            Ok(dev) => {
                let mut buf = [0u8; 4096];
                match dev.get_report_descriptor(&mut buf) {
                    Ok(n) => println!("  descriptor ({n} bytes): {}", hex(&buf[..n])),
                    Err(e) => println!("  descriptor: error {e}"),
                }
            }
            Err(e) => println!("  open: error {e}"),
        }
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}
