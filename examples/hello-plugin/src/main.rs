//! Minimal example plugin: connects to the runtime, says hello and exits.
//! With `--idle` it stays connected and sleeps (used to measure footprint).

fn main() {
    let idle = std::env::args().any(|a| a == "--idle");
    let client = match edgeslot_sdk::Client::from_env() {
        Ok(c) => {
            println!("ready {} (sdk {})", c.name(), edgeslot_sdk::version());
            Some(c)
        }
        Err(e) => {
            println!("hello-plugin (sdk {}): {e}", edgeslot_sdk::version());
            None
        }
    };
    if idle {
        let _keep = client;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(3600));
        }
    }
}
