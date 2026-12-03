//! Command-line configuration (manifest `args`).
//!
//! ```text
//! --broker <host:port>        required; must be listed under needs.connect
//! --client-id <id>            default: edgeslot-<plugin name>
//! --username <u>              optional; --password-file <path> (relative to
//!                             the work dir) holds the password
//! --keepalive <s>             default 30
//! --map <local>=<remote>      repeatable: forward local topic to MQTT topic
//! --json <local>=<fields>     payload as JSON, fields `name:type,...`
//!                             (u8..u64, i8..i64, f32, f64; `_` skips);
//!                             without it the raw record is sent
//! --mem-records <n>           memory queue before spilling, default 1000
//! --spool-dir <dir>           default `spool` (in the work dir)
//! --spool-max-kb <n>          disk spool limit, default 16384
//! --window <n>                unacked messages in flight, default 32
//! ```

use std::path::PathBuf;

use crate::format::{self, Field};

#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub local: String,
    pub remote: String,
    /// JSON layout; None = raw bytes.
    pub json: Option<Vec<Field>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub broker: String,
    pub client_id: String,
    pub username: Option<String>,
    pub password_file: Option<PathBuf>,
    pub keepalive_s: u16,
    pub routes: Vec<Route>,
    pub mem_records: usize,
    pub spool_dir: PathBuf,
    pub spool_max_bytes: u64,
    pub window: usize,
}

impl Config {
    pub fn parse(args: &[String], plugin_name: &str) -> Result<Self, String> {
        let mut c = Config {
            broker: String::new(),
            client_id: format!("edgeslot-{plugin_name}"),
            username: None,
            password_file: None,
            keepalive_s: 30,
            routes: Vec::new(),
            mem_records: 1000,
            spool_dir: "spool".into(),
            spool_max_bytes: 16384 * 1024,
            window: 32,
        };
        let mut json = Vec::new();
        let mut it = args.iter();
        while let Some(flag) = it.next() {
            let v = it.next().ok_or(format!("{flag} needs a value"))?.clone();
            let num = |v: &str| {
                v.parse::<u64>()
                    .map_err(|_| format!("{flag}: not a number"))
            };
            let pair = |v: &str| {
                v.split_once('=')
                    .map(|(a, b)| (a.to_string(), b.to_string()))
                    .filter(|(a, b)| !a.is_empty() && !b.is_empty())
                    .ok_or(format!("{flag} {v}: expected <local>=<value>"))
            };
            match flag.as_str() {
                "--broker" => c.broker = v,
                "--client-id" => c.client_id = v,
                "--username" => c.username = Some(v),
                "--password-file" => c.password_file = Some(v.into()),
                "--keepalive" => {
                    c.keepalive_s = num(&v)?.try_into().map_err(|_| "--keepalive too large")?
                }
                "--map" => {
                    let (local, remote) = pair(&v)?;
                    if remote.contains(['+', '#']) {
                        return Err(format!("--map {v}: wildcards are not allowed"));
                    }
                    c.routes.push(Route {
                        local,
                        remote,
                        json: None,
                    });
                }
                "--json" => {
                    let (local, spec) = pair(&v)?;
                    json.push((local, format::parse_fields(&spec)?));
                }
                "--mem-records" => c.mem_records = num(&v)? as usize,
                "--spool-dir" => c.spool_dir = v.into(),
                "--spool-max-kb" => c.spool_max_bytes = num(&v)? * 1024,
                "--window" => c.window = (num(&v)? as usize).clamp(1, 1000),
                other => return Err(format!("unknown argument {other}")),
            }
        }
        if c.broker.is_empty() {
            return Err("--broker is required".into());
        }
        if c.routes.is_empty() {
            return Err("at least one --map is required".into());
        }
        if c.password_file.is_some() && c.username.is_none() {
            return Err("--password-file needs --username".into());
        }
        for (local, fields) in json {
            let r = c
                .routes
                .iter_mut()
                .find(|r| r.local == local)
                .ok_or(format!("--json {local}: topic has no --map"))?;
            r.json = Some(fields);
        }
        Ok(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_routes() {
        let c = Config::parse(
            &args("--broker b:1883 --map a=site/a --map b=site/b --json b=x:u8"),
            "br",
        )
        .unwrap();
        assert_eq!(c.client_id, "edgeslot-br");
        assert_eq!(c.routes.len(), 2);
        assert!(c.routes[0].json.is_none());
        assert_eq!(c.routes[1].json.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn rejects_bad_input() {
        for a in [
            "--map a=b",
            "--broker b:1",
            "--broker b:1 --map a=x/#",
            "--broker b:1 --map a=b --json c=x:u8",
            "--broker b:1 --map a=b --password-file p",
            "--broker b:1 --map =b",
        ] {
            assert!(Config::parse(&args(a), "x").is_err(), "{a}");
        }
    }
}
