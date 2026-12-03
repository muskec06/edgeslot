//! Logger: appends `seq value` lines for `filter/clean` to `readings.txt`
//! in its working folder.

use std::io::Write;

fn main() -> std::io::Result<()> {
    let client = edgeslot_sdk::Client::from_env()?;
    let mut input = client.subscriber("filter/clean")?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("readings.txt")?;
    println!("ready logger");
    let mut buf = [0u8; 16];
    loop {
        input.recv(&mut buf);
        let seq = u64::from_le_bytes(buf[..8].try_into().unwrap());
        let v = f64::from_le_bytes(buf[8..].try_into().unwrap());
        writeln!(file, "{seq} {v:.2}")?;
        file.flush()?;
    }
}
