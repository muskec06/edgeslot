//! Minimal example plugin: prints the SDK version and exits.

fn main() {
    println!("hello-plugin (sdk {})", edgeslot_sdk::version());
}
