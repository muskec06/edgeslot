//! `edgeslot import-compose <file>` (faz-10/03): one package per service of
//! a docker-compose file, through [`crate::import::import`]. Mapped:
//! `image`, `command`, `entrypoint`, `environment`, `ports` (container
//! side), `volumes` (named ones become work folders, a bound file becomes
//! the service's `--config`), `depends_on` (`after`). Everything else is
//! reported as a note. Services share the host network: a service name
//! used as a host name (`http://broker:1883`) does not resolve, the note
//! says to use 127.0.0.1.

use std::fs;
use std::path::{Path, PathBuf};

use edgeslotd::sign::Signer;
use serde_json::Value;

use crate::import::{import, Imported, Options};

/// What one service maps to.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Service {
    /// Plugin name (the service name, lower case, `_` as `-`).
    pub name: String,
    pub image: String,
    /// `entrypoint` and `command`: they replace the image's, as in Docker.
    pub entrypoint: Option<Vec<String>>,
    pub command: Option<Vec<String>>,
    pub env: Vec<(String, String)>,
    pub after: Vec<String>,
    pub volumes: Vec<String>,
    pub ports: Vec<u16>,
    /// Bound files and folders of the compose folder (`./x:/path[:ro]`),
    /// for the container path: (local path, target, read-only) (faz-14/03).
    pub binds: Vec<(PathBuf, String, bool)>,
    /// `devices` that are serial ports: (host device, path in the plugin).
    pub serial: Vec<(String, String)>,
    /// A bound file: (local file, path in the image).
    pub config: Option<(PathBuf, String)>,
    /// The port of its `healthcheck` test, as `ready_port`.
    pub ready_port: Option<u16>,
    /// `user`: the container's user (container path only, faz-16/03).
    pub user: Option<String>,
    /// `mem_limit` / `deploy.resources.limits.memory`, bytes (faz-16/04).
    pub memory: Option<u64>,
    /// `cpus` / `deploy.resources.limits.cpus`.
    pub cpus: Option<f64>,
    /// Names other services may use for it: the service name and its
    /// `container_name` / `hostname`.
    pub aliases: Vec<String>,
    pub notes: Vec<String>,
}

/// Keys that need no note (handled, or meaningless here).
const QUIET: [&str; 3] = ["restart", "container_name", "hostname"];

/// Reads the compose file at `path` (bound files are relative to its folder).
pub fn read(path: &Path) -> Result<Vec<Service>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v = crate::yaml::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let dir = path.parent().unwrap_or(Path::new("."));
    services(&v, dir)
}

/// The services of a parsed compose document.
pub fn services(v: &Value, dir: &Path) -> Result<Vec<Service>, String> {
    let list = v["services"]
        .as_object()
        .ok_or("no `services` in the compose file")?;
    let vars = Vars::load(dir)?;
    // Top-level `secrets` / `configs` (faz-17/03): their files, by name.
    let mut shared: Vec<(&str, Value)> = Vec::new();
    for kind in ["secrets", "configs"] {
        shared.push((kind, vars.expand_value(&v[kind], &mut Vec::new())?));
    }
    let mut out = Vec::new();
    for (key, s) in list {
        let mut sv = Service {
            name: plugin_name(key),
            ..Service::default()
        };
        let err = |m: String| format!("service {key}: {m}");
        // `${VAR}` in the service's values (faz-17/02, D-135).
        let mut unset = Vec::new();
        let s = &vars.expand_value(s, &mut unset).map_err(err)?;
        for n in unset {
            sv.notes.push(format!(
                "${{{n}}} is not set: empty (set it in .env or the environment)"
            ));
        }
        sv.image = match (s["image"].as_str(), s.get("build")) {
            (Some(i), _) => i.to_string(),
            (None, Some(_)) => return Err(err("only `build`, no `image`: build it first".into())),
            (None, None) => return Err(err("no `image`".into())),
        };
        sv.command = words(&s["command"]).map_err(err)?;
        sv.entrypoint = words(&s["entrypoint"]).map_err(err)?;
        // `env_file` first, `environment` over it (as Compose).
        sv.env = env_files(&s["env_file"], dir, &vars, &mut sv.notes).map_err(err)?;
        for (k, v) in environment(&s["environment"]).map_err(err)? {
            sv.env.retain(|(x, _)| *x != k);
            sv.env.push((k, v));
        }
        let lim = &s["deploy"]["resources"]["limits"];
        if let Some(m) = scalar(&s["mem_limit"]).or_else(|| scalar(&lim["memory"])) {
            sv.memory = Some(bytes(&m).map_err(err)?);
        }
        if let Some(c) = scalar(&s["cpus"]).or_else(|| scalar(&lim["cpus"])) {
            let n: f64 = c
                .parse()
                .ok()
                .filter(|n: &f64| *n > 0.0)
                .ok_or_else(|| err(format!("cpus: {c}")))?;
            if n > 1.0 {
                sv.notes.push(format!(
                    "cpus {c}: one core at most on the native path (cpu_percent = 100)"
                ));
            }
            sv.cpus = Some(n);
        }
        for k in ["reservations", "devices"] {
            if !s["deploy"]["resources"][k].is_null() {
                sv.notes
                    .push(format!("`deploy.resources.{k}` is not mapped"));
            }
        }
        match &s["user"] {
            Value::Null => {}
            u => {
                let u = u
                    .as_str()
                    .map(str::to_string)
                    .or_else(|| u.as_i64().map(|n| n.to_string()))
                    .ok_or_else(|| err("user: uid[:gid] or a name".into()))?;
                sv.notes.push(format!(
                    "user {u}: the runtime runs the plugin as its own user (applied on the container path)"
                ));
                sv.user = Some(u);
            }
        }
        sv.aliases.push(key.clone());
        for k in ["container_name", "hostname"] {
            if let Some(a) = s[k].as_str().filter(|a| !sv.aliases.iter().any(|x| x == a)) {
                sv.aliases.push(a.to_string());
            }
        }
        if !s["healthcheck"].is_null() {
            sv.ready_port = health_port(&s["healthcheck"]);
            if sv.ready_port.is_none() && s["healthcheck"]["disable"].as_str() != Some("true") {
                sv.notes.push(
                    "healthcheck names no port: ready once its port opens (or it started)".into(),
                );
            }
        }
        sv.after = match &s["depends_on"] {
            Value::Null => Vec::new(),
            Value::Array(a) => a
                .iter()
                .map(|x| {
                    x.as_str()
                        .map(plugin_name)
                        .ok_or("depends_on: a list of names")
                })
                .collect::<Result<_, _>>()
                .map_err(|e| err(e.into()))?,
            Value::Object(m) => m.keys().map(|k| plugin_name(k)).collect(),
            _ => return Err(err("depends_on: a list or a mapping".into())),
        };
        for p in s["ports"].as_array().into_iter().flatten() {
            let (published, port) = port(p).map_err(err)?;
            if let Some(h) = published.filter(|h| *h != port) {
                sv.notes.push(format!(
                    "port {h}:{port}: no port mapping (host network); the program listens on {port}"
                ));
            }
            if !sv.ports.contains(&port) {
                sv.ports.push(port);
            }
        }
        for vol in s["volumes"].as_array().into_iter().flatten() {
            volume(vol, dir, &mut sv).map_err(err)?;
        }
        for (kind, top) in &shared {
            for e in s[*kind].as_array().into_iter().flatten() {
                shared_file(kind, e, top, dir, &mut sv).map_err(err)?;
            }
        }
        for dev in s["devices"].as_array().into_iter().flatten() {
            device(dev, &mut sv).map_err(err)?;
        }
        for (k, _) in s.as_object().into_iter().flatten() {
            let handled = [
                "devices",
                "image",
                "build",
                "command",
                "entrypoint",
                "environment",
                "depends_on",
                "ports",
                "volumes",
                "healthcheck",
                "env_file",
                "user",
                "mem_limit",
                "cpus",
                "secrets",
                "configs",
            ];
            // `deploy`: only its resource limits are read.
            let deploy_limits_only = k == "deploy"
                && s["deploy"]
                    .as_object()
                    .is_some_and(|m| m.keys().all(|x| x == "resources"));
            if !handled.contains(&k.as_str()) && !QUIET.contains(&k.as_str()) && !deploy_limits_only
            {
                sv.notes.push(format!("`{k}` is not mapped"));
            }
        }
        for (_, val) in &sv.env {
            for other in list.keys() {
                if val.contains(&format!("//{other}:")) || val.contains(&format!("//{other}/")) {
                    sv.notes.push(format!(
                        "{val}: services share the host network; use 127.0.0.1 for {other} \
                         (or import with --mounts: service names resolve there)"
                    ));
                }
            }
        }
        out.push(sv);
    }
    Ok(out)
}

/// Imports every service into `<out_dir>/<name>.slot`; `base` carries the
/// options common to all (signing arch, `--mounts`). The first service that
/// cannot be imported is the error; see [`import_each`].
pub fn import_all(
    path: &Path,
    out_dir: &Path,
    signer: &Signer,
    base: &Options,
) -> Result<Vec<(Service, Imported)>, String> {
    import_each(path, out_dir, signer, base)?
        .into_iter()
        .map(|(sv, r)| r.map(|r| (sv, r)))
        .collect()
}

/// One service of [`import_each`]: its package or why there is none.
pub type Each = (Service, Result<Imported, String>);

/// [`import_all`], but one service that cannot be imported does not stop
/// the others (faz-12/04): each service with its package or its error.
pub fn import_each(
    path: &Path,
    out_dir: &Path,
    signer: &Signer,
    base: &Options,
) -> Result<Vec<Each>, String> {
    let mut list = read(path)?;
    fs::create_dir_all(out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    let mut hosts: Vec<String> = Vec::new();
    for a in list.iter().flat_map(|s| s.aliases.iter().chain([&s.name])) {
        if !hosts.contains(a) {
            hosts.push(a.clone());
        }
    }
    if base.mounts {
        // The names resolve in every plugin: the 127.0.0.1 notes are moot.
        for sv in &mut list {
            sv.notes.retain(|n| !n.contains("use 127.0.0.1 for"));
        }
    }
    let mut out = Vec::new();
    for sv in list {
        let mut o = base.clone();
        o.name = Some(sv.name.clone());
        o.entrypoint = sv.entrypoint.clone();
        o.cmd = sv.command.clone();
        o.env = sv.env.clone();
        o.after = sv.after.clone();
        o.volumes = sv.volumes.clone();
        o.ports = sv.ports.clone();
        o.serial = sv.serial.clone();
        o.binds = sv.binds.clone();
        o.user = sv.user.clone();
        o.memory = sv.memory;
        o.cpus = sv.cpus;
        o.config = sv.config.clone().map(|(f, at)| (f, Some(at)));
        // Ready: the healthcheck's port, else the first published one; an
        // image port nobody publishes may never open (telegraf's 8094).
        o.ready_port = sv.ready_port.or(sv.ports.first().copied());
        o.no_image_ready_port = true;
        o.script_paths = true;
        o.hosts = hosts.clone();
        let slot = out_dir.join(format!("{}.slot", sv.name));
        // `base.container`: only the services that do not convert run in
        // the container engine (faz-13/02).
        o.container = Vec::new();
        let mut r = import(&sv.image, &slot, signer, &o);
        let mut sv = sv;
        if let Err(e) = &r {
            if e.contains("an interpreted image") && !base.container.is_empty() {
                sv.notes.push(format!(
                    "an interpreted image: run by the container engine through container-run ({})",
                    e.split(':').next().unwrap_or("")
                ));
                o.container = base.container.clone();
                r = import(&sv.image, &slot, signer, &o);
                // The bound files travel whole on this path (D-125): the
                // native path's notes about them do not apply.
                if r.is_ok() {
                    sv.notes
                        .retain(|n| !n.contains("(applied on the container path)"));
                }
                if r.is_ok() && !sv.binds.is_empty() {
                    sv.notes.retain(|n| {
                        !n.contains("carried as the config")
                            && !n.contains("bound folder is not carried")
                            && !n.contains("one bound file per service")
                    });
                }
            }
        }
        let r = r.map_err(|e| {
            let hint = if e.contains("script, not a program") {
                "; in the compose file, name the program with `entrypoint: [<program>, <args>]` (Docker runs it the same way), or give --container <container-run>"
            } else {
                ""
            };
            format!("service {}: {e}{hint}", sv.name)
        });
        out.push((sv, r));
    }
    Ok(out)
}

/// The port a `healthcheck` test probes: `host:port` on this machine
/// (`http://localhost:8086/health`, `127.0.0.1:1883`) or `nc -z <host> <port>`.
fn health_port(h: &Value) -> Option<u16> {
    let test = match &h["test"] {
        Value::String(s) => s.clone(),
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(" "),
        _ => return None,
    };
    for host in ["localhost:", "127.0.0.1:", "0.0.0.0:", "[::1]:"] {
        if let Some(i) = test.find(host) {
            let digits: String = test[i + host.len()..]
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let Ok(p) = digits.parse() {
                return Some(p);
            }
        }
    }
    let w: Vec<&str> = test.split_whitespace().collect();
    w.windows(3)
        .find(|x| x[0].starts_with('-') && x[0].contains('z'))
        .and_then(|x| x[2].parse().ok())
}

fn plugin_name(s: &str) -> String {
    s.to_ascii_lowercase().replace(['_', '.'], "-")
}

/// A command or entrypoint: a list, or a string split like a shell does
/// on spaces and quotes (no variables).
fn words(v: &Value) -> Result<Option<Vec<String>>, String> {
    match v {
        Value::Null => Ok(None),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                x.as_str()
                    .map(String::from)
                    .ok_or_else(|| "a list of strings".to_string())
            })
            .collect::<Result<_, _>>()
            .map(Some),
        Value::String(s) => {
            let (mut out, mut cur, mut quote, mut any) = (Vec::new(), String::new(), None, false);
            for c in s.chars() {
                match (quote, c) {
                    (None, '\'' | '"') => {
                        quote = Some(c);
                        any = true;
                    }
                    (Some(q), c) if c == q => quote = None,
                    (None, c) if c.is_whitespace() => {
                        if any {
                            out.push(std::mem::take(&mut cur));
                            any = false;
                        }
                    }
                    (_, c) => {
                        cur.push(c);
                        any = true;
                    }
                }
            }
            if quote.is_some() {
                return Err(format!("{s}: unterminated quote"));
            }
            if any {
                out.push(cur);
            }
            Ok(Some(out))
        }
        _ => Err("a string or a list".into()),
    }
}

/// A string or number value as text.
fn scalar(v: &Value) -> Option<String> {
    v.as_str()
        .map(str::to_string)
        .or_else(|| v.as_f64().map(|n| n.to_string()))
}

/// Compose sizes: `256m`, `1g`, `512mb`, `1.5G`, `1024k`, plain bytes.
fn bytes(v: &str) -> Result<u64, String> {
    let t = v.trim().to_ascii_lowercase();
    let t = t.strip_suffix('b').unwrap_or(&t);
    let (num, mul) = match t.chars().last() {
        Some('k') => (&t[..t.len() - 1], 1u64 << 10),
        Some('m') => (&t[..t.len() - 1], 1 << 20),
        Some('g') => (&t[..t.len() - 1], 1 << 30),
        _ => (t, 1),
    };
    let n: f64 = num
        .trim()
        .parse()
        .ok()
        .filter(|n: &f64| *n > 0.0)
        .ok_or(format!("memory {v}: a size such as 256m or 1g"))?;
    Ok((n * mul as f64) as u64)
}

/// The variables of `env_file` (a path, a list of paths, or of
/// `{path, required}`), relative to the compose folder: `KEY=value` lines,
/// `#` comments and blank lines skipped, one pair of quotes taken off.
/// A bare `KEY` (taken from the host by Compose) is left out with a note.
fn env_files(
    v: &Value,
    dir: &Path,
    vars: &Vars,
    notes: &mut Vec<String>,
) -> Result<Vec<(String, String)>, String> {
    let entries: Vec<(&str, bool)> = match v {
        Value::Null => return Ok(Vec::new()),
        Value::Array(a) => a
            .iter()
            .map(|x| match x {
                Value::Object(m) => m
                    .get("path")
                    .and_then(Value::as_str)
                    .map(|p| {
                        (
                            p,
                            m.get("required").and_then(Value::as_str) != Some("false"),
                        )
                    })
                    .ok_or("env_file: path"),
                _ => x.as_str().map(|p| (p, true)).ok_or("env_file: paths"),
            })
            .collect::<Result<_, _>>()?,
        _ => vec![(v.as_str().ok_or("env_file: a path or a list")?, true)],
    };
    let mut out: Vec<(String, String)> = Vec::new();
    for (p, required) in entries {
        let f = dir.join(p);
        let text = match fs::read_to_string(&f) {
            Ok(t) => t,
            Err(_) if !required => continue,
            Err(e) => return Err(format!("env_file {}: {e}", f.display())),
        };
        for (k, val, literal) in env_lines(&text, &format!("env_file {p}"), notes) {
            let val = if literal {
                val
            } else {
                let mut unset = Vec::new();
                let v = vars.expand(&val, &mut unset)?;
                for n in unset {
                    notes.push(format!("env_file {p}: ${{{n}}} is not set: empty"));
                }
                v
            };
            out.retain(|(x, _)| *x != k);
            out.push((k, val));
        }
    }
    Ok(out)
}

/// `KEY=value` lines of an env file: `#` comments and blank lines skipped,
/// `export ` taken off, one pair of quotes taken off. (key, value, single
/// quoted: no `${VAR}` expansion, as Compose.) A bare `KEY` is a note.
fn env_lines(text: &str, what: &str, notes: &mut Vec<String>) -> Vec<(String, String, bool)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((k, val)) = line.split_once('=') else {
            notes.push(format!(
                "{what}: {line} has no value here (Compose takes it from the host)"
            ));
            continue;
        };
        let val = val.trim();
        let single = val.len() >= 2 && val.starts_with('\'') && val.ends_with('\'');
        let val = ['"', '\'']
            .iter()
            .find_map(|q| val.strip_prefix(*q).and_then(|x| x.strip_suffix(*q)))
            .unwrap_or(val);
        out.push((k.trim().to_string(), val.to_string(), single));
    }
    out
}

/// Compose variables (faz-17/02, D-135): the compose folder's `.env`,
/// under the process environment (which wins).
pub struct Vars(std::collections::BTreeMap<String, String>);

impl Vars {
    pub fn load(dir: &Path) -> Result<Vars, String> {
        let mut m = std::collections::BTreeMap::new();
        if let Ok(text) = fs::read_to_string(dir.join(".env")) {
            for (k, v, _) in env_lines(&text, ".env", &mut Vec::new()) {
                m.insert(k, v);
            }
        }
        for (k, v) in std::env::vars() {
            m.insert(k, v);
        }
        Ok(Vars(m))
    }

    /// `text` with `$$`, `$NAME`, `${NAME}`, `${NAME:-x}`, `${NAME-x}`,
    /// `${NAME:+x}`, `${NAME+x}`, `${NAME:?msg}`, `${NAME?msg}` expanded;
    /// the names used but not set go to `unset` (they are empty).
    pub fn expand(&self, text: &str, unset: &mut Vec<String>) -> Result<String, String> {
        let b = text.as_bytes();
        let mut out = String::new();
        let mut i = 0;
        let name_end = |from: usize| {
            let mut j = from;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
                j += 1;
            }
            j
        };
        while i < b.len() {
            if b[i] != b'$' {
                let c = text[i..].chars().next().unwrap_or_default();
                out.push(c);
                i += c.len_utf8();
                continue;
            }
            match b.get(i + 1) {
                Some(b'$') => {
                    out.push('$');
                    i += 2;
                }
                Some(b'{') => {
                    // The matching brace: defaults may hold `${...}`.
                    let (mut depth, mut j) = (1, i + 2);
                    while j < b.len() && depth > 0 {
                        match b[j] {
                            b'{' => depth += 1,
                            b'}' => depth -= 1,
                            _ => {}
                        }
                        j += 1;
                    }
                    if depth != 0 {
                        return Err(format!("{text}: unclosed ${{"));
                    }
                    let inner = &text[i + 2..j - 1];
                    let n = name_end(i + 2) - (i + 2);
                    let (name, rest) = inner.split_at(n);
                    if name.is_empty() || name.as_bytes()[0].is_ascii_digit() {
                        return Err(format!("{text}: bad variable ${{{inner}}}"));
                    }
                    let val = self.0.get(name);
                    let (op, arg) = [":-", ":+", ":?", "-", "+", "?"]
                        .iter()
                        .find_map(|op| rest.strip_prefix(op).map(|a| (*op, a)))
                        .unwrap_or(("", rest));
                    if op.is_empty() && !rest.is_empty() {
                        return Err(format!("{text}: bad variable ${{{inner}}}"));
                    }
                    let set = val.is_some();
                    let full = val.is_some_and(|v| !v.is_empty());
                    let got = match op {
                        ":-" if !full => self.expand(arg, unset)?,
                        "-" if !set => self.expand(arg, unset)?,
                        ":+" => {
                            if full {
                                self.expand(arg, unset)?
                            } else {
                                String::new()
                            }
                        }
                        "+" => {
                            if set {
                                self.expand(arg, unset)?
                            } else {
                                String::new()
                            }
                        }
                        ":?" if !full => {
                            return Err(format!(
                                "{name}: {}",
                                if arg.is_empty() { "required" } else { arg }
                            ))
                        }
                        "?" if !set => {
                            return Err(format!(
                                "{name}: {}",
                                if arg.is_empty() { "required" } else { arg }
                            ))
                        }
                        _ => {
                            if !set && op.is_empty() && !unset.iter().any(|u| u == name) {
                                unset.push(name.to_string());
                            }
                            val.cloned().unwrap_or_default()
                        }
                    };
                    out += &got;
                    i = j;
                }
                Some(c) if c.is_ascii_alphabetic() || *c == b'_' => {
                    let j = name_end(i + 1);
                    let name = &text[i + 1..j];
                    match self.0.get(name) {
                        Some(v) => out += v,
                        None => {
                            if !unset.iter().any(|u| u == name) {
                                unset.push(name.to_string());
                            }
                        }
                    }
                    i = j;
                }
                _ => {
                    out.push('$');
                    i += 1;
                }
            }
        }
        Ok(out)
    }

    /// Every string in `v` expanded (keys as written).
    fn expand_value(&self, v: &Value, unset: &mut Vec<String>) -> Result<Value, String> {
        Ok(match v {
            Value::String(s) => Value::String(self.expand(s, unset)?),
            Value::Array(a) => Value::Array(
                a.iter()
                    .map(|x| self.expand_value(x, unset))
                    .collect::<Result<_, _>>()?,
            ),
            Value::Object(m) => Value::Object(
                m.iter()
                    .map(|(k, x)| Ok((k.clone(), self.expand_value(x, unset)?)))
                    .collect::<Result<_, String>>()?,
            ),
            other => other.clone(),
        })
    }
}

fn environment(v: &Value) -> Result<Vec<(String, String)>, String> {
    match v {
        Value::Null => Ok(Vec::new()),
        Value::Array(a) => a
            .iter()
            .map(|x| {
                let s = x.as_str().ok_or("environment: strings")?;
                Ok(match s.split_once('=') {
                    Some((k, v)) => (k.to_string(), v.to_string()),
                    None => (s.to_string(), String::new()),
                })
            })
            .collect(),
        Value::Object(m) => Ok(m
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string()))
            .collect()),
        _ => Err("environment: a list or a mapping".into()),
    }
}

/// (published, container) of a `ports` entry.
fn port(v: &Value) -> Result<(Option<u16>, u16), String> {
    let num = |s: &str| s.parse::<u16>().map_err(|_| format!("ports: {s}"));
    if let Some(m) = v.as_object() {
        let t = m
            .get("target")
            .and_then(Value::as_str)
            .ok_or("ports: target")?;
        let p = m
            .get("published")
            .and_then(Value::as_str)
            .map(num)
            .transpose()?;
        return Ok((p, num(t)?));
    }
    let s = v.as_str().ok_or("ports: strings")?;
    let s = s.split('/').next().unwrap_or(s);
    let parts: Vec<&str> = s.split(':').collect();
    let container = parts.last().copied().unwrap_or(s);
    if container.contains('-') {
        return Err(format!("ports: {s}: ranges are not supported"));
    }
    let published = (parts.len() > 1)
        .then(|| num(parts[parts.len() - 2]))
        .transpose()?;
    Ok((published, num(container)?))
}

/// One `devices` entry: a serial port becomes `serial` with `at`, the path
/// the program opens, as Docker passes it (faz-13/04, D-122); any other
/// device gets a note.
fn device(v: &Value, sv: &mut Service) -> Result<(), String> {
    let (host, target) = match v {
        Value::String(s) => {
            let parts: Vec<&str> = s.split(':').collect();
            match parts.as_slice() {
                [h] => (h.to_string(), h.to_string()),
                [h, t] | [h, t, _] => (h.to_string(), t.to_string()),
                _ => return Err(format!("devices: {s}")),
            }
        }
        Value::Object(m) => {
            let h = m
                .get("source")
                .and_then(Value::as_str)
                .ok_or("devices: source")?;
            let t = m.get("target").and_then(Value::as_str).unwrap_or(h);
            (h.to_string(), t.to_string())
        }
        _ => return Err("devices: a string or a mapping".into()),
    };
    let name = host.rsplit('/').next().unwrap_or_default();
    // A pty (`/dev/pts/N`, e.g. socat's virtual port) is one too.
    let serial = ["/dev/serial/", "/dev/pts/"]
        .iter()
        .any(|p| host.starts_with(p))
        || name.starts_with("tty");
    if !serial {
        sv.notes.push(format!(
            "device {host}: only serial ports are mapped; declare it in [needs] (i2c, gpio)"
        ));
    } else if !edgeslotd::manifest::serial_at_ok(&target) {
        sv.notes.push(format!(
            "device {host}:{target}: not a path the plugin's /dev can hold"
        ));
    } else if sv.serial.iter().any(|(_, t)| *t == target) {
        return Err(format!("devices: {target} twice"));
    } else {
        sv.serial.push((host, target));
    }
    Ok(())
}

/// A service's `secrets` / `configs` entry (`- name` or `{source, target}`)
/// whose top-level definition is a `file`: that file, read-only at
/// `/run/secrets/<name>` (secrets; a relative target goes there too) or
/// `/<name>` (configs), as a bound file (faz-17/03, D-136).
fn shared_file(
    kind: &str,
    e: &Value,
    top: &Value,
    dir: &Path,
    sv: &mut Service,
) -> Result<(), String> {
    let (name, target) = match e {
        Value::String(n) => (n.as_str(), None),
        Value::Object(m) => {
            let n = m
                .get("source")
                .and_then(Value::as_str)
                .ok_or(format!("{kind}: source"))?;
            for k in ["uid", "gid", "mode"] {
                if m.contains_key(k) {
                    sv.notes.push(format!("{kind} {n}: `{k}` is not mapped"));
                }
            }
            (n, m.get("target").and_then(Value::as_str))
        }
        _ => return Err(format!("{kind}: a name or a mapping")),
    };
    let def = &top[name];
    let Some(file) = def["file"].as_str() else {
        let what = if def.is_null() {
            "not defined at the top level"
        } else if !def["external"].is_null() {
            "external (kept by the engine)"
        } else if !def["environment"].is_null() {
            "from the environment"
        } else {
            "not a file"
        };
        sv.notes.push(format!("{kind} {name}: {what}: not carried"));
        return Ok(());
    };
    let target = match (kind, target) {
        (_, Some(t)) if t.starts_with('/') => t.to_string(),
        ("secrets", t) => format!("/run/secrets/{}", t.unwrap_or(name)),
        (_, t) => format!("/{}", t.unwrap_or(name)),
    };
    let src = if file.starts_with(['.', '/', '~']) {
        file.to_string()
    } else {
        format!("./{file}")
    };
    volume(&Value::String(format!("{src}:{target}:ro")), dir, sv)
}

fn volume(v: &Value, dir: &Path, sv: &mut Service) -> Result<(), String> {
    let (source, target, ro) = match v {
        Value::String(s) => {
            let parts: Vec<&str> = s.split(':').collect();
            match parts.as_slice() {
                [t] => (None, t.to_string(), false),
                [src, t] => (Some(src.to_string()), t.to_string(), false),
                [src, t, m] => (
                    Some(src.to_string()),
                    t.to_string(),
                    m.split(',').any(|x| x == "ro"),
                ),
                _ => return Err(format!("volumes: {s}")),
            }
        }
        Value::Object(m) => (
            m.get("source").and_then(Value::as_str).map(String::from),
            m.get("target")
                .and_then(Value::as_str)
                .ok_or("volumes: target")?
                .to_string(),
            m.get("read_only").and_then(Value::as_str) == Some("true"),
        ),
        _ => return Err("volumes: a string or a mapping".into()),
    };
    // A path of the compose folder: carried whole on the container path
    // (a missing one is an empty folder, as Docker makes it).
    if let Some(src) = source.as_deref().filter(|s| s.starts_with('.')) {
        sv.binds.push((dir.join(src), target.clone(), ro));
    }
    match source {
        Some(src) if src.starts_with(['.', '/', '~']) => {
            let local = dir.join(&src);
            if local.is_file() && sv.config.is_none() {
                sv.config = Some((local, target));
            } else if local.is_file() {
                sv.notes.push(format!(
                    "{src}:{target}: one bound file per service is carried (the config); add it to the image"
                ));
            } else if let (Some(f), None) = (single_file(&local), &sv.config) {
                // A config folder with one file (mosquitto/config): that
                // file is the config, at its place under the target.
                let name = f.file_name().unwrap_or_default().to_string_lossy();
                sv.notes.push(format!(
                    "{src}:{target}: a bound folder with one file: {name} is carried as the config"
                ));
                sv.config = Some((
                    f.clone(),
                    format!("{}/{name}", target.trim_end_matches('/')),
                ));
            } else {
                sv.notes.push(format!(
                    "{src}:{target}: a bound folder is not carried; give its files with --config or put them in the image"
                ));
            }
        }
        // A named or anonymous volume: a folder in the work folder.
        _ => {
            if !sv.volumes.contains(&target) {
                sv.volumes.push(target);
            }
        }
    }
    Ok(())
}

/// The only entry of a folder, when it is a regular file.
fn single_file(dir: &Path) -> Option<PathBuf> {
    let mut it = fs::read_dir(dir).ok()?.flatten();
    let f = it.next()?.path();
    (it.next().is_none() && f.is_file()).then_some(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_file_comes_before_environment_and_user_is_kept() {
        let d = std::env::temp_dir().join(format!("es-envfile-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("app.env"),
            "# comment\n\nA=1\nexport B=\"two words\"\nC='3'\nHOSTONLY\nA=4\n",
        )
        .unwrap();
        let y = "services:\n  app:\n    image: x\n    user: \"1000:1000\"\n    env_file:\n      - app.env\n      - path: missing.env\n        required: false\n    environment:\n      C: over\n";
        let sv = &services(&crate::yaml::parse(y).unwrap(), &d).unwrap()[0];
        let env: Vec<(&str, &str)> = sv
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        assert_eq!(env, [("B", "two words"), ("A", "4"), ("C", "over")]);
        assert_eq!(sv.user.as_deref(), Some("1000:1000"));
        assert!(
            sv.notes.iter().any(|n| n.contains("HOSTONLY")),
            "{:?}",
            sv.notes
        );
        assert!(
            sv.notes.iter().any(|n| n.contains("user 1000:1000")),
            "{:?}",
            sv.notes
        );
        assert!(
            !sv.notes.iter().any(|n| n.contains("not mapped")),
            "{:?}",
            sv.notes
        );
        // A required file that is missing is an error naming it.
        let y = "services:\n  app:\n    image: x\n    env_file: gone.env\n";
        let e = services(&crate::yaml::parse(y).unwrap(), &d).unwrap_err();
        assert!(e.contains("gone.env"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn memory_and_cpu_limits_in_both_spellings() {
        let y = "services:\n  a:\n    image: x\n    mem_limit: 256m\n    cpus: 0.5\n  b:\n    image: x\n    deploy:\n      resources:\n        limits:\n          memory: 1.5G\n          cpus: '2'\n        reservations:\n          memory: 64m\n";
        let svs = services(&crate::yaml::parse(y).unwrap(), Path::new(".")).unwrap();
        let a = svs.iter().find(|s| s.name == "a").unwrap();
        let b = svs.iter().find(|s| s.name == "b").unwrap();
        assert_eq!((a.memory, a.cpus), (Some(256 << 20), Some(0.5)));
        assert_eq!((b.memory, b.cpus), (Some(3 << 29), Some(2.0)));
        assert!(
            !a.notes.iter().any(|n| n.contains("not mapped")),
            "{:?}",
            a.notes
        );
        assert!(
            b.notes.iter().any(|n| n.contains("one core at most")),
            "{:?}",
            b.notes
        );
        assert!(
            b.notes.iter().any(|n| n.contains("reservations")),
            "{:?}",
            b.notes
        );
        assert!(
            !b.notes.iter().any(|n| n.contains("`deploy`")),
            "{:?}",
            b.notes
        );
        assert_eq!(bytes("1024"), Ok(1024));
        assert_eq!(bytes("512mb"), Ok(512 << 20));
        assert!(bytes("lots").is_err());
    }

    #[test]
    fn variables_come_from_dot_env_under_the_environment() {
        let d = std::env::temp_dir().join(format!("es-vars-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join(".env"),
            "ES_T_TAG=2.0\nES_T_PORT=1883\nES_T_OVER=from-file\nES_T_EMPTY=\n",
        )
        .unwrap();
        std::env::set_var("ES_T_OVER", "from-process");
        fs::write(d.join("a.env"), "A=${ES_T_TAG}\nB='${ES_T_TAG}'\n").unwrap();
        let y = "services:\n  mq:\n    image: eclipse-mosquitto:${ES_T_TAG}\n    ports: [\"${ES_T_PORT}:1883\"]\n    env_file: a.env\n    environment:\n      O: $ES_T_OVER\n      D: ${ES_T_NONE:-dflt}\n      E: ${ES_T_EMPTY-kept}\n      F: ${ES_T_EMPTY:-${ES_T_TAG}}\n      G: ${ES_T_TAG:+yes}${ES_T_NONE:+no}\n      M: $$HOME\n      U: ${ES_T_UNSET}\n";
        let sv = &services(&crate::yaml::parse(y).unwrap(), &d).unwrap()[0];
        assert_eq!(sv.image, "eclipse-mosquitto:2.0");
        assert_eq!(sv.ports, [1883]);
        let env: std::collections::BTreeMap<&str, &str> = sv
            .env
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        assert_eq!(env["A"], "2.0");
        assert_eq!(env["B"], "${ES_T_TAG}");
        assert_eq!(env["O"], "from-process");
        assert_eq!(env["D"], "dflt");
        assert_eq!(env["E"], "");
        assert_eq!(env["F"], "2.0");
        assert_eq!(env["G"], "yes");
        assert_eq!(env["M"], "$HOME");
        assert_eq!(env["U"], "");
        assert!(
            sv.notes
                .iter()
                .any(|n| n.contains("${ES_T_UNSET} is not set")),
            "{:?}",
            sv.notes
        );
        // `:?` stops the import with its message.
        let y = "services:\n  a:\n    image: x:${ES_T_NONE:?give a tag}\n";
        let e = services(&crate::yaml::parse(y).unwrap(), &d).unwrap_err();
        assert!(e.contains("ES_T_NONE: give a tag"), "{e}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn file_secrets_and_configs_are_bound_read_only() {
        let d = std::env::temp_dir().join(format!("es-secrets-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("db_pw.txt"), "pw").unwrap();
        fs::write(d.join("app.yml"), "a: 1").unwrap();
        let y = "services:\n  db:\n    image: x\n    secrets:\n      - db_pw\n      - source: db_pw\n        target: other\n        mode: 0400\n      - api_key\n      - ext\n    configs:\n      - source: app\n        target: /etc/app/app.yml\n      - app\nsecrets:\n  db_pw:\n    file: ./db_pw.txt\n  api_key:\n    environment: API_KEY\n  ext:\n    external: true\nconfigs:\n  app:\n    file: app.yml\n";
        let sv = &services(&crate::yaml::parse(y).unwrap(), &d).unwrap()[0];
        let binds: Vec<(&str, bool)> = sv
            .binds
            .iter()
            .map(|(_, t, ro)| (t.as_str(), *ro))
            .collect();
        assert_eq!(
            binds,
            [
                ("/run/secrets/db_pw", true),
                ("/run/secrets/other", true),
                ("/etc/app/app.yml", true),
                ("/app", true)
            ]
        );
        assert_eq!(sv.binds[0].0, d.join("./db_pw.txt"));
        assert_eq!(sv.binds[2].0, d.join("./app.yml"));
        // The native path carries one file, as for bound files.
        assert_eq!(
            sv.config,
            Some((d.join("./db_pw.txt"), "/run/secrets/db_pw".into()))
        );
        for want in [
            "api_key: from the environment",
            "ext: external",
            "`mode` is not mapped",
        ] {
            assert!(
                sv.notes.iter().any(|n| n.contains(want)),
                "{want}: {:?}",
                sv.notes
            );
        }
        assert!(
            !sv.notes.iter().any(|n| n.contains("`secrets`")),
            "{:?}",
            sv.notes
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn serial_devices_map_to_serial_at() {
        let y = "services:\n  modbus:\n    image: x\n    devices:\n      - /dev/ttyUSB0:/dev/ttyACM0\n      - /dev/serial/by-id/usb-a\n      - /dev/pts/3:/dev/ttyS9\n      - /dev/i2c-1\n      - source: /dev/ttyS1\n        target: /dev/null\n";
        let v = crate::yaml::parse(y).unwrap();
        let sv = &services(&v, Path::new(".")).unwrap()[0];
        assert_eq!(
            sv.serial,
            [
                ("/dev/ttyUSB0".to_string(), "/dev/ttyACM0".to_string()),
                (
                    "/dev/serial/by-id/usb-a".to_string(),
                    "/dev/serial/by-id/usb-a".to_string()
                ),
                ("/dev/pts/3".to_string(), "/dev/ttyS9".to_string()),
            ]
        );
        assert!(
            sv.notes.iter().any(|n| n.contains("/dev/i2c-1")),
            "{:?}",
            sv.notes
        );
        assert!(
            sv.notes.iter().any(|n| n.contains("/dev/null")),
            "{:?}",
            sv.notes
        );
        assert!(!sv.notes.iter().any(|n| n.contains("`devices`")));
        let y = "services:\n  a:\n    image: x\n    volumes:\n      - ./data:/data\n      - ./c.conf:/etc/c.conf:ro\n      - /run/udev:/run/udev\n      - named:/v\n      - type: bind\n        source: ./b\n        target: /b\n        read_only: true\n";
        let sv = &services(&crate::yaml::parse(y).unwrap(), Path::new("/c")).unwrap()[0];
        assert_eq!(
            sv.binds,
            [
                (PathBuf::from("/c/./data"), "/data".to_string(), false),
                (
                    PathBuf::from("/c/./c.conf"),
                    "/etc/c.conf".to_string(),
                    true
                ),
                (PathBuf::from("/c/./b"), "/b".to_string(), true),
            ]
        );
        let twice = "services:\n  m:\n    image: x\n    devices: [/dev/ttyUSB0, /dev/ttyUSB1:/dev/ttyUSB0]\n";
        assert!(services(&crate::yaml::parse(twice).unwrap(), Path::new(".")).is_err());
    }

    #[test]
    fn services_map_to_import_options() {
        let d = std::env::temp_dir().join(format!("edgeslot-compose-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("telegraf.conf"), "x").unwrap();
        let src = r#"
services:
  mqtt_broker:
    image: eclipse-mosquitto:2
    command: mosquitto -p "1883"
    ports: ["1884:1883"]
    restart: always
    hostname: broker
    healthcheck:
      test: ["CMD-SHELL", "nc -z 127.0.0.1 1883 || exit 1"]
      interval: 5s
  telegraf:
    image: telegraf:1.32
    depends_on: [mqtt_broker]
    environment:
      BROKER: tcp://mqtt_broker:1883
    volumes:
      - ./telegraf.conf:/etc/telegraf/telegraf.conf:ro
      - data:/var/lib/telegraf
      - ./missing-dir:/srv
    networks: [edge]
    healthcheck:
      test: ["CMD", "telegraf", "--test"]
"#;
        let v = crate::yaml::parse(src).unwrap();
        let s = services(&v, &d).unwrap();
        let (b, t) = (&s[0], &s[1]);
        assert_eq!(b.name, "mqtt-broker");
        assert_eq!(
            b.command,
            Some(vec!["mosquitto".into(), "-p".into(), "1883".into()])
        );
        assert_eq!(b.ports, [1883]);
        assert!(
            b.notes.iter().any(|n| n.contains("1884:1883")),
            "{:?}",
            b.notes
        );
        assert!(
            !b.notes.iter().any(|n| n.contains("restart")),
            "{:?}",
            b.notes
        );
        assert_eq!(t.after, ["mqtt-broker"]);
        assert_eq!(
            t.config,
            Some((
                d.join("./telegraf.conf"),
                "/etc/telegraf/telegraf.conf".into()
            ))
        );
        assert_eq!(t.volumes, ["/var/lib/telegraf"]);
        for want in [
            "bound folder",
            "`networks` is not mapped",
            "use 127.0.0.1 for mqtt_broker",
        ] {
            assert!(
                t.notes.iter().any(|n| n.contains(want)),
                "{want}: {:?}",
                t.notes
            );
        }
        assert_eq!(b.aliases, ["mqtt_broker", "broker"]);
        assert_eq!(b.ready_port, Some(1883));
        assert_eq!(t.ready_port, None);
        assert!(
            t.notes
                .iter()
                .any(|n| n.contains("healthcheck names no port")),
            "{:?}",
            t.notes
        );
        let v = crate::yaml::parse("services:\n  a:\n    build: .\n").unwrap();
        assert!(services(&v, &d).unwrap_err().contains("build it first"));
        let _ = fs::remove_dir_all(&d);
    }
}
