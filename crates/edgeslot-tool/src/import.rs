//! `edgeslot import`: a container image (a registry reference or a
//! `docker save` file) to a signed `.slot` package, for images whose
//! program is a static, musl or glibc (>= 2.33) ELF (D-080, docs/DOCKER.md).
//!
//! The image's layers are applied in order (whiteouts included) with the
//! system `tar` (D-076). The command line is followed past `tini` and
//! entrypoint shell scripts to the program. A static program becomes the
//! package's executable; a musl program is run by the image's own musl
//! loader with its libraries bundled under `arch/<arch>/` (unpacked only
//! on that architecture) (`${SLOT_DIR}`
//! and `${ARCH}` in args, D-075). The image config becomes a slot.toml:
//! args, `[env]`, `net = "open"` for exposed ports.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use edgeslotd::package;
use edgeslotd::sign::Signer;
use serde_json::Value;

use crate::oci::{Client, Reference};

const INDEX_TYPES: [&str; 2] = [
    "application/vnd.oci.image.index.v1+json",
    "application/vnd.docker.distribution.manifest.list.v2+json",
];
const DEFAULT_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const LIB_DIRS: [&str; 14] = [
    "/lib",
    "/usr/lib",
    "/usr/local/lib",
    "/lib64",
    "/usr/lib64",
    // Debian/Ubuntu multiarch folders (glibc images).
    "/lib/x86_64-linux-gnu",
    "/usr/lib/x86_64-linux-gnu",
    "/lib/aarch64-linux-gnu",
    "/usr/lib/aarch64-linux-gnu",
    "/lib/arm-linux-gnueabihf",
    "/usr/lib/arm-linux-gnueabihf",
    "/lib/i386-linux-gnu",
    "/usr/lib/i386-linux-gnu",
    "/usr/local/lib64",
];

/// Libraries a glibc program opens at run time (dlopen) for host and user
/// lookups and DNS: bundled when the image has them (faz-6/05).
const GLIBC_RUNTIME_LIBS: [&str; 4] = [
    "libnss_files.so.2",
    "libnss_dns.so.2",
    "libresolv.so.2",
    "libgcc_s.so.1",
];

/// The oldest glibc whose loader takes `--argv0`: 2.33.
const GLIBC_ARGV0_MINOR: u32 = 33;

#[derive(Clone, Default)]
pub struct Options {
    pub name: Option<String>,
    pub version: Option<String>,
    /// Architectures to take from a multi-architecture image (empty: all
    /// that Edgeslot runs on).
    pub arches: Vec<String>,
    /// The program inside the image, when the command line does not lead
    /// to it (e.g. an entrypoint script without arguments).
    pub exec: Option<String>,
    /// Replaces the image's arguments.
    pub args: Option<Vec<String>>,
    /// Extra paths the program reads or writes (needs.read / needs.write),
    /// e.g. /sys for an exporter.
    pub read: Vec<String>,
    pub write: Vec<String>,
    /// `net` for the manifest; default `open` when the image exposes ports.
    pub net: Option<String>,
    /// container-run binaries (one per architecture): package the image as
    /// a container run by the engine instead of converting it (D-081).
    pub container: Vec<PathBuf>,
    /// The engine's API socket for `container`; default podman's.
    pub engine_socket: Option<String>,
    /// More libraries (file names, e.g. `libgconv.so`) to bundle with a
    /// dynamic program: ones it opens at run time, which no scan finds.
    pub libs: Vec<String>,
    /// One package per architecture (`<out stem>-<arch>.slot`) instead of
    /// one carrying all: a device downloads only its own (faz-6/02b).
    pub split: bool,
    /// A command of the image run once before the first start (`[init]`),
    /// what its entrypoint did for an empty data folder (faz-7/05c).
    pub init: Option<Vec<String>>,
    /// Folders the program was built to use (/etc/<prog>, /var/log/<prog>,
    /// /run, ...) become `[[mount]]`s instead of rewritten paths; the
    /// plugin then needs a root runtime (faz-8/02).
    pub mounts: bool,
    /// The operator's config (local file, path the program reads it from
    /// in the image) in place of the image's (faz-9/05). Without a path:
    /// the one config the arguments carry, else the program's default.
    pub config: Option<(PathBuf, Option<String>)>,
    /// Plugins this one waits for (`after`, faz-10/02).
    pub after: Vec<String>,
    /// Environment set over the image's (compose `environment`, faz-10/03).
    pub env: Vec<(String, String)>,
    /// Folders treated like the image's volumes (compose named volumes).
    pub volumes: Vec<String>,
    /// TCP ports treated like the image's exposed ones (compose `ports`).
    pub ports: Vec<u16>,
    /// Replace the image's Entrypoint / Cmd (compose `entrypoint`,
    /// `command`), before the program is looked for.
    pub entrypoint: Option<Vec<String>>,
    pub cmd: Option<Vec<String>>,
    /// Names that resolve to 127.0.0.1 in the plugin (compose service
    /// names): with `mounts`, a package `/etc/hosts` mounted at its path.
    pub hosts: Vec<String>,
    /// The port that says the program is ready, in place of the image's
    /// first TCP port (compose `healthcheck`).
    pub ready_port: Option<u16>,
    /// Do not fall back to the image's first TCP port for `ready_port`
    /// (compose: only a healthcheck or a published port says ready;
    /// faz-12/02).
    pub no_image_ready_port: bool,
    /// Apply the dropped entrypoint script's defaults that are paths in a
    /// volume (`INFLUXD_BOLT_PATH=/var/lib/influxdb2/influxd.bolt`), as
    /// the script would have (import-compose; faz-13/03, D-121).
    pub script_paths: bool,
    /// Serial ports the program opens itself, as Docker passes them:
    /// (host device, path in the plugin's /dev) — compose `devices`
    /// (faz-13/04, D-122). The runtime sets no baud rate.
    pub serial: Vec<(String, String)>,
    /// Local files and folders the container sees at a path (compose
    /// `./x:/path[:ro]`): carried in the package, copied into the work
    /// folder at the first start and bound from there (container path
    /// only; faz-14/03, D-125).
    pub binds: Vec<(PathBuf, String, bool)>,
    /// The container's user (compose `user`, `uid[:gid]` or a name):
    /// container path only, the runtime runs a native plugin as its own
    /// user (faz-16/03).
    pub user: Option<String>,
    /// Memory limit in bytes (compose `mem_limit`,
    /// `deploy.resources.limits.memory`): native `[limits] memory_mb`,
    /// container `HostConfig.Memory` (faz-16/04).
    pub memory: Option<u64>,
    /// CPUs (compose `cpus`, `deploy.resources.limits.cpus`): native
    /// `[limits] cpu_percent` (one core at most), container NanoCpus.
    pub cpus: Option<f64>,
}

/// The native `[limits]` table for `o.memory` / `o.cpus`.
fn limits_section(o: &Options) -> String {
    let mut t = String::new();
    if let Some(b) = o.memory {
        t += &format!("memory_mb = {}\n", b.div_ceil(1024 * 1024).max(1));
    }
    if let Some(c) = o.cpus {
        let pct = (c * 100.0).round().clamp(1.0, 100.0) as u32;
        t += &format!("cpu_percent = {pct}\n");
    }
    if t.is_empty() {
        t
    } else {
        format!("\n# compose resource limits (cgroup v2)\n[limits]\n{t}")
    }
}

/// One architecture of the image, unpacked.
pub struct Image {
    pub arch: String,
    pub root: PathBuf,
    pub config: Value,
}

#[derive(Debug, PartialEq)]
pub enum Kind {
    Static,
    Musl(String),
    Glibc(String),
    Script(String),
    Other,
}

pub struct Imported {
    pub name: String,
    pub version: String,
    pub arches: Vec<String>,
    pub kind: String,
    pub manifest: String,
    pub notes: Vec<String>,
    /// The files written: `out`, or one per architecture with `split`.
    pub files: Vec<PathBuf>,
    /// Programs on the image's PATH that look like first-start setup
    /// (`initdb`): what `--try` names for an empty data folder.
    pub init_candidates: Vec<String>,
    /// Defaults the dropped entrypoint script gives variables the program
    /// reads (faz-11/04), not set by the image or `--env`: what `--try`
    /// suggests as `--env` when the trial fails.
    pub script_env: Vec<(String, String)>,
}

/// Programs on the image's PATH named like a first-start command, not an
/// init system (tini, dumb-init).
fn init_candidates(img: &Image) -> Vec<String> {
    const INIT_SYSTEMS: [&str; 6] = [
        "init",
        "tini",
        "dumb-init",
        "docker-init",
        "s6-init",
        "runit-init",
    ];
    let path = env_of(img)
        .get("PATH")
        .cloned()
        .unwrap_or_else(|| "/usr/local/bin:/usr/bin:/bin".into());
    let mut out = BTreeSet::new();
    for dir in path.split(':').filter(|d| d.starts_with('/')) {
        let Ok(rd) = fs::read_dir(img.root.join(dir.trim_start_matches('/'))) else {
            continue;
        };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.contains("init") && !INIT_SYSTEMS.contains(&n.as_str()) && !n.ends_with(".sh") {
                out.insert(n);
            }
        }
    }
    out.into_iter().collect()
}

/// `out` with the architecture before the extension: meter.slot ->
/// meter-armv7.slot.
pub fn split_path(out: &Path, arch: &str) -> PathBuf {
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.with_file_name(format!("{stem}-{arch}.slot"))
}

/// Packs `pkg` with `bins`, as one package or (`split`) one per
/// architecture; per-architecture data (`arch/<arch>/`) goes only into its
/// own package. Returns the architectures and the files written.
fn pack_out(
    pkg: &Path,
    bins: &[PathBuf],
    out: &Path,
    signer: &Signer,
    split: bool,
    work: &Path,
) -> Result<(Vec<String>, Vec<PathBuf>), String> {
    if !split {
        let p = package::pack(pkg, bins, out, Some(signer))?;
        return Ok((p.arches, vec![out.to_path_buf()]));
    }
    let hold = work.join("split-hold");
    fs::create_dir_all(&hold).map_err(err(&hold))?;
    let (mut arches, mut files) = (Vec::new(), Vec::new());
    for b in bins {
        let head = fs::read(b).map_err(err(b))?;
        let arch = package::detect_arch(&head).map_err(|e| format!("{}: {e}", b.display()))?;
        let others: Vec<String> = fs::read_dir(pkg.join("arch"))
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .filter(|n| n != arch)
                    .collect()
            })
            .unwrap_or_default();
        for n in &others {
            fs::rename(pkg.join("arch").join(n), hold.join(n)).map_err(err(&hold))?;
        }
        let file = split_path(out, arch);
        let r = package::pack(pkg, std::slice::from_ref(b), &file, Some(signer));
        for n in &others {
            fs::rename(hold.join(n), pkg.join("arch").join(n)).map_err(err(&hold))?;
        }
        r?;
        arches.push(arch.to_string());
        files.push(file);
    }
    Ok((arches, files))
}

/// Copies the folder `from` (files and folders; a package holds no links)
/// to `to`; a missing `from` is an empty folder.
fn copy_local(from: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(err(to))?;
    let Ok(rd) = fs::read_dir(from) else {
        return Ok(());
    };
    for e in rd {
        let e = e.map_err(err(from))?;
        let (src, dst) = (e.path(), to.join(e.file_name()));
        let ty = e.file_type().map_err(err(&src))?;
        if ty.is_dir() {
            copy_local(&src, &dst)?;
        } else if ty.is_file() {
            fs::copy(&src, &dst).map_err(err(&src))?;
        }
    }
    Ok(())
}

fn err<E: std::fmt::Display>(p: &Path) -> impl Fn(E) -> String + '_ {
    move |e| format!("{}: {e}", p.display())
}

fn run(cmd: &mut Command) -> Result<String, String> {
    let out = cmd
        .output()
        .map_err(|e| format!("{:?}: {e}", cmd.get_program()))?;
    if !out.status.success() {
        return Err(format!(
            "{:?} failed: {}",
            cmd.get_program(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Edgeslot's name for an OCI platform.
pub fn arch_name(arch: &str, variant: Option<&str>) -> Option<&'static str> {
    match (arch, variant.unwrap_or("")) {
        ("amd64", _) => Some("x86_64"),
        ("arm64", _) => Some("aarch64"),
        // armv6 code runs on armv7; taken only when there is no v7 build.
        ("arm", "v7") | ("arm", "") | ("arm", "v6") => Some("armv7"),
        ("386", _) => Some("i686"),
        _ => None,
    }
}

/// `nats:2` and `library/nats` mean Docker Hub, as with docker.
fn registry_ref(s: &str) -> String {
    if s.contains("://") {
        return s.to_string();
    }
    let first = s.split('/').next().unwrap_or("");
    let has_host =
        s.contains('/') && (first.contains('.') || first.contains(':') || first == "localhost");
    if has_host {
        return s.replacen("docker.io/", "registry-1.docker.io/", 1);
    }
    if s.contains('/') {
        format!("registry-1.docker.io/{s}")
    } else {
        format!("registry-1.docker.io/library/{s}")
    }
}

// ---------------------------------------------------------------- layers

fn layer_flag(path: &Path) -> Result<&'static str, String> {
    let mut head = [0u8; 4];
    let n = std::io::Read::read(&mut fs::File::open(path).map_err(err(path))?, &mut head)
        .map_err(err(path))?;
    match &head[..n] {
        [0x1f, 0x8b, ..] => Ok("-z"),
        [0x28, 0xb5, 0x2f, 0xfd] => {
            Err("zstd-compressed layers are not supported; use `docker save`".into())
        }
        _ => Ok(""),
    }
}

fn tar(flag: &str, op: &str) -> Command {
    let mut c = Command::new("tar");
    c.arg(format!("-{op}{}f", flag.trim_start_matches('-')));
    c
}

/// Applies one layer onto `root`: opaque directories are emptied first,
/// then the layer is unpacked and its whiteouts remove what they name.
fn apply_layer(root: &Path, layer: &Path) -> Result<(), String> {
    let flag = layer_flag(layer)?;
    let list = run(tar(flag, "t").arg(layer))?;
    let mut whiteouts = Vec::new();
    for name in list.lines() {
        let name = name.trim_start_matches("./");
        let (dir, base) = name.rsplit_once('/').unwrap_or(("", name));
        if base == ".wh..wh..opq" {
            let d = root.join(dir);
            if let Ok(rd) = fs::read_dir(&d) {
                for e in rd.flatten() {
                    let p = e.path();
                    let _ = if p.is_dir() && !p.is_symlink() {
                        fs::remove_dir_all(&p)
                    } else {
                        fs::remove_file(&p)
                    };
                }
            }
            whiteouts.push(root.join(name));
        } else if let Some(t) = base.strip_prefix(".wh.") {
            whiteouts.push(root.join(name));
            let target = root.join(dir).join(t);
            let _ = if target.is_dir() && !target.is_symlink() {
                fs::remove_dir_all(&target)
            } else {
                fs::remove_file(&target)
            };
        }
    }
    run(tar(flag, "x").arg(layer).arg("-C").arg(root).args([
        "--no-same-owner",
        "--exclude=dev/*",
        "--exclude=./dev/*",
    ]))?;
    for w in whiteouts {
        let _ = fs::remove_file(w);
    }
    Ok(())
}

fn image_from_layers(
    work: &Path,
    arch_hint: Option<&str>,
    config: Value,
    layers: &[PathBuf],
) -> Result<Image, String> {
    let arch = arch_name(
        config["architecture"].as_str().unwrap_or(""),
        config["variant"].as_str(),
    )
    .or(arch_hint.and_then(|a| package::ARCHES.iter().copied().find(|x| *x == a)))
    .ok_or_else(|| {
        format!(
            "image architecture {}{} is not one Edgeslot runs on",
            config["architecture"].as_str().unwrap_or("?"),
            config["variant"]
                .as_str()
                .map(|v| format!("/{v}"))
                .unwrap_or_default()
        )
    })?;
    let root = work.join(format!("rootfs-{arch}"));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).map_err(err(&root))?;
    for l in layers {
        apply_layer(&root, l)?;
    }
    Ok(Image {
        arch: arch.to_string(),
        root,
        config,
    })
}

// ---------------------------------------------------------------- sources

fn read_json(p: &Path) -> Result<Value, String> {
    let b = fs::read(p).map_err(err(p))?;
    serde_json::from_slice(&b).map_err(err(p))
}

fn blob_path(dir: &Path, digest: &str) -> Result<PathBuf, String> {
    let hex = digest
        .strip_prefix("sha256:")
        .ok_or("digest is not sha256")?;
    if hex.len() != 64 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("bad digest {digest}"));
    }
    Ok(dir.join("blobs/sha256").join(hex))
}

fn wanted(arch: Option<&str>, want: &[String]) -> bool {
    arch.is_some_and(|a| want.is_empty() || want.iter().any(|w| w == a))
}

/// A `docker save` file: the classic layout (manifest.json) or the OCI
/// layout (index.json) that newer Docker writes.
fn from_save(file: &Path, work: &Path, want: &[String]) -> Result<Vec<Image>, String> {
    let outer = work.join("save");
    fs::create_dir_all(&outer).map_err(err(&outer))?;
    run(tar("", "x")
        .arg(file)
        .arg("-C")
        .arg(&outer)
        .arg("--no-same-owner"))?;
    let mut images = Vec::new();
    if outer.join("index.json").is_file() {
        let mut stack = vec![read_json(&outer.join("index.json"))?];
        while let Some(idx) = stack.pop() {
            for m in idx["manifests"].as_array().into_iter().flatten() {
                let mt = m["mediaType"].as_str().unwrap_or("");
                let p = blob_path(&outer, m["digest"].as_str().unwrap_or(""))?;
                if INDEX_TYPES.contains(&mt) {
                    stack.push(read_json(&p)?);
                    continue;
                }
                let plat = &m["platform"];
                if plat.is_object()
                    && !wanted(
                        arch_name(
                            plat["architecture"].as_str().unwrap_or(""),
                            plat["variant"].as_str(),
                        ),
                        want,
                    )
                {
                    continue;
                }
                let man = read_json(&p)?;
                let config = read_json(&blob_path(
                    &outer,
                    man["config"]["digest"].as_str().unwrap_or(""),
                )?)?;
                let layers = man["layers"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|l| blob_path(&outer, l["digest"].as_str().unwrap_or("")))
                    .collect::<Result<Vec<_>, _>>()?;
                let a = arch_name(
                    config["architecture"].as_str().unwrap_or(""),
                    config["variant"].as_str(),
                );
                if !wanted(a, want) || images.iter().any(|i: &Image| Some(i.arch.as_str()) == a) {
                    continue;
                }
                images.push(image_from_layers(work, None, config, &layers)?);
            }
        }
    } else {
        let man = read_json(&outer.join("manifest.json"))?;
        let first = man.get(0).ok_or("manifest.json lists no image")?;
        let config = read_json(&outer.join(first["Config"].as_str().unwrap_or("")))?;
        let layers: Vec<PathBuf> = first["Layers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| l.as_str())
            .filter(|l| !l.split('/').any(|c| c == ".."))
            .map(|l| outer.join(l))
            .collect();
        images.push(image_from_layers(work, None, config, &layers)?);
    }
    if images.is_empty() {
        return Err("the file holds no image for the architectures asked for".into());
    }
    Ok(images)
}

/// The folder of downloaded blobs and manifests kept by digest across
/// imports (`EDGESLOT_BLOB_CACHE`, faz-14/04, D-126): a second import of
/// the same image asks the registry only for its tag.
fn blob_cache() -> Option<PathBuf> {
    std::env::var_os("EDGESLOT_BLOB_CACHE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// The cached copy of `digest` in `cache`, when its content still matches.
fn cache_hit(cache: &Path, digest: &str) -> Option<PathBuf> {
    let hex = digest.strip_prefix("sha256:")?;
    let p = blob_path(cache, digest).ok()?;
    let (sha, _) = crate::fetch::file_sha(&p).ok()?;
    if sha != hex {
        return None;
    }
    // A hit counts as use: pruning removes the least recently used first.
    let _ = fs::File::options()
        .write(true)
        .open(&p)
        .and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Some(p)
}

/// Removes cached blobs and manifests (faz-15/04, D-130), least recently
/// used first: every entry unused for `older_than`, then more until the
/// cache holds at most `max_bytes`. (files removed, bytes freed)
pub fn prune_cache(
    cache: &Path,
    max_bytes: Option<u64>,
    older_than: Option<std::time::Duration>,
) -> Result<(usize, u64), String> {
    let dir = cache.join("blobs/sha256");
    let mut entries = Vec::new();
    let rd = match fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, 0)),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    for e in rd.flatten() {
        let Ok(md) = e.metadata() else { continue };
        if !md.is_file() {
            continue;
        }
        let used = md.modified().unwrap_or(std::time::UNIX_EPOCH);
        entries.push((used, md.len(), e.path()));
    }
    entries.sort();
    let mut total: u64 = entries.iter().map(|(_, n, _)| n).sum();
    let now = std::time::SystemTime::now();
    let (mut files, mut freed) = (0, 0);
    for (used, n, p) in entries {
        let stale = older_than.is_some_and(|d| now.duration_since(used).unwrap_or_default() >= d);
        let over = max_bytes.is_some_and(|m| total > m);
        if !stale && !over {
            continue;
        }
        fs::remove_file(&p).map_err(err(&p))?;
        total -= n;
        files += 1;
        freed += n;
    }
    Ok((files, freed))
}

/// `EDGESLOT_BLOB_CACHE_MAX_MB`: the size the cache is pruned to after
/// each import.
fn auto_prune(cache: &Path) {
    let Some(mb) = std::env::var("EDGESLOT_BLOB_CACHE_MAX_MB")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
    else {
        return;
    };
    match prune_cache(cache, Some(mb * 1024 * 1024), None) {
        Ok((0, _)) => {}
        Ok((n, b)) => eprintln!("import: blob cache pruned: {n} entries, {} KB", b / 1024),
        Err(e) => eprintln!("import: blob cache prune: {e}"),
    }
}

/// Keeps `file` (content `digest`) in `cache`; a failure only costs a
/// download next time.
fn cache_put(cache: &Path, digest: &str, file: &Path) {
    let Ok(p) = blob_path(cache, digest) else {
        return;
    };
    let tmp = p.with_extension("tmp");
    let _ = fs::create_dir_all(p.parent().unwrap_or(cache))
        .and_then(|_| fs::copy(file, &tmp))
        .and_then(|_| fs::rename(&tmp, &p));
}

fn blob_cached(c: &mut Client, cache: Option<&Path>, digest: &str, p: &Path) -> Result<(), String> {
    if let Some(hit) = cache.and_then(|d| cache_hit(d, digest)) {
        fs::copy(&hit, p).map_err(err(p))?;
        return Ok(());
    }
    c.blob_to(digest, p)?;
    if let Some(d) = cache {
        cache_put(d, digest, p);
    }
    Ok(())
}

/// A manifest by digest (immutable), from the cache when it holds it.
fn manifest_cached(c: &mut Client, cache: Option<&Path>, digest: &str) -> Result<Vec<u8>, String> {
    if let Some(hit) = cache.and_then(|d| cache_hit(d, digest)) {
        return fs::read(&hit).map_err(err(&hit));
    }
    let (_, b) = c.manifest_any(digest)?;
    if let Some(d) = cache.filter(|_| {
        digest.strip_prefix("sha256:")
            == Some(&edgeslotd::sha256::hex(&edgeslotd::sha256::digest(&b)))
    }) {
        if let Ok(p) = blob_path(d, digest) {
            let tmp = p.with_extension("tmp");
            let _ = fs::create_dir_all(p.parent().unwrap_or(d))
                .and_then(|_| fs::write(&tmp, &b))
                .and_then(|_| fs::rename(&tmp, &p));
        }
    }
    Ok(b)
}

fn from_registry(r: &str, work: &Path, want: &[String]) -> Result<Vec<Image>, String> {
    let reference = Reference::parse(&registry_ref(r))?;
    let tag = reference.tag.clone();
    let mut c = Client::new(reference);
    let cache = blob_cache();
    let blobs = work.join("blobs/sha256");
    fs::create_dir_all(&blobs).map_err(err(&blobs))?;
    let (kind, body) = c.manifest_any(&tag)?;
    let top: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    let mut manifests: Vec<(Option<&'static str>, Value)> = Vec::new();
    if INDEX_TYPES.contains(&kind.as_str()) || top["manifests"].is_array() {
        let mut entries: Vec<&Value> = top["manifests"].as_array().into_iter().flatten().collect();
        // arm/v7 before arm/v6: the first build per architecture is kept.
        entries.sort_by_key(|m| {
            std::cmp::Reverse(m["platform"]["variant"].as_str().unwrap_or("").to_string())
        });
        for m in entries {
            let p = &m["platform"];
            if p["os"].as_str() != Some("linux") {
                continue;
            }
            let a = arch_name(
                p["architecture"].as_str().unwrap_or(""),
                p["variant"].as_str(),
            );
            if !wanted(a, want) || manifests.iter().any(|(x, _)| *x == a) {
                continue;
            }
            let b = manifest_cached(
                &mut c,
                cache.as_deref(),
                m["digest"].as_str().ok_or("index entry without digest")?,
            )?;
            manifests.push((a, serde_json::from_slice(&b).map_err(|e| e.to_string())?));
        }
    } else {
        manifests.push((None, top));
    }
    let mut images = Vec::new();
    for (hint, man) in manifests {
        let cd = man["config"]["digest"]
            .as_str()
            .ok_or("manifest without config")?;
        let cp = blob_path(work, cd)?;
        blob_cached(&mut c, cache.as_deref(), cd, &cp)?;
        let config = read_json(&cp)?;
        let mut layers = Vec::new();
        for l in man["layers"].as_array().into_iter().flatten() {
            let d = l["digest"].as_str().ok_or("layer without digest")?;
            let p = blob_path(work, d)?;
            if !p.exists() {
                blob_cached(&mut c, cache.as_deref(), d, &p)?;
            }
            layers.push(p);
        }
        let a = arch_name(
            config["architecture"].as_str().unwrap_or(""),
            config["variant"].as_str(),
        )
        .or(hint);
        if !wanted(a, want) {
            continue;
        }
        images.push(image_from_layers(work, a, config, &layers)?);
    }
    if let Some(d) = cache.as_deref() {
        auto_prune(d);
    }
    if images.is_empty() {
        return Err(format!(
            "{r}: no image for {}",
            if want.is_empty() {
                "a supported architecture".into()
            } else {
                want.join(",")
            }
        ));
    }
    Ok(images)
}

pub fn load(src: &str, work: &Path, want: &[String]) -> Result<Vec<Image>, String> {
    if Path::new(src).is_file() {
        from_save(Path::new(src), work, want)
    } else {
        from_registry(src, work, want)
    }
}

// ---------------------------------------------------------------- ELF

/// For a program at `<prefix>/bin/<prog>` (or `sbin`): the folders
/// `<prefix>/lib/<prog>*` and `<prefix>/share/<prog>*` the image has and
/// the program names in its text (its compiled-in install tree).
/// (the program's folder, the trees)
fn install_tree(img: &Image, path: &str, base: &str, text: &[u8]) -> (String, Vec<String>) {
    let Some((dir, _)) = path.rsplit_once('/') else {
        return (String::new(), Vec::new());
    };
    let Some(prefix) = dir
        .strip_suffix("/bin")
        .or_else(|| dir.strip_suffix("/sbin"))
    else {
        return (dir.to_string(), Vec::new());
    };
    let mut trees = Vec::new();
    for top in ["lib", "share"] {
        let parent = format!("{prefix}/{top}");
        let Ok(rd) = fs::read_dir(img.root.join(parent.trim_start_matches('/'))) else {
            continue;
        };
        let mut names: Vec<String> = rd
            .flatten()
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(base))
            .collect();
        names.sort();
        for n in names {
            let t = format!("{parent}/{n}");
            if text.windows(t.len()).any(|w| w == t.as_bytes()) {
                trees.push(t);
            }
        }
    }
    (dir.to_string(), trees)
}

/// Rewrites the ELF interpreter (PT_INTERP) in place: `new` and NUL
/// padding must fit the old segment (the file layout does not change).
pub fn set_interp(d: &mut [u8], new: &str) -> Result<(), String> {
    let e = parse_elf(d).ok_or("not an ELF file")?;
    let (_, off, _, sz) = e
        .phdrs()
        .into_iter()
        .find(|p| p.0 == 3)
        .ok_or("no interpreter")?;
    let (off, sz) = (off as usize, sz as usize);
    if new.len() + 1 > sz || off + sz > d.len() {
        return Err(format!(
            "interpreter {new:?} does not fit the {sz} bytes of the old one"
        ));
    }
    let seg = &mut d[off..off + sz];
    seg.fill(0);
    seg[..new.len()].copy_from_slice(new.as_bytes());
    Ok(())
}

struct Elf<'a> {
    d: &'a [u8],
    wide: bool,
}

impl Elf<'_> {
    fn u(&self, off: usize, n: usize) -> Option<u64> {
        let b = self.d.get(off..off + n)?;
        Some(b.iter().rev().fold(0u64, |a, &x| (a << 8) | x as u64))
    }
    fn word(&self, off: usize) -> Option<u64> {
        self.u(off, if self.wide { 8 } else { 4 })
    }
    /// (type, offset, vaddr, filesz) of each program header.
    fn phdrs(&self) -> Vec<(u32, u64, u64, u64)> {
        let (phoff, phentsize, phnum) = if self.wide {
            (self.u(32, 8), self.u(54, 2), self.u(56, 2))
        } else {
            (self.u(28, 4), self.u(42, 2), self.u(44, 2))
        };
        let (Some(phoff), Some(es), Some(n)) = (phoff, phentsize, phnum) else {
            return Vec::new();
        };
        (0..n)
            .filter_map(|i| {
                let o = (phoff + i * es) as usize;
                let t = self.u(o, 4)? as u32;
                if self.wide {
                    Some((t, self.u(o + 8, 8)?, self.u(o + 16, 8)?, self.u(o + 32, 8)?))
                } else {
                    Some((t, self.u(o + 4, 4)?, self.u(o + 8, 4)?, self.u(o + 16, 4)?))
                }
            })
            .collect()
    }
    fn vaddr_to_off(&self, v: u64) -> Option<u64> {
        self.phdrs()
            .into_iter()
            .find(|&(t, _, va, sz)| t == 1 && v >= va && v < va + sz)
            .map(|(_, off, va, _)| v - va + off)
    }
    fn cstr(&self, off: usize) -> Option<String> {
        let s = self.d.get(off..)?;
        let end = s.iter().position(|&b| b == 0)?;
        Some(String::from_utf8_lossy(&s[..end]).into_owned())
    }
    fn interp(&self) -> Option<String> {
        let (_, off, _, sz) = self.phdrs().into_iter().find(|p| p.0 == 3)?;
        let s = self.d.get(off as usize..(off + sz) as usize)?;
        Some(
            String::from_utf8_lossy(s)
                .trim_end_matches('\0')
                .to_string(),
        )
    }
    fn needed(&self) -> Vec<String> {
        let Some((_, off, _, sz)) = self.phdrs().into_iter().find(|p| p.0 == 2) else {
            return Vec::new();
        };
        let step = if self.wide { 16 } else { 8 };
        let mut entries = Vec::new();
        let mut strtab = None;
        let mut o = off as usize;
        while o + step <= (off + sz) as usize {
            let (Some(tag), Some(val)) = (self.word(o), self.word(o + step / 2)) else {
                break;
            };
            match tag {
                0 => break,
                1 => entries.push(val),
                5 => strtab = Some(val),
                _ => {}
            }
            o += step;
        }
        let Some(base) = strtab.and_then(|v| self.vaddr_to_off(v)) else {
            return Vec::new();
        };
        entries
            .iter()
            .filter_map(|&e| self.cstr((base + e) as usize))
            .collect()
    }
}

fn parse_elf(d: &[u8]) -> Option<Elf<'_>> {
    (d.get(..4) == Some(b"\x7fELF") && d.get(5) == Some(&1)).then(|| Elf { d, wide: d[4] == 2 })
}

pub fn kind(path: &Path) -> Result<Kind, String> {
    let d = fs::read(path).map_err(err(path))?;
    if let Some(rest) = d.strip_prefix(b"#!") {
        let line = rest.split(|&b| b == b'\n').next().unwrap_or(b"");
        return Ok(Kind::Script(
            String::from_utf8_lossy(line).trim().to_string(),
        ));
    }
    let Some(e) = parse_elf(&d) else {
        return Ok(Kind::Other);
    };
    Ok(match e.interp() {
        None => Kind::Static,
        Some(i) if i.contains("ld-musl") => Kind::Musl(i),
        Some(i) => Kind::Glibc(i),
    })
}

// ---------------------------------------------------------------- program

/// The file `p` names inside `root`, following symlinks within the image.
fn inside(root: &Path, p: &str) -> Option<(String, PathBuf)> {
    let mut cur = p.to_string();
    for _ in 0..40 {
        let full = root.join(cur.trim_start_matches('/'));
        match fs::read_link(&full) {
            Ok(t) => {
                let t = t.to_string_lossy().into_owned();
                cur = if t.starts_with('/') {
                    t
                } else {
                    let parent = Path::new(&cur).parent().unwrap_or(Path::new("/"));
                    normalize(&parent.join(t).to_string_lossy())
                };
            }
            Err(_) => return full.is_file().then_some((cur, full)),
        }
    }
    None
}

fn normalize(p: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for c in p.split('/') {
        match c {
            "" | "." => {}
            ".." => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    format!("/{}", out.join("/"))
}

fn find(img: &Image, word: &str) -> Option<(String, PathBuf)> {
    let c = &img.config["config"];
    if word.contains('/') {
        let p = if word.starts_with('/') {
            word.to_string()
        } else {
            normalize(&format!(
                "{}/{word}",
                c["WorkingDir"].as_str().unwrap_or("/")
            ))
        };
        return inside(&img.root, &p);
    }
    let path = env_of(img)
        .get("PATH")
        .cloned()
        .unwrap_or_else(|| DEFAULT_PATH.into());
    path.split(':')
        .filter(|d| !d.is_empty())
        .find_map(|d| inside(&img.root, &format!("{d}/{word}")))
}

fn env_of(img: &Image) -> BTreeMap<String, String> {
    img.config["config"]["Env"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e.as_str()?.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

/// The shell scripts of the image's command line (the entrypoint script
/// the import drops).
fn entry_scripts(img: &Image) -> Vec<String> {
    let c = &img.config["config"];
    [&c["Entrypoint"], &c["Cmd"]]
        .into_iter()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|w| find(img, w))
        .filter(|(_, f)| matches!(kind(f), Ok(Kind::Script(_))))
        .filter_map(|(_, f)| fs::read_to_string(f).ok())
        .collect()
}

/// Variable defaults with a constant value in the shell scripts of the
/// image's command line (the entrypoint script the import drops).
fn entry_script_env(img: &Image) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for text in entry_scripts(img) {
        for (k, v) in script_defaults(&text) {
            if !out.iter().any(|(x, _)| *x == k) {
                out.push((k, v));
            }
        }
    }
    out
}

/// `${NAME:-value}`, `${NAME:=value}` (also without `:`) and table rows
/// `"NAME | value"` in a shell script, when the value is a constant (no
/// `$`, quote, backtick or space) and NAME looks like an environment
/// variable (upper case).
pub fn script_defaults(text: &str) -> Vec<(String, String)> {
    let env_name = |n: &str| {
        n.len() > 1
            && n.starts_with(|c: char| c.is_ascii_uppercase())
            && n.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    };
    let constant = |v: &str| {
        !v.is_empty()
            && !v
                .chars()
                .any(|c| c.is_whitespace() || "$`\"'{}()|;&<>\\".contains(c))
    };
    let mut out: Vec<(String, String)> = Vec::new();
    let mut add = |k: &str, v: &str| {
        if env_name(k) && constant(v) && !out.iter().any(|(x, _)| x == k) {
            out.push((k.to_string(), v.to_string()));
        }
    };
    for line in text.lines() {
        let line = line.trim_start();
        if line.starts_with('#') {
            continue;
        }
        let mut rest = line;
        while let Some(i) = rest.find("${") {
            rest = &rest[i + 2..];
            let Some(end) = rest.find('}') else { break };
            let inner = &rest[..end];
            let name_end = inner
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(inner.len());
            let (name, op) = inner.split_at(name_end);
            let value = op
                .strip_prefix(":-")
                .or_else(|| op.strip_prefix(":="))
                .or_else(|| op.strip_prefix('-'))
                .or_else(|| op.strip_prefix('='));
            if let Some(v) = value {
                add(name, v);
            }
            rest = &rest[end..];
        }
        // A lookup table row: `[key]=" NAME | value"`.
        if let Some(q) = line.find('"') {
            let row = line[q + 1..].trim_end().trim_end_matches('"');
            if let Some((k, v)) = row.split_once('|') {
                if !v.contains('|') {
                    add(k.trim(), v.trim());
                }
            }
        }
    }
    out
}

/// Follows the command line to the program: (path in image, file, its
/// arguments, notes).
fn program(
    img: &Image,
    exec: Option<&str>,
) -> Result<(String, PathBuf, Vec<String>, Vec<String>), String> {
    let c = &img.config["config"];
    let strs = |v: &Value| -> Vec<String> {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(|x| x.as_str().map(String::from))
            .collect()
    };
    let words: Vec<String> = strs(&c["Entrypoint"])
        .into_iter()
        .chain(strs(&c["Cmd"]))
        .filter(|w| w != "--")
        .collect();
    let mut notes = Vec::new();
    if let Some(e) = exec {
        let (p, f) = find(img, e).ok_or(format!("--exec {e}: not in the image"))?;
        let rest = words
            .iter()
            .skip_while(|w| find(img, w).map(|x| x.0) != Some(p.clone()))
            .skip(1)
            .cloned()
            .collect();
        return Ok((p.clone(), f, applet_first(e, &p, rest), notes));
    }
    let mut i = 0;
    while i < words.len() {
        let (p, f) = find(img, &words[i]).ok_or(format!("{}: not in the image", words[i]))?;
        let base = p.rsplit('/').next().unwrap_or("").to_string();
        if matches!(base.as_str(), "tini" | "dumb-init" | "docker-init") {
            notes.push(format!(
                "dropped {base} (edgeslotd reaps and restarts the plugin)"
            ));
            i += 1;
            while i < words.len() && words[i].starts_with('-') {
                i += 1;
            }
            continue;
        }
        if let Kind::Script(sb) = kind(&f)? {
            let parts: Vec<&str> = sb.split_whitespace().collect();
            let shell = match parts.as_slice() {
                [env, s, ..] if env.ends_with("/env") => s.rsplit('/').next().unwrap_or(""),
                [s, ..] => s.rsplit('/').next().unwrap_or(""),
                [] => "",
            };
            if matches!(shell, "sh" | "bash" | "ash" | "dash") && i + 1 < words.len() {
                notes.push(format!(
                    "dropped the entrypoint script {p}: check what it sets up (env defaults, config files, chown) and add it to args/env"
                ));
                i += 1;
                continue;
            }
            return Err(format!(
                "{p} is a {shell} script, not a program: an interpreted image (D-080): name the program with --exec, or run the image in podman with --container"
            ));
        }
        if is_interpreter(&base) {
            // node index.js: the program is the script tree under the
            // image's WorkingDir, which the package does not carry.
            let script = words[i + 1..].iter().find(|w| !w.starts_with('-'));
            let in_image = |w: &String| {
                let rel = if w.contains('/') {
                    w.clone()
                } else {
                    format!("./{w}")
                };
                find(img, &rel).is_some()
            };
            if script.is_some_and(in_image) {
                return Err(format!(
                    "{p} runs {} from the image: an interpreted image (D-080): its script tree is not carried; run the image in podman with --container, or name a program with --exec",
                    script.map_or("", String::as_str)
                ));
            }
        }
        let rest = applet_first(&words[i], &p, words[i + 1..].to_vec());
        return Ok((p, f, rest, notes));
    }
    Err("the image config has no command; name the program with --exec".into())
}

/// A multicall program (busybox, toybox) reached through an applet's link
/// (`/bin/sh`) picks the applet from its name; run as itself, it is told
/// the applet as its first argument (faz-17/04).
fn applet_first(word: &str, real: &str, mut rest: Vec<String>) -> Vec<String> {
    let (cmd, base) = (
        word.rsplit('/').next().unwrap_or(word),
        real.rsplit('/').next().unwrap_or(real),
    );
    if ["busybox", "toybox"].contains(&base) && cmd != base {
        rest.insert(0, cmd.to_string());
    }
    rest
}

/// Language runtimes whose real program is a script in the image.
fn is_interpreter(base: &str) -> bool {
    let b = base.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    matches!(
        b,
        "node" | "nodejs" | "python" | "ruby" | "perl" | "php" | "java" | "deno" | "bun"
    )
}

/// Shared libraries a dynamic program needs, from the image (recursively):
/// soname -> file. musl's libc is its loader and is left out; glibc's
/// libc.so.6 is an ordinary library and comes along.
fn needed_libs(img: &Image, prog: &Path) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut out = BTreeMap::new();
    let mut todo = vec![prog.to_path_buf()];
    let mut seen = BTreeSet::new();
    while let Some(f) = todo.pop() {
        if !seen.insert(f.clone()) {
            continue;
        }
        let d = fs::read(&f).map_err(err(&f))?;
        let Some(e) = parse_elf(&d) else { continue };
        for so in e.needed() {
            if out.contains_key(&so) || so.starts_with("libc.musl-") || so.starts_with("ld-linux") {
                continue; // the loader itself
            }
            let found = find_lib(img, &so);
            let (_, file) = found.ok_or(format!(
                "{so} (needed by {}) is not in the image",
                f.display()
            ))?;
            todo.push(file.clone());
            out.insert(so, file);
        }
    }
    Ok(out)
}

fn find_lib(img: &Image, so: &str) -> Option<(String, PathBuf)> {
    LIB_DIRS
        .iter()
        .find_map(|dir| inside(&img.root, &format!("{dir}/{so}")))
}

/// glibc's libc.so.6 defines a version node (`GLIBC_2.NN`) per release
/// it implements; the loader takes `--argv0` from 2.33 on.
fn glibc_has_argv0(img: &Image) -> Result<bool, String> {
    let (_, f) = find_lib(img, "libc.so.6").ok_or("libc.so.6 is not in the image")?;
    let d = fs::read(&f).map_err(err(&f))?;
    Ok((GLIBC_ARGV0_MINOR..100).any(|m| {
        let v = format!("GLIBC_2.{m}\0");
        d.windows(v.len()).any(|w| w == v.as_bytes())
    }))
}

fn copy_licenses(img: &Image, prog_path: &str, into: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut dirs = vec![PathBuf::from("/usr/share/licenses")];
    if let Some(parent) = Path::new(prog_path).parent() {
        dirs.push(parent.to_path_buf());
    }
    dirs.push(PathBuf::from("/"));
    for d in dirs {
        let full = img.root.join(d.strip_prefix("/").unwrap_or(&d));
        let Ok(rd) = fs::read_dir(&full) else {
            continue;
        };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            let upper = n.to_ascii_uppercase();
            if !(upper.starts_with("LICENSE")
                || upper.starts_with("COPYING")
                || upper.starts_with("NOTICE"))
            {
                continue;
            }
            let p = e.path();
            if p.is_file() {
                let dst = into.join("licenses").join(&n);
                if fs::create_dir_all(into.join("licenses")).is_ok() && fs::copy(&p, &dst).is_ok() {
                    found.push(format!("{}/{n}", d.display()));
                }
            }
        }
    }
    found
}

/// Files the arguments name inside the image (a config such as
/// `/etc/nats/nats-server.conf`, also as `--flag=/path`) go into the
/// package under `files/`, and the argument points there.
fn carry_files(img: &Image, args: Vec<String>, pkg: &Path, notes: &mut Vec<String>) -> Vec<String> {
    args.into_iter()
        .map(|a| {
            let (prefix, path) = match a.split_once('=') {
                Some((f, p)) if f.starts_with('-') => (format!("{f}="), p.to_string()),
                _ => (String::new(), a.clone()),
            };
            if !path.starts_with('/') || path.split('/').any(|c| c == "..") {
                return a;
            }
            let Some((_, file)) = inside(&img.root, &path) else {
                return a;
            };
            if fs::metadata(&file).map_or(true, |m| m.len() > 1 << 20) {
                return a;
            }
            let rel = format!("files{}", normalize(&path));
            let dst = pkg.join(&rel);
            let ok = dst.parent().is_some_and(|d| fs::create_dir_all(d).is_ok())
                && fs::copy(&file, &dst).is_ok();
            if !ok {
                return a;
            }
            notes.push(format!("{path} from the image is in the package as {rel}"));
            format!("{prefix}${{SLOT_DIR}}/{rel}")
        })
        .collect()
}

/// Same rule as the runtime's `work_dirs` check.
fn manifest_dir_ok(d: &str) -> bool {
    d.split('/').all(|c| {
        !c.is_empty()
            && c != "."
            && c != ".."
            && c.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    })
}

/// `s` with each path prefix of `map` (at a path boundary) replaced by
/// its value, longest prefix first.
fn relocate(s: &str, map: &[(String, String)]) -> String {
    let mut map: Vec<&(String, String)> = map.iter().collect();
    map.sort_by_key(|(k, _)| std::cmp::Reverse(k.len()));
    let bytes = s.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    'outer: while i < s.len() {
        if bytes[i] == b'/' && (i == 0 || PATH_BEFORE.contains(&bytes[i - 1])) {
            for (k, v) in &map {
                let end = i + k.len();
                if s[i..].starts_with(k.as_str())
                    && (end == s.len() || PATH_AFTER.contains(&bytes[end]))
                {
                    out.push_str(v);
                    i = end;
                    continue 'outer;
                }
            }
        }
        let ch = s[i..].chars().next().expect("in bounds");
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Never carried or relocated: the host's.
const SYSTEM_TOPS: [&str; 5] = ["dev", "proc", "sys", "tmp", "run"];
/// Standard top folders: missing from the image still means the host's.
const FHS_TOPS: [&str; 11] = [
    "etc", "usr", "var", "bin", "sbin", "lib", "home", "root", "opt", "srv", "mnt",
];

/// A folder (tree) with no regular file in it: a place for data.
fn no_files(p: &Path) -> bool {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => fs::read_dir(p)
            .map(|rd| rd.flatten().all(|e| no_files(&e.path())))
            .unwrap_or(false),
        _ => false,
    }
}

/// A regular file anywhere under `p` (symlinks, like nginx's log links
/// to /dev/stdout, do not count).
fn has_regular_files(p: &Path) -> bool {
    match fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => fs::read_dir(p)
            .map(|rd| rd.flatten().any(|e| has_regular_files(&e.path())))
            .unwrap_or(false),
        Ok(m) => m.is_file(),
        Err(_) => false,
    }
}

fn is_empty_dir(p: &Path) -> bool {
    fs::read_dir(p).is_ok_and(|mut rd| rd.next().is_none())
}

const PATH_BEFORE: &[u8] = b" =:\"'\t,(";
const PATH_AFTER: &[u8] = b"/ \"'\t\n\r,;)";

/// Absolute paths named in the text files under `dir`: (top folders the
/// image does not have, paths the image has), skipping system folders and
/// volumes.
fn config_paths(img: &Image, dir: &Path, volumes: &[String]) -> (Vec<String>, Vec<String>) {
    let mut texts = Vec::new();
    collect_texts(dir, &mut texts);
    let (mut data, mut carry) = (BTreeSet::new(), BTreeSet::new());
    for t in &texts {
        let b = t.as_bytes();
        for (i, _) in t.match_indices('/') {
            if i > 0 && !PATH_BEFORE.contains(&b[i - 1]) {
                continue;
            }
            let end = t[i..]
                .find(|c: char| !(c.is_ascii_alphanumeric() || "._-/".contains(c)))
                .map_or(t.len(), |n| i + n);
            let raw = &t[i..end];
            if raw.contains("//") {
                continue; // a URL or a comment
            }
            let p = normalize(raw);
            let top = p.split('/').nth(1).unwrap_or("");
            if top.is_empty()
                || SYSTEM_TOPS.contains(&top)
                || volumes
                    .iter()
                    .any(|v| p.starts_with(v.trim_end_matches('/')))
            {
                continue;
            }
            let full = img.root.join(p.trim_start_matches('/'));
            let top_dir = img.root.join(top);
            if !top_dir.exists() || no_files(&top_dir) {
                // Not in the image, or folders without files: data the program
                // creates, unless it is a standard folder (then it means the
                // host's, e.g. /var/log).
                if !FHS_TOPS.contains(&top) {
                    data.insert(format!("/{top}"));
                }
            } else if p.matches('/').count() >= 2
                && !is_empty_dir(&full)
                && fs::symlink_metadata(&full).is_ok_and(|m| m.is_dir() || m.is_file())
            {
                carry.insert(p);
            }
        }
    }
    // A carried path inside another carried folder comes with it.
    let all: Vec<String> = carry.iter().cloned().collect();
    carry.retain(|p| {
        !all.iter()
            .any(|q| q != p && p.starts_with(&format!("{q}/")))
    });
    (data.into_iter().collect(), carry.into_iter().collect())
}

fn collect_texts(dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_texts(&p, out);
        } else if let Ok(t) = fs::read_to_string(&p) {
            out.push(t);
        }
    }
}

/// Copies `path` of the image (a file, or a folder of regular files) to
/// `into/<path>`, at most `limit` bytes; symlinks inside are skipped.
fn copy_tree(img: &Image, path: &str, into: &Path, limit: u64) -> Result<(), String> {
    let src = img.root.join(path.trim_start_matches('/'));
    let dst = into.join(path.trim_start_matches('/'));
    let mut total = 0;
    fn walk(s: &Path, d: &Path, total: &mut u64, limit: u64) -> Result<(), String> {
        let m = fs::symlink_metadata(s).map_err(err(s))?;
        if m.is_file() {
            *total += m.len();
            if *total > limit {
                return Err("too large".into());
            }
            fs::create_dir_all(d.parent().unwrap_or(d)).map_err(err(d))?;
            fs::copy(s, d).map_err(err(s))?;
        } else if m.is_dir() {
            fs::create_dir_all(d).map_err(err(d))?;
            for e in fs::read_dir(s).map_err(err(s))?.flatten() {
                walk(&e.path(), &d.join(e.file_name()), total, limit)?;
            }
        }
        Ok(())
    }
    let r = walk(&src, &dst, &mut total, limit);
    if r.is_err() {
        let _ = fs::remove_dir_all(&dst);
        let _ = fs::remove_file(&dst);
    }
    r
}

/// One `[[mount]]` an import writes.
#[derive(Debug, Clone, PartialEq)]
enum ImgMount {
    /// The image's folder, in the package, read-only.
    Package(String),
    /// A folder in the work folder, writable.
    Work(String),
    /// A private tmpfs (pid, lock, socket files).
    Tmpfs,
}

/// Symlinks under the image folder `dir` (as `(path, target)`, path
/// relative to `dir`), split into the ones a `[[link]]` may carry and the
/// ones it may not (they point outside the folder).
fn image_links(img: &Image, dir: &str) -> (Vec<(String, String)>, Vec<String>) {
    fn walk(base: &Path, rel: &str, ok: &mut Vec<(String, String)>, bad: &mut Vec<String>) {
        let Ok(rd) = fs::read_dir(base.join(rel)) else {
            return;
        };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let r = if rel.is_empty() {
                name
            } else {
                format!("{rel}/{name}")
            };
            let Ok(m) = fs::symlink_metadata(e.path()) else {
                continue;
            };
            if m.is_dir() {
                walk(base, &r, ok, bad);
            } else if m.file_type().is_symlink() {
                let t = fs::read_link(e.path()).map(|t| t.to_string_lossy().to_string());
                match t {
                    Ok(t) if edgeslotd::manifest::link_target_ok(&r, &t) => ok.push((r, t)),
                    _ => bad.push(r),
                }
            }
        }
    }
    let (mut ok, mut bad) = (Vec::new(), Vec::new());
    walk(
        &img.root.join(dir.trim_start_matches('/')),
        "",
        &mut ok,
        &mut bad,
    );
    ok.sort();
    bad.sort();
    (ok, bad)
}

/// Image folders under /etc that the host's own must stay in place of.
const ETC_KEEP: [&str; 8] = [
    "ssl",
    "ca-certificates",
    "pki",
    "alternatives",
    "apk",
    "terminfo",
    "ld.so.conf.d",
    "profile.d",
];

/// Folders the program's text names under /etc, /var/{log,cache,lib} and
/// /run, as mounts (target, what): config folders the image has come from
/// the package; log, cache and state folders from the work folder; /run
/// entries are tmpfs. Folders inside or holding a volume are left out, as
/// are /var folders with files of their own (they would be hidden).
fn image_mounts(img: &Image, text: &[u8], volumes: &[String]) -> Vec<(String, ImgMount)> {
    let mut out: BTreeMap<String, ImgMount> = BTreeMap::new();
    let t = String::from_utf8_lossy(text);
    let b = t.as_bytes();
    for (i, _) in t.match_indices('/') {
        if i > 0 && (b[i - 1].is_ascii_alphanumeric() || b"._-/".contains(&b[i - 1])) {
            continue;
        }
        let end = t[i..]
            .find(|c: char| !(c.is_ascii_alphanumeric() || "._-/".contains(c)))
            .map_or(t.len(), |n| i + n);
        let raw = &t[i..end];
        if raw.contains("//") || raw.contains("/../") || raw.contains("/./") {
            continue;
        }
        let raw = raw
            .strip_prefix("/var/run/")
            .map_or(raw.to_string(), |r| format!("/run/{r}"));
        let parts: Vec<&str> = raw.split('/').skip(1).collect();
        let (dir, what) = match parts.as_slice() {
            ["etc", x, _, ..] if !ETC_KEEP.contains(x) => {
                let d = format!("/etc/{x}");
                let full = img.root.join(d.trim_start_matches('/'));
                if !fs::symlink_metadata(&full).is_ok_and(|m| m.is_dir()) || no_files(&full) {
                    continue;
                }
                (d.clone(), ImgMount::Package(format!("files{d}")))
            }
            ["var", "log" | "cache" | "lib", x, _, ..] => {
                let d = format!("/var/{}/{x}", parts[1]);
                let full = img.root.join(d.trim_start_matches('/'));
                if fs::symlink_metadata(&full).is_ok_and(|m| !m.is_dir())
                    || has_regular_files(&full)
                {
                    continue;
                }
                // Only links the package can carry (nginx's logs to
                // /dev/stdout): the image's folder, read-only, with them.
                let (links, bad) = image_links(img, &d);
                if !links.is_empty() && bad.is_empty() {
                    (d.clone(), ImgMount::Package(format!("files{d}")))
                } else {
                    (d.clone(), ImgMount::Work(format!("img{d}")))
                }
            }
            ["run", x, ..] if !x.is_empty() => {
                let d = format!("/run/{x}");
                let full = img.root.join(d.trim_start_matches('/'));
                if parts.len() > 2 || fs::symlink_metadata(&full).is_ok_and(|m| m.is_dir()) {
                    (d, ImgMount::Tmpfs)
                } else if x.contains('.') {
                    // A file straight in /run (nginx.pid): the whole folder.
                    ("/run".to_string(), ImgMount::Tmpfs)
                } else {
                    continue;
                }
            }
            _ => continue,
        };
        let vol = volumes.iter().any(|v| {
            let v = v.trim_end_matches('/');
            v == dir || v.starts_with(&format!("{dir}/")) || dir.starts_with(&format!("{v}/"))
        });
        if !vol {
            out.insert(dir, what);
        }
    }
    out.into_iter().collect()
}

/// A path the manifest accepts as a `[[mount]]` target.
fn mount_target_ok(p: &str) -> bool {
    let top = p.trim_start_matches('/').split('/').next().unwrap_or("");
    p.starts_with('/') && p.len() > 1 && !edgeslotd::manifest::MOUNT_DENIED_TOPS.contains(&top)
}

/// A volume mounted at its own path: below a standard top folder every
/// host has (a missing `/data` would need a tmpfs over `/`, which the
/// runtime refuses; such volumes stay relocated to `vol/...`).
fn volume_mount_ok(v: &str) -> bool {
    let parts: Vec<&str> = v.split('/').filter(|p| !p.is_empty()).collect();
    mount_target_ok(v) && parts.len() >= 2 && FHS_TOPS.contains(&parts[0])
}

/// Rewrites paths inside carried text files (configs) by `map`.
fn relocate_files(dir: &Path, map: &[(String, String)], notes: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            relocate_files(&p, map, notes);
        } else if let Ok(text) = fs::read_to_string(&p) {
            let new = relocate(&text, map);
            if new != text && fs::write(&p, &new).is_ok() {
                notes.push(format!(
                    "{}: paths rewritten to the work folder (vol/..., .slot/...)",
                    p.strip_prefix(dir).unwrap_or(&p).display()
                ));
            }
        }
    }
}

/// `/etc/<program>/<config>` when the image has one, and the flag to pass
/// it when the program's own text shows `--config`.
fn default_config(
    img: &Image,
    prog_path: &str,
    prog: &Path,
) -> Option<(String, Option<&'static str>)> {
    let base = prog_path.rsplit('/').next()?;
    let cfg = ["conf", "yaml", "yml", "toml"]
        .iter()
        .map(|x| format!("/etc/{base}/{base}.{x}"))
        .chain(["yaml", "yml", "toml"].map(|x| format!("/etc/{base}/config.{x}")))
        .find(|p| inside(&img.root, p).is_some())?;
    Some((cfg, config_flag(prog)))
}

/// `--config` when the program's text shows it as a word (its help text;
/// not `--config-dir`).
fn config_flag(prog: &Path) -> Option<&'static str> {
    let bin = fs::read(prog).ok()?;
    bin.windows(9)
        .any(|w| {
            &w[..8] == b"--config"
                && !(w[8].is_ascii_alphanumeric() || w[8] == b'-' || w[8] == b'.')
        })
        .then_some("--config")
}

/// A file name that looks like a config.
fn config_ext(p: &str) -> bool {
    [".conf", ".yaml", ".yml", ".toml", ".json", ".ini", ".cfg"]
        .iter()
        .any(|x| p.ends_with(x))
}

/// `serial = [...]` for [`Options::serial`] (empty when there are none).
fn serial_line(list: &[(String, String)]) -> String {
    if list.is_empty() {
        return String::new();
    }
    let items: Vec<String> = list
        .iter()
        .map(|(path, at)| format!("{{ path = {}, at = {} }}", toml_str(path), toml_str(at)))
        .collect();
    format!("serial = [{}]\n", items.join(", "))
}

fn toml_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

fn default_name(src: &str) -> String {
    let base = src.rsplit('/').next().unwrap_or(src);
    let base = base.split([':', '@']).next().unwrap_or(base);
    let base = base.trim_end_matches(".tar");
    let n: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let n = n.trim_matches('-').to_string();
    if n.starts_with(|c: char| c.is_ascii_lowercase()) {
        n
    } else {
        format!("img-{n}")
    }
}

/// The image's version label when it agrees with the tag (`3.1` and
/// `3.1.10`); otherwise the tag: a base image's label (`24.04` from Ubuntu)
/// would name the wrong thing.
fn default_version(src: &str, img: &Image) -> String {
    let label = img.config["config"]["Labels"]["org.opencontainers.image.version"]
        .as_str()
        .filter(|v| !v.is_empty());
    let tag = match src.rsplit_once(':') {
        Some((_, t)) if !t.contains('/') && !Path::new(src).is_file() => Some(t),
        _ => None,
    };
    let numeric = |t: &str| -> String {
        let t = t.strip_prefix('v').unwrap_or(t);
        t.chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect()
    };
    match (label, tag) {
        (Some(l), Some(t)) if !numeric(t).is_empty() && !numeric(l).starts_with(&numeric(t)) => {
            t.strip_prefix('v').unwrap_or(t).to_string()
        }
        (Some(l), _) => l.to_string(),
        (None, Some(t)) => t.to_string(),
        (None, None) => "0.0.0".into(),
    }
}

/// A package whose plugin is container-run: the engine pulls and runs the
/// image; nothing of the image is in the package. For images that do not
/// convert (interpreted programs). The image is not downloaded here.
fn container_package(
    src: &str,
    out: &Path,
    signer: &Signer,
    o: &Options,
    work: &Path,
) -> Result<Imported, String> {
    if Path::new(src).exists() {
        return Err(
            "--container needs a registry reference: the engine pulls the image itself".into(),
        );
    }
    // The engine's own spelling of Docker Hub (podman refuses short names
    // without a terminal).
    let full = registry_ref(src);
    let reference = match full.strip_prefix("registry-1.docker.io/") {
        Some(rest) => format!("docker.io/{rest}"),
        None => full,
    };
    let name = o.name.clone().unwrap_or_else(|| default_name(src));
    let version = o.version.clone().unwrap_or_else(|| {
        default_version(
            src,
            &Image {
                arch: String::new(),
                root: PathBuf::new(),
                config: Value::Null,
            },
        )
    });
    let mut bins = Vec::new();
    for (i, b) in o.container.iter().enumerate() {
        let dir = work.join(format!("bin-{i}"));
        fs::create_dir_all(&dir).map_err(err(&dir))?;
        let dst = dir.join("container-run");
        fs::copy(b, &dst).map_err(err(b))?;
        bins.push(dst);
    }
    let socket = o
        .engine_socket
        .clone()
        .unwrap_or_else(|| "/run/podman/podman.sock".into());
    // The socket is `[needs] engine`: the runtime binds it for the plugin
    // and container-run finds it in EDGESLOT_ENGINE_SOCKET (D-124).
    let mut args = vec!["--image".to_string(), reference.clone()];
    for (k, v) in &o.env {
        args.extend(["--env".into(), format!("{k}={v}")]);
    }
    // Named volumes of the engine, one per target: kept across restarts
    // and updates of the plugin, as the compose volume would be.
    for t in &o.volumes {
        let id: String = t
            .trim_matches('/')
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        args.extend(["--volume".into(), format!("edgeslot-{name}-{id}:{t}")]);
    }
    let pkg = work.join("pkg");
    fs::create_dir_all(&pkg).map_err(err(&pkg))?;
    let mut carried = Vec::new();
    for (i, (local, target, ro)) in o.binds.iter().enumerate() {
        let dir = pkg.join("binds").join(i.to_string());
        let rel = if local.is_file() {
            let n = local.file_name().ok_or("a bound file without a name")?;
            fs::create_dir_all(&dir).map_err(err(&dir))?;
            fs::copy(local, dir.join(n)).map_err(err(local))?;
            format!("binds/{i}/{}", n.to_string_lossy())
        } else {
            copy_local(local, &dir)?;
            format!("binds/{i}")
        };
        let mode = if *ro { ":ro" } else { "" };
        args.extend([
            "--seed".into(),
            format!("${{SLOT_DIR}}/{rel}:{target}{mode}"),
        ]);
        carried.push(format!(
            "{}:{target}: carried; copied into the work folder at the first start, kept after",
            local.display()
        ));
    }
    // Serial ports (faz-15/02, D-128): declared as `serial.at`, so the
    // runtime puts the node in the plugin's /dev only when the manifest
    // grants it; container-run hands it to the engine only then.
    for (host, at) in &o.serial {
        args.extend(["--device".into(), format!("{host}:{at}")]);
    }
    if let Some(u) = &o.user {
        args.extend(["--user".into(), u.clone()]);
    }
    if let Some(m) = o.memory {
        args.extend(["--memory".into(), m.to_string()]);
    }
    if let Some(c) = o.cpus {
        args.extend(["--cpus".into(), c.to_string()]);
    }
    for w in o.entrypoint.iter().flatten() {
        args.extend(["--entrypoint".into(), w.clone()]);
    }
    for h in &o.hosts {
        args.extend(["--add-host".into(), format!("{h}:127.0.0.1")]);
    }
    // compose's `entrypoint` drops the image's command, as in Docker.
    let cmd = o
        .args
        .clone()
        .or_else(|| o.cmd.clone())
        .or_else(|| o.entrypoint.as_ref().map(|_| Vec::new()));
    if let Some(a) = cmd {
        args.push("--".into());
        args.extend(a);
    }
    let list = |v: &[String]| v.iter().map(|x| toml_str(x)).collect::<Vec<_>>().join(", ");
    let mut t = format!(
        "# {src} run by the container engine through container-run (`edgeslot import --container`).\n\
         # The plugin's user needs write access to {socket} (its group): that is access to the engine.\n"
    );
    t += &format!(
        "name = {}\nversion = {}\nexec = \"container-run\"\nargs = [{}]\n",
        toml_str(&name),
        toml_str(&version),
        list(&args)
    );
    if !o.after.is_empty() {
        t += &format!("after = [{}]\n", list(&o.after));
    }
    // The container shares the host network: its port is the plugin's.
    let ready = o.ready_port.or_else(|| o.ports.first().copied());
    if let Some(p) = ready {
        t += &format!(
            "# open once the program is ready (for plugins `after` it)\nready_port = {p}\n"
        );
    }
    t += "\n[needs]\n";
    t += &format!("engine = {}\n", toml_str(&socket));
    t += &serial_line(&o.serial);
    if ready.is_some() {
        t += "net = \"local\"\n";
    }
    if !o.read.is_empty() {
        t += &format!("read = [{}]\n", list(&o.read));
    }
    if !o.write.is_empty() {
        t += &format!("write = [{}]\n", list(&o.write));
    }
    fs::write(pkg.join("slot.toml"), &t).map_err(err(&pkg))?;
    let (arches, files) = pack_out(&pkg, &bins, out, signer, o.split, work)?;
    let mut notes = vec![
        format!(
            "the image is pulled and run by the engine at {socket} on the device (network: host)"
        ),
        "the plugin's user must be allowed to use the engine socket; it can start any container"
            .into(),
    ];
    notes.extend(carried);
    Ok(Imported {
        name,
        version,
        arches,
        files,
        kind: "container".into(),
        manifest: t,
        notes,
        init_candidates: Vec::new(),
        script_env: Vec::new(),
    })
}

/// Converts `src` into a signed package at `out`.
pub fn import(src: &str, out: &Path, signer: &Signer, o: &Options) -> Result<Imported, String> {
    static RUN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let work = std::env::temp_dir().join(format!("edgeslot-import-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(err(&work))?;
    let res = import_in(src, out, signer, o, &work);
    let _ = fs::remove_dir_all(&work);
    res
}

fn import_in(
    src: &str,
    out: &Path,
    signer: &Signer,
    o: &Options,
    work: &Path,
) -> Result<Imported, String> {
    if !o.container.is_empty() {
        return container_package(src, out, signer, o, work);
    }
    let mut images = load(src, work, &o.arches)?;
    // compose's `entrypoint` / `command` replace the image's, as in Docker
    // (a new entrypoint drops the image's command).
    for img in &mut images {
        let c = &mut img.config["config"];
        if let Some(e) = &o.entrypoint {
            c["Entrypoint"] = Value::from(e.clone());
            c["Cmd"] = Value::Null;
        }
        if let Some(cmd) = &o.cmd {
            c["Cmd"] = Value::from(cmd.clone());
        }
    }
    let images = images;
    let first = &images[0];
    let name = o.name.clone().unwrap_or_else(|| default_name(src));
    let version = o
        .version
        .clone()
        .unwrap_or_else(|| default_version(src, first));
    let pkg = work.join("pkg");
    fs::create_dir_all(&pkg).map_err(err(&pkg))?;
    let mut bins = Vec::new();
    let mut notes = Vec::new();
    let mut kinds = BTreeSet::new();
    let mut prog_name = String::new();
    let mut args_out = Vec::new();
    // Dynamic programs run directly with a patched interpreter (faz-7/05).
    let mut direct = false;
    for img in &images {
        let (path, file, args, n) = program(img, o.exec.as_deref())?;
        if notes.is_empty() {
            notes = n;
        }
        let base = path.rsplit('/').next().unwrap_or("program").to_string();
        match kind(&file)? {
            Kind::Static => {
                kinds.insert("static");
                let dst = work.join(format!("bin-{}", img.arch));
                fs::create_dir_all(&dst).map_err(err(&dst))?;
                let b = dst.join(&base);
                fs::copy(&file, &b).map_err(err(&b))?;
                bins.push(b);
                prog_name = base.clone();
                args_out = carry_files(img, o.args.clone().unwrap_or(args), &pkg, &mut notes);
            }
            Kind::Musl(interp) | Kind::Glibc(interp) => {
                let glibc = !interp.contains("ld-musl");
                kinds.insert(if glibc { "glibc" } else { "musl" });
                if glibc && !glibc_has_argv0(img)? {
                    return Err(format!(
                        "{path} ({}) is linked against a glibc older than 2.33, whose loader cannot run it under its own name; not supported",
                        img.arch
                    ));
                }
                let (_, loader) = inside(&img.root, &interp)
                    .ok_or(format!("{interp} (loader) is not in the image"))?;
                let lib = pkg.join("arch").join(&img.arch);
                fs::create_dir_all(&lib).map_err(err(&lib))?;
                let mut libs = needed_libs(img, &file)?;
                let extra: Vec<&str> = o
                    .libs
                    .iter()
                    .map(String::as_str)
                    .chain(if glibc { &GLIBC_RUNTIME_LIBS[..] } else { &[] }.iter().copied())
                    .collect();
                for so in extra {
                    let Some((_, f)) = find_lib(img, so) else {
                        if o.libs.iter().any(|l| l == so) {
                            return Err(format!("--lib {so}: not in the image ({})", img.arch));
                        }
                        continue;
                    };
                    libs.extend(needed_libs(img, &f)?);
                    libs.insert(so.to_string(), f);
                }
                for (so, f) in libs {
                    fs::copy(&f, lib.join(&so)).map_err(err(&f))?;
                }
                let mut patched = fs::read(&file).map_err(err(&file))?;
                // Exec the program itself, its interpreter patched to the
                // bundled loader named relative to the work folder (the
                // kernel resolves a relative interpreter against the current
                // folder, where the runtime keeps the `.slot` link): run by
                // the loader, /proc/self/exe and a bare argv[0] would not
                // lead a program to itself (postgres). The loader run is the
                // fallback when the new name does not fit.
                let interp_new = format!(".slot/arch/{}/ld", img.arch);
                if set_interp(&mut patched, &interp_new).is_ok() {
                    fs::copy(&loader, lib.join("ld")).map_err(err(&loader))?;
                    let dst = work.join(format!("bin-{}", img.arch));
                    fs::create_dir_all(&dst).map_err(err(&dst))?;
                    let b = dst.join(&base);
                    fs::write(&b, &patched).map_err(err(&b))?;
                    bins.push(b);
                    prog_name = base.clone();
                    direct = true;
                    // A program that finds lib/ and share/ next to its bin/
                    // folder (postgres): the tree and the program keep their
                    // layout under arch/<arch>/.
                    let (bindir, trees) = install_tree(img, &path, &base, &patched);
                    if !trees.is_empty() {
                        let into = pkg.join("arch").join(&img.arch);
                        for t in &trees {
                            copy_tree(img, t, &into, 128 << 20)
                                .map_err(|e| format!("{t}: {e}"))?;
                            // LLVM bitcode for JIT inlining: needs the LLVM
                            // libraries, which are not bundled (and its
                            // paths exceed the package's name limit).
                            let bc = into.join(t.trim_start_matches('/')).join("bitcode");
                            if bc.is_dir() {
                                fs::remove_dir_all(&bc).map_err(err(&bc))?;
                                notes.push(format!("{t}/bitcode (LLVM JIT inlining) is left out"));
                            }
                        }
                        prog_name = format!("arch/${{ARCH}}{bindir}/{base}");
                        notes.push(format!(
                            "{path} looks for {} next to its folder: they are in the package under arch/<arch>/ with the program",
                            trees.join(", ")
                        ));
                    }
                    if glibc {
                        notes.push("glibc program: NSS (files, dns) and libgcc_s are bundled when present; other libraries it opens at run time (iconv, plugins) need --lib".into());
                    }
                    args_out = carry_files(img, o.args.clone().unwrap_or(args), &pkg, &mut notes);
                    continue;
                }
                notes.push(format!(
                    "{interp_new} does not fit the program's interpreter field: it is run by the loader (/proc/self/exe names the loader)"
                ));
                fs::copy(&file, lib.join(&base)).map_err(err(&file))?;
                let dst = work.join(format!("bin-{}", img.arch));
                fs::create_dir_all(&dst).map_err(err(&dst))?;
                let exe = if glibc { "ld-linux" } else { "ld-musl" };
                let b = dst.join(exe);
                fs::copy(&loader, &b).map_err(err(&b))?;
                bins.push(b);
                prog_name = exe.into();
                if glibc {
                    notes.push("glibc program: NSS (files, dns) and libgcc_s are bundled when present; other libraries it opens at run time (iconv, plugins) need --lib".into());
                }
                let mut a = vec![
                    "--library-path".to_string(),
                    "${SLOT_DIR}/arch/${ARCH}".into(),
                    "--argv0".into(),
                    base.clone(),
                    format!("${{SLOT_DIR}}/arch/${{ARCH}}/{base}"),
                ];
                a.extend(carry_files(
                    img,
                    o.args.clone().unwrap_or(args),
                    &pkg,
                    &mut notes,
                ));
                args_out = a;
            }
            Kind::Script(s) => {
                return Err(format!(
                    "{path} is a script ({s}): an interpreted image (D-080); run it in podman with --container"
                ))
            }
            Kind::Other => return Err(format!("{path}: not an ELF program")),
        }
    }
    // The init command's program, from each image, next to its place there.
    let mut init_exec = None;
    // A multicall program (busybox) reached through its applet's link
    // (`sleep`) is told the applet as its first argument.
    let mut init_applet: Option<String> = None;
    if let Some(words) = &o.init {
        let w = words.first().ok_or("--init: empty command")?;
        for img in &images {
            let (p, f) =
                find(img, w).ok_or(format!("--init {w}: not in the image ({})", img.arch))?;
            let lib = pkg.join("arch").join(&img.arch);
            let mut data = fs::read(&f).map_err(err(&f))?;
            match kind(&f)? {
                Kind::Static => {}
                Kind::Musl(interp) | Kind::Glibc(interp) => {
                    fs::create_dir_all(&lib).map_err(err(&lib))?;
                    for (so, file) in needed_libs(img, &f)? {
                        let to = lib.join(&so);
                        if !to.exists() {
                            fs::copy(&file, &to).map_err(err(&file))?;
                        }
                    }
                    if !lib.join("ld").exists() {
                        let (_, loader) = inside(&img.root, &interp)
                            .ok_or(format!("{interp} (loader) is not in the image"))?;
                        fs::copy(&loader, lib.join("ld")).map_err(err(&loader))?;
                    }
                    set_interp(&mut data, &format!(".slot/arch/{}/ld", img.arch))
                        .map_err(|e| format!("--init {p}: {e}"))?;
                    direct = true;
                }
                _ => return Err(format!("--init {p}: not an ELF program")),
            }
            let to = lib.join(p.trim_start_matches('/'));
            fs::create_dir_all(to.parent().unwrap_or(&lib)).map_err(err(&to))?;
            fs::write(&to, &data).map_err(err(&to))?;
            init_exec = Some(format!("arch/${{ARCH}}{p}"));
            let (cmd, real) = (
                w.rsplit('/').next().unwrap_or(w),
                p.rsplit('/').next().unwrap_or(&p),
            );
            if ["busybox", "toybox"].contains(&real) && cmd != real {
                init_applet = Some(cmd.to_string());
            }
        }
    }
    if kinds.len() > 1 {
        return Err("the architectures of this image mix static and dynamic programs; import them one by one with --arch".into());
    }
    let mut seen = BTreeSet::new();
    notes.retain(|n| seen.insert(n.clone()));
    let licenses = copy_licenses(first, &program(first, o.exec.as_deref())?.0, &pkg);
    if licenses.is_empty() {
        notes.push(
            "no license file found in the image: check the program's license before distributing"
                .into(),
        );
    } else {
        notes.push(format!(
            "copied license files: {} (check the terms before distributing)",
            licenses.join(", ")
        ));
    }

    let c = &first.config["config"];
    let mut env: BTreeMap<String, String> = env_of(first);
    env.extend(o.env.iter().cloned());
    // What the dropped entrypoint script would have set (faz-11/04).
    let mut script_env: Vec<(String, String)> = entry_script_env(first)
        .into_iter()
        .filter(|(k, _)| !env.contains_key(k))
        .collect();
    env.retain(|k, _| {
        !matches!(k.as_str(), "PATH" | "HOME" | "TMPDIR" | "HOSTNAME")
            && !k.starts_with("EDGESLOT_")
    });
    // A value naming a file of the image (a CA bundle, a config) points
    // into the package instead (the runtime expands ${SLOT_DIR} in [env]).
    for v in env.values_mut() {
        if let Some(n) = carry_files(first, vec![v.clone()], &pkg, &mut notes).pop() {
            *v = n;
        }
    }
    if direct {
        if env.contains_key("LD_LIBRARY_PATH") {
            notes.push("the image's LD_LIBRARY_PATH is replaced by the bundled libraries".into());
        }
        env.insert("LD_LIBRARY_PATH".into(), "${SLOT_DIR}/arch/${ARCH}".into());
        notes.push(format!(
            "{prog_name} runs directly: its interpreter is patched to the bundled loader (.slot/arch/<arch>/ld), libraries come from LD_LIBRARY_PATH (inherited by programs it starts)"
        ));
    }
    let mut ports: Vec<String> = c["ExposedPorts"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    for p in &o.ports {
        let p = format!("{p}/tcp");
        if !ports.contains(&p) {
            ports.push(p);
        }
    }
    let mut volumes: Vec<String> = c["Volumes"]
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    for v in &o.volumes {
        if !volumes.contains(v) {
            volumes.push(v.clone());
        }
    }
    // The script's defaults that are paths in a volume: where the script
    // would have put the data (import-compose, D-121).
    if o.script_paths {
        let in_volume = |v: &str| {
            v.starts_with('/')
                && volumes.iter().any(|t| {
                    let t = t.trim_end_matches('/');
                    v == t || v.starts_with(&format!("{t}/"))
                })
        };
        let (apply, keep): (Vec<_>, Vec<_>) = script_env.drain(..).partition(|(_, v)| in_volume(v));
        script_env = keep;
        if !apply.is_empty() {
            let list: Vec<String> = apply.iter().map(|(k, v)| format!("{k}={v}")).collect();
            notes.push(format!(
                "applied the dropped entrypoint script's defaults that are paths in a volume: {}",
                list.join(", ")
            ));
            env.extend(apply);
        }
    }
    if !script_env.is_empty() {
        let list: Vec<String> = script_env.iter().map(|(k, v)| format!("{k}={v}")).collect();
        notes.push(format!(
            "the dropped entrypoint script gives defaults the program may need: {} (pass with --env NAME=value)",
            list.join(", ")
        ));
    }
    // Variables only the dropped script reads (a first-run setup such as
    // DOCKER_INFLUXDB_INIT_*): the program never sees them.
    let scripts = entry_scripts(first);
    let setup: Vec<&str> = o
        .env
        .iter()
        .map(|(k, _)| k.as_str())
        .filter(|k| k.starts_with("DOCKER_"))
        .filter(|k| scripts.iter().any(|t| t.contains(k)))
        .collect();
    if !setup.is_empty() {
        notes.push(format!(
            "{} are read by the dropped entrypoint script (a first-run setup), not by the program: do that setup once by hand",
            setup.join(", ")
        ));
    }
    // With --mounts: the folders the program was built to use, at their
    // own paths in the plugin's mount namespace.
    let mut links: Vec<(String, String)> = Vec::new();
    let mut mounts = if o.mounts {
        let (_, pfile, _, _) = program(first, o.exec.as_deref())?;
        let text = fs::read(&pfile).map_err(err(&pfile))?;
        let mut list = image_mounts(first, &text, &volumes);
        list.retain(|(target, what)| match what {
            ImgMount::Package(_) => copy_tree(first, target, &pkg.join("files"), 8 << 20).is_ok(),
            _ => true,
        });
        for (target, what) in &list {
            if !matches!(what, ImgMount::Package(_)) {
                continue;
            }
            let (ok, bad) = image_links(first, target);
            for (p, t) in ok {
                notes.push(format!("{target}/{p} -> {t} kept as a [[link]]"));
                links.push((format!("files{target}/{p}"), t));
            }
            for p in bad {
                notes.push(format!(
                    "{target}/{p}: a link out of the mounted folder, left out"
                ));
            }
        }
        for (target, what) in &list {
            notes.push(match what {
                ImgMount::Package(s) => format!("{target} is the package's {s}, mounted read-only"),
                ImgMount::Work(w) => format!("{target} is the work folder's {w}, mounted writable"),
                ImgMount::Tmpfs => format!("{target} is a private tmpfs"),
            });
        }
        if !list.is_empty() {
            notes.push(
                "[[mount]] needs a runtime running as root, or user namespaces that may mount"
                    .into(),
            );
        }
        list
    } else {
        Vec::new()
    };
    let mounted = |p: &str| {
        mounts
            .iter()
            .any(|(t, _)| p == t || p.starts_with(&format!("{t}/")))
    };
    // A program that reads its config from /etc/<program>/ by default, when
    // nothing on the command line names one: carry it and name it.
    if o.args.is_none() && !args_out.iter().any(|a| a.contains("/etc/")) {
        let (ppath, pfile, _, _) = program(first, o.exec.as_deref())?;
        if let Some((cfg, flag)) = default_config(first, &ppath, &pfile).filter(|(c, _)| {
            if mounted(c) {
                notes.push(format!(
                    "{c}, the program's default config, is at its own path"
                ));
            }
            !mounted(c)
        }) {
            let carried = carry_files(first, vec![cfg.clone()], &pkg, &mut notes);
            match (flag, carried.first()) {
                (Some(f), Some(c)) if c.starts_with("${SLOT_DIR}") => {
                    notes.push(format!("{cfg} is the program's default config: passed with {f}"));
                    args_out.push(f.to_string());
                    args_out.push(c.clone());
                }
                _ => notes.push(format!(
                    "{cfg} looks like the program's default config: it is not passed; add --arg for it"
                )),
            }
        }
    }
    if let Some((local, at)) = &o.config {
        let (ppath, pfile, _, _) = program(first, o.exec.as_deref())?;
        let carried: Vec<String> = args_out
            .iter()
            .filter_map(|a| Some(a[a.find("${SLOT_DIR}/files/")? + 17..].to_string()))
            .filter(|p| config_ext(p))
            .collect();
        let default = default_config(first, &ppath, &pfile);
        let target = match at {
            Some(p) => p.clone(),
            None if carried.len() == 1 => carried[0].clone(),
            None => default.as_ref().map(|(c, _)| c.clone()).ok_or(
                "--config: name the path the program reads it from: --config <file>:<path in the image>",
            )?,
        };
        if !target.starts_with('/') || target.split('/').any(|c| c == "..") {
            return Err(format!("--config: {target}: an absolute path in the image"));
        }
        let in_work = mounts.iter().any(|(t, w)| {
            matches!(w, ImgMount::Work(_) | ImgMount::Tmpfs)
                && (target == *t || target.starts_with(&format!("{t}/")))
        });
        if in_work {
            return Err(format!(
                "--config: {target} is in a writable mount (work folder or tmpfs), not in the package"
            ));
        }
        let rel = format!("files{}", normalize(&target));
        let dst = pkg.join(&rel);
        if let Some(d) = dst.parent() {
            fs::create_dir_all(d).map_err(err(d))?;
        }
        fs::copy(local, &dst).map_err(err(local))?;
        notes.push(format!(
            "{}: the operator's config, in the package as {rel} (in place of the image's {target})",
            local.display()
        ));
        let named = args_out
            .iter()
            .any(|a| a.ends_with(&format!("${{SLOT_DIR}}/{rel}")));
        if !named && !mounted(&target) {
            // Nobody names it yet: pass it the way the program takes one.
            match default.and_then(|(_, f)| f).or_else(|| config_flag(&pfile)) {
                Some(f) => {
                    args_out.push(f.to_string());
                    args_out.push(format!("${{SLOT_DIR}}/{rel}"));
                    notes.push(format!("{rel} is passed with {f}"));
                }
                None => notes.push(format!(
                    "{rel}: the program shows no --config flag; pass it with --arg"
                )),
            }
        }
    }
    // Paths in carried config files: a top folder the image lacks is data
    // the program creates (like a volume); a folder or file the image has
    // is carried and named through the work folder's `.slot` link.
    let (mut data_dirs, mut carry) = config_paths(first, &pkg.join("files"), &volumes);
    data_dirs.retain(|p| !mounted(p));
    carry.retain(|p| !mounted(p));
    let mut map: Vec<(String, String)> = Vec::new();
    let mut work_dirs = Vec::new();
    for v in volumes.iter().chain(&data_dirs) {
        let v = v.trim_end_matches('/');
        let rel = format!("vol{v}");
        if v.len() > 1 && manifest_dir_ok(&rel) && !work_dirs.contains(&rel) {
            work_dirs.push(rel.clone());
            if o.mounts && volume_mount_ok(v) {
                // At its own path (faz-10/05): arguments, env and configs
                // keep naming it as the image does.
                notes.push(format!("{v} is the work folder's {rel}, mounted writable"));
                mounts.push((v.to_string(), ImgMount::Work(rel)));
            } else {
                map.push((v.to_string(), rel));
            }
        }
    }
    // ICU's libicudata can be a stub that loads its data from
    // /usr/share/icu/<version>/icudt*.dat (Alpine): carry it, name it.
    let bundled_icu = images.iter().any(|img| {
        fs::read_dir(pkg.join("arch").join(&img.arch)).is_ok_and(|rd| {
            rd.flatten()
                .any(|e| e.file_name().to_string_lossy().starts_with("libicudata.so"))
        })
    });
    if bundled_icu && !env.contains_key("ICU_DATA") {
        let icu = first.root.join("usr/share/icu");
        let ver = fs::read_dir(&icu).ok().and_then(|rd| {
            rd.flatten()
                .filter(|e| {
                    fs::read_dir(e.path()).is_ok_and(|f| {
                        f.flatten().any(|x| {
                            let n = x.file_name().to_string_lossy().into_owned();
                            n.starts_with("icudt") && n.ends_with(".dat")
                        })
                    })
                })
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .max()
        });
        if let Some(v) = ver {
            let dir = format!("/usr/share/icu/{v}");
            copy_tree(first, &dir, &pkg.join("files"), 128 << 20)
                .map_err(|e| format!("{dir}: {e}"))?;
            env.insert("ICU_DATA".into(), format!("${{SLOT_DIR}}/files{dir}"));
            notes.push(format!(
                "ICU data {dir} is in the package (ICU_DATA): libicudata in the image loads it at run time"
            ));
        }
    }
    let mut init_args: Vec<String> = init_applet
        .into_iter()
        .chain(o.init.iter().flatten().skip(1).cloned())
        .collect();
    for a in args_out
        .iter_mut()
        .chain(env.values_mut())
        .chain(init_args.iter_mut())
    {
        *a = relocate(a, &map);
    }
    for c in &carry {
        if copy_tree(first, c, &pkg.join("files"), 8 << 20).is_ok() {
            if o.mounts && mount_target_ok(c) {
                // At its own path: a relative path in the config would be
                // read against the program's prefix (nginx), not its cwd.
                notes.push(format!(
                    "{c}, named in a config file, is the package's files{c}, mounted read-only"
                ));
                mounts.push((c.clone(), ImgMount::Package(format!("files{c}"))));
                continue;
            }
            notes.push(format!(
                "{c}, named in a config file, is in the package as files{c}"
            ));
            map.push((c.clone(), format!(".slot/files{c}")));
        }
    }
    // Compose service names: an /etc/hosts of the package's own (faz-11/02).
    if o.mounts
        && !o.hosts.is_empty()
        && !mounts.iter().any(|(t, _)| t == "/etc/hosts" || t == "/etc")
    {
        let etc = pkg.join("files/etc");
        fs::create_dir_all(&etc).map_err(err(&etc))?;
        let text = format!(
            "# Written by `edgeslot import`: the other services of the compose file run here.\n\
             127.0.0.1\tlocalhost {}\n::1\tlocalhost\n",
            o.hosts.join(" ")
        );
        fs::write(etc.join("hosts"), text).map_err(err(&etc.join("hosts")))?;
        notes.push(format!(
            "/etc/hosts is the package's files/etc/hosts, mounted read-only: {} resolve to 127.0.0.1",
            o.hosts.join(", ")
        ));
        mounts.push((
            "/etc/hosts".into(),
            ImgMount::Package("files/etc/hosts".into()),
        ));
    }
    let mount_note = "[[mount]] needs a runtime running as root, or user namespaces that may mount";
    if !mounts.is_empty() && !notes.iter().any(|n| n == mount_note) {
        notes.push(mount_note.into());
    }
    if !data_dirs.is_empty() {
        notes.push(format!(
            "{} named in a config file but not in the image: a data folder in the work folder",
            data_dirs.join(", ")
        ));
    }
    if !map.is_empty() {
        relocate_files(&pkg.join("files"), &map, &mut notes);
    }
    let mut t = String::new();
    t += &format!("# Imported from {src} by `edgeslot import`; review before publishing.\n");
    t += &format!(
        "name = {}\nversion = {}\nexec = {}\n",
        toml_str(&name),
        toml_str(&version),
        toml_str(&prog_name)
    );
    t += &format!(
        "args = [{}]\n",
        args_out
            .iter()
            .map(|a| toml_str(a))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let list = |v: &[String]| v.iter().map(|x| toml_str(x)).collect::<Vec<_>>().join(", ");
    let mut exec_files = Vec::new();
    if direct {
        t += "# the program's interpreter (patched to .slot/arch/<arch>/ld)\n";
        exec_files.push("arch/${ARCH}/ld".to_string());
    }
    if let Some(e) = &init_exec {
        exec_files.push(e.clone());
    }
    if !exec_files.is_empty() {
        t += &format!("exec_files = [{}]\n", list(&exec_files));
    }
    if !work_dirs.is_empty() {
        t += &format!(
            "# image volumes {}: folders in the work folder (vol/...)\nwork_dirs = [{}]\n",
            volumes.join(", "),
            list(&work_dirs)
        );
    }
    let net = match o.net.as_deref() {
        Some(n @ ("none" | "local" | "open")) => Some(n),
        Some(n) => return Err(format!("--net {n}: expected none, local or open")),
        None if !ports.is_empty() => Some("open"),
        None => None,
    };
    if !o.after.is_empty() {
        t += &format!("after = [{}]\n", list(&o.after));
    }
    // The image's first TCP port: plugins `after` this one start once it
    // is open.
    let first_tcp = o.ready_port.or_else(|| {
        if o.no_image_ready_port {
            return None;
        }
        ports
            .iter()
            .find_map(|p| p.strip_suffix("/tcp")?.parse::<u16>().ok())
    });
    if let (Some(p), Some("local" | "open")) = (first_tcp, net) {
        t += &format!(
            "# open once the program is ready (for plugins `after` it)\nready_port = {p}\n"
        );
    }
    if net.is_some() || !o.read.is_empty() || !o.write.is_empty() || !o.serial.is_empty() {
        t += "\n[needs]\n";
        t += &serial_line(&o.serial);
        if !ports.is_empty() {
            t += &format!("# image ports: {}\n", ports.join(", "));
        }
        if let Some(n) = net {
            t += &format!("net = {}\n", toml_str(n));
        }
        if !o.read.is_empty() {
            t += &format!("read = [{}]\n", list(&o.read));
        }
        if !o.write.is_empty() {
            t += &format!("write = [{}]\n", list(&o.write));
        }
        if ports.iter().any(|p| {
            p.split('/')
                .next()
                .and_then(|n| n.parse::<u32>().ok())
                .is_some_and(|n| n < 1024)
        }) {
            if net == Some("open") {
                t += "bind_low_ports = true\n";
                notes.push("a port below 1024 is exposed: bind_low_ports = true (CAP_NET_BIND_SERVICE only)".into());
            } else {
                notes.push("a port below 1024 is exposed: binding it needs net = \"open\" and bind_low_ports = true".into());
            }
        }
    }
    if !env.is_empty() {
        t += "\n[env]\n";
        for (k, v) in &env {
            t += &format!("{k} = {}\n", toml_str(v));
        }
    }
    if let Some(e) = &init_exec {
        t += &format!(
            "\n# run once before the first start (the image's entrypoint did it)\n[init]\nexec = {}\nargs = [{}]\n",
            toml_str(e),
            list(&init_args)
        );
        notes.push(format!(
            "[init] runs {} once before the first start",
            o.init
                .iter()
                .flatten()
                .cloned()
                .collect::<Vec<_>>()
                .join(" ")
        ));
    }
    if !links.is_empty() {
        t += "\n# the image's links, made at install\n";
        for (p, target) in &links {
            t += &format!(
                "[[link]]\npath = {}\ntarget = {}\n",
                toml_str(p),
                toml_str(target)
            );
        }
    }
    if !mounts.is_empty() {
        t += "\n# folders the program was built to use, at their own paths (root runtime)\n";
        for (target, what) in &mounts {
            t += &format!("[[mount]]\ntarget = {}\n", toml_str(target));
            t += &match what {
                ImgMount::Package(s) => format!("source = {}\n", toml_str(s)),
                ImgMount::Work(w) => format!("work = {}\n", toml_str(w)),
                ImgMount::Tmpfs => "tmpfs = true\n".to_string(),
            };
        }
    }
    t += &limits_section(o);
    fs::write(pkg.join("slot.toml"), &t).map_err(err(&pkg))?;
    let (arches, files) = pack_out(&pkg, &bins, out, signer, o.split, work)?;
    Ok(Imported {
        name,
        version,
        arches,
        files,
        kind: kinds.into_iter().next().unwrap_or("?").to_string(),
        manifest: t,
        notes,
        init_candidates: init_candidates(first),
        script_env,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_of_an_entrypoint_script() {
        let s = r#"#!/bin/sh
# ${COMMENTED:-x}
export PGDATA="${PGDATA:-/var/lib/postgresql/data}"
: "${MODE:=edge}" "${port:=1}"
CMD=${CMD-run}
LOG="${LOG_DIR:-$HOME/log}"
WITH_SPACE="${WS:-a b}"
declare -rA TABLE=(
    [bolt-path]=" INFLUXD_BOLT_PATH         | /var/lib/influxdb2/influxd.bolt"
    [two]=" A_B | x | y"
)
"#;
        assert_eq!(
            script_defaults(s),
            [
                ("PGDATA".to_string(), "/var/lib/postgresql/data".to_string()),
                ("MODE".into(), "edge".into()),
                ("CMD".into(), "run".into()),
                (
                    "INFLUXD_BOLT_PATH".into(),
                    "/var/lib/influxdb2/influxd.bolt".into()
                ),
            ]
        );
    }

    #[test]
    fn docker_hub_names() {
        assert_eq!(
            registry_ref("nats:2"),
            "registry-1.docker.io/library/nats:2"
        );
        assert_eq!(
            registry_ref("prom/node-exporter"),
            "registry-1.docker.io/prom/node-exporter"
        );
        assert_eq!(
            registry_ref("docker.io/library/nats"),
            "registry-1.docker.io/library/nats"
        );
        assert_eq!(registry_ref("ghcr.io/a/b:1"), "ghcr.io/a/b:1");
        assert_eq!(registry_ref("localhost:5000/a"), "localhost:5000/a");
    }

    #[test]
    fn names_and_paths() {
        assert_eq!(default_name("prom/node-exporter:v1"), "node-exporter");
        assert_eq!(
            default_name("/tmp/Eclipse_Mosquitto.tar"),
            "eclipse-mosquitto"
        );
        assert_eq!(normalize("/a/b/../c/./d"), "/a/c/d");
        assert_eq!(arch_name("arm", Some("v7")), Some("armv7"));
        assert_eq!(arch_name("arm", Some("v6")), Some("armv7"));
        assert_eq!(arch_name("arm", Some("v5")), None);
    }

    #[test]
    fn version_from_label_only_when_it_matches_the_tag() {
        let img = |label: &str| Image {
            arch: "x86_64".into(),
            root: PathBuf::from("/nonexistent"),
            config: serde_json::json!({"config": {"Labels": {"org.opencontainers.image.version": label}}}),
        };
        assert_eq!(
            default_version("fluent/fluent-bit:3.1", &img("3.1.10")),
            "3.1.10"
        );
        assert_eq!(
            default_version("grafana/promtail:3.4.2", &img("24.04")),
            "3.4.2"
        );
        assert_eq!(default_version("prom/x:v1.8.2", &img("")), "v1.8.2");
        assert_eq!(default_version("prom/x:v1.8.2", &img("2.0")), "1.8.2");
        assert_eq!(default_version("nats:latest", &img("2.10.22")), "2.10.22");
    }

    #[test]
    fn own_binary_is_an_elf_with_known_kind() {
        let me = std::env::current_exe().unwrap();
        let k = kind(&me).unwrap();
        assert!(
            matches!(k, Kind::Static | Kind::Glibc(_) | Kind::Musl(_)),
            "{k:?}"
        );
        if let Kind::Glibc(_) = k {
            let d = fs::read(&me).unwrap();
            assert!(parse_elf(&d)
                .unwrap()
                .needed()
                .iter()
                .any(|n| n.starts_with("libc.so")));
        }
    }
}
