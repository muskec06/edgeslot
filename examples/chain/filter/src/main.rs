//! Filter: drops physically impossible readings (outside -40..=125 °C) and
//! republishes the rest on `filter/clean`.

fn main() -> std::io::Result<()> {
    let client = edgeslot_sdk::Client::from_env()?;
    let mut input = client.subscriber("sensor/raw")?;
    let mut out = client.publisher("filter/clean")?;
    println!("ready filter");
    let mut buf = [0u8; 16];
    loop {
        input.recv(&mut buf);
        let v = f64::from_le_bytes(buf[8..].try_into().unwrap());
        if (-40.0..=125.0).contains(&v) {
            out.send(&buf)?;
        }
    }
}
