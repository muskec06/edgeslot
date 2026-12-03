//! Command-line configuration (manifest `args`).
//!
//! ```text
//! --rtu <serial-path> | --tcp <host:port>
//! --unit <id>            (default 1)
//! --poll-ms <ms>         (default 1000)
//! --timeout-ms <ms>      (default 500)
//! --retries <n>          (default 2)
//! --topic <name>         (default modbus/values; stats on <name>/stats)
//! --point <name>:<holding|input>:<addr>:<u16|i16|u32|i32|f32>[:<scale>]   (repeatable)
//! ```

use std::time::Duration;

use crate::frame::{READ_HOLDING, READ_INPUT};

#[derive(Debug, Clone, PartialEq)]
pub enum Link {
    Rtu(String),
    Tcp(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    U16,
    I16,
    U32,
    I32,
    F32,
}

impl Kind {
    pub fn registers(self) -> u16 {
        match self {
            Kind::U16 | Kind::I16 => 1,
            _ => 2,
        }
    }

    /// Value of big-endian registers (high word first for 32-bit types).
    pub fn decode(self, regs: &[u16]) -> f64 {
        let w32 = || (u32::from(regs[0]) << 16) | u32::from(regs[1]);
        match self {
            Kind::U16 => f64::from(regs[0]),
            Kind::I16 => f64::from(regs[0] as i16),
            Kind::U32 => f64::from(w32()),
            Kind::I32 => f64::from(w32() as i32),
            Kind::F32 => f64::from(f32::from_bits(w32())),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Point {
    pub name: String,
    pub function: u8,
    pub addr: u16,
    pub kind: Kind,
    pub scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub link: Link,
    pub unit: u8,
    pub poll: Duration,
    pub timeout: Duration,
    pub retries: u32,
    pub topic: String,
    pub points: Vec<Point>,
}

fn point(spec: &str) -> Result<Point, String> {
    let f: Vec<&str> = spec.split(':').collect();
    if !(4..=5).contains(&f.len()) {
        return Err(format!(
            "--point {spec}: expected name:table:addr:type[:scale]"
        ));
    }
    let function = match f[1] {
        "holding" => READ_HOLDING,
        "input" => READ_INPUT,
        t => return Err(format!("--point {spec}: unknown table {t}")),
    };
    let kind = match f[3] {
        "u16" => Kind::U16,
        "i16" => Kind::I16,
        "u32" => Kind::U32,
        "i32" => Kind::I32,
        "f32" => Kind::F32,
        t => return Err(format!("--point {spec}: unknown type {t}")),
    };
    Ok(Point {
        name: f[0].to_string(),
        function,
        addr: f[2]
            .parse()
            .map_err(|_| format!("--point {spec}: bad address"))?,
        kind,
        scale: match f.get(4) {
            Some(s) => s
                .parse()
                .map_err(|_| format!("--point {spec}: bad scale"))?,
            None => 1.0,
        },
    })
}

impl Config {
    pub fn parse(args: &[String]) -> Result<Self, String> {
        let mut link = None;
        let mut cfg = Config {
            link: Link::Tcp(String::new()),
            unit: 1,
            poll: Duration::from_millis(1000),
            timeout: Duration::from_millis(500),
            retries: 2,
            topic: "modbus/values".into(),
            points: Vec::new(),
        };
        let mut it = args.iter();
        while let Some(flag) = it.next() {
            let mut val = || it.next().cloned().ok_or(format!("{flag} needs a value"));
            let num = |v: String| {
                v.parse::<u64>()
                    .map_err(|_| format!("{flag}: not a number"))
            };
            match flag.as_str() {
                "--rtu" => link = Some(Link::Rtu(val()?)),
                "--tcp" => link = Some(Link::Tcp(val()?)),
                "--unit" => cfg.unit = num(val()?)?.try_into().map_err(|_| "--unit: 0..=255")?,
                "--poll-ms" => cfg.poll = Duration::from_millis(num(val()?)?),
                "--timeout-ms" => cfg.timeout = Duration::from_millis(num(val()?)?),
                "--retries" => cfg.retries = num(val()?)? as u32,
                "--topic" => cfg.topic = val()?,
                "--point" => cfg.points.push(point(&val()?)?),
                other => return Err(format!("unknown argument {other}")),
            }
        }
        cfg.link = link.ok_or("one of --rtu or --tcp is required")?;
        if cfg.points.is_empty() {
            return Err("at least one --point is required".into());
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_points_and_defaults() {
        let c = Config::parse(&args(
            "--tcp 127.0.0.1:502 --unit 3 --point volt:input:0:u16:0.1 --point e:holding:10:f32",
        ))
        .unwrap();
        assert_eq!(c.link, Link::Tcp("127.0.0.1:502".into()));
        assert_eq!(c.unit, 3);
        assert_eq!(c.points[0].scale, 0.1);
        assert_eq!(c.points[1].kind, Kind::F32);
        assert_eq!(c.points[1].function, READ_HOLDING);
        assert_eq!(c.retries, 2);
    }

    #[test]
    fn rejects_bad_input() {
        assert!(Config::parse(&args("--point a:input:0:u16")).is_err());
        assert!(Config::parse(&args("--tcp x")).is_err());
        assert!(Config::parse(&args("--tcp x --point a:coil:0:u16")).is_err());
        assert!(Config::parse(&args("--tcp x --unit 300 --point a:input:0:u16")).is_err());
    }

    #[test]
    fn decodes_types() {
        assert_eq!(Kind::I16.decode(&[0xFFFF]), -1.0);
        assert_eq!(Kind::U32.decode(&[1, 2]), 65538.0);
        assert_eq!(Kind::F32.decode(&[0x4020, 0]), 2.5);
    }
}
