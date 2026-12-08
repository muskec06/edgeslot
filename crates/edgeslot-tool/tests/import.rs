//! `edgeslot import` from `docker save` files built here (classic layout,
//! two layers with a whiteout): static, musl and glibc (>= 2.33) programs
//! convert; older glibc and interpreted images are refused, naming why. The real
//! images are measured by scripts/import_compare.py.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use edgeslot_tool::import::{import, Options};
use edgeslotd::package;
use edgeslotd::sign::{self, Signer, Trust};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("es-import-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

/// A minimal x86-64 ELF executable; with `interp`, a PT_INTERP header.
fn elf(interp: Option<&str>) -> Vec<u8> {
    let mut h = vec![0u8; 64];
    h[..4].copy_from_slice(b"\x7fELF");
    h[4] = 2;
    h[5] = 1;
    h[6] = 1;
    h[16] = 2; // ET_EXEC
    h[18..20].copy_from_slice(&0x3Eu16.to_le_bytes());
    if let Some(i) = interp {
        h[32..40].copy_from_slice(&64u64.to_le_bytes()); // e_phoff
        h[54..56].copy_from_slice(&56u16.to_le_bytes()); // e_phentsize
        h[56..58].copy_from_slice(&1u16.to_le_bytes()); // e_phnum
        let mut ph = vec![0u8; 56];
        ph[..4].copy_from_slice(&3u32.to_le_bytes()); // PT_INTERP
        let s = format!("{i}\0");
        ph[8..16].copy_from_slice(&120u64.to_le_bytes());
        ph[32..40].copy_from_slice(&(s.len() as u64).to_le_bytes());
        h.extend(ph);
        h.extend(s.as_bytes());
    }
    h.extend([0u8; 64]);
    h
}

fn write(root: &Path, rel: &str, data: &[u8], exec: bool) {
    let p = root.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(&p, data).unwrap();
    if exec {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn tar_dir(dir: &Path, out: &Path) {
    let ok = Command::new("tar")
        .arg("-cf")
        .arg(out)
        .arg("-C")
        .arg(dir)
        .arg(".")
        .status()
        .unwrap()
        .success();
    assert!(ok);
}

/// A `docker save` file: layer 1 is `base`, layer 2 is `top` (applied over it).
fn save(d: &Path, tag: &str, config: &str, base: &Path, top: &Path) -> PathBuf {
    let s = d.join(format!("save-{tag}"));
    fs::create_dir_all(s.join("l1")).unwrap();
    fs::create_dir_all(s.join("l2")).unwrap();
    tar_dir(base, &s.join("l1/layer.tar"));
    tar_dir(top, &s.join("l2/layer.tar"));
    fs::write(s.join("config.json"), config).unwrap();
    fs::write(
        s.join("manifest.json"),
        r#"[{"Config":"config.json","RepoTags":["x:1"],"Layers":["l1/layer.tar","l2/layer.tar"]}]"#,
    )
    .unwrap();
    let out = d.join(format!("{tag}.tar"));
    let inner = d.join(format!("inner-{tag}"));
    fs::create_dir_all(&inner).unwrap();
    for f in [
        "config.json",
        "manifest.json",
        "l1/layer.tar",
        "l2/layer.tar",
    ] {
        let dst = inner.join(f);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::copy(s.join(f), dst).unwrap();
    }
    tar_dir(&inner, &out);
    out
}

fn config(entry: &str, cmd: &str) -> String {
    format!(
        r#"{{"architecture":"amd64","os":"linux","config":{{"Entrypoint":{entry},"Cmd":{cmd},
        "Env":["PATH=/usr/local/bin:/usr/bin:/bin","BROKER_MODE=edge"],
        "ExposedPorts":{{"4222/tcp":{{}}}},"Volumes":{{"/data":{{}}}},
        "Labels":{{"org.opencontainers.image.version":"2.1.0"}}}}}}"#
    )
}

fn opts() -> Options {
    Options {
        name: None,
        version: None,
        arches: vec![],
        exec: None,
        args: None,
        read: vec![],
        write: vec![],
        net: None,
        container: vec![],
        engine_socket: None,
        split: false,
        libs: vec![],
        init: None,
        mounts: false,
        config: None,
        after: Vec::new(),
        env: Vec::new(),
        volumes: Vec::new(),
        ports: Vec::new(),
        entrypoint: None,
        cmd: None,
        hosts: Vec::new(),
        ready_port: None,
        no_image_ready_port: false,
        script_paths: false,
        serial: vec![],
        binds: vec![],
        user: None,
        memory: None,
        cpus: None,
    }
}

fn keys(d: &Path) -> (Signer, Trust) {
    let (key, public) = sign::keygen(&d.join("k"), "t").unwrap();
    let t = d.join("trust");
    fs::create_dir_all(&t).unwrap();
    fs::copy(public, t.join("k.pub")).unwrap();
    (Signer::load(&key).unwrap(), Trust::from_dir(&t).unwrap())
}

#[test]
fn static_program_behind_tini_and_an_entrypoint_script() {
    let d = scratch("static");
    let (signer, trust) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "sbin/tini", &elf(None), true);
    write(
        &base,
        "usr/local/bin/docker-entrypoint.sh",
        b"#!/bin/sh\nexec \"$@\"\n",
        true,
    );
    write(&base, "usr/local/bin/broker", &elf(None), true);
    write(&base, "etc/broker/broker.conf", b"port 4222\n", false);
    write(&base, "usr/local/bin/old-tool", b"x", false);
    write(&base, "LICENSE", b"MIT\n", false);
    // Layer 2 deletes old-tool (a whiteout) and adds nothing else.
    write(&top, "usr/local/bin/.wh.old-tool", b"", false);
    let img = save(
        &d,
        "static",
        &config(
            r#"["/sbin/tini","--","docker-entrypoint.sh"]"#,
            r#"["broker","-c","/etc/broker/broker.conf"]"#,
        ),
        &base,
        &top,
    );
    let out = d.join("broker.slot");
    let r = import(img.to_str().unwrap(), &out, &signer, &opts()).unwrap();
    assert_eq!(
        (r.name.as_str(), r.version.as_str(), r.kind.as_str()),
        ("static", "2.1.0", "static")
    );
    assert_eq!(r.arches, ["x86_64"]);
    assert!(r.manifest.contains(r#"exec = "broker""#), "{}", r.manifest);
    assert!(
        r.manifest
            .contains(r#"args = ["-c", "${SLOT_DIR}/files/etc/broker/broker.conf"]"#),
        "{}",
        r.manifest
    );
    assert!(r.manifest.contains("net = \"open\""), "{}", r.manifest);
    // Its first exposed port tells plugins `after` it that it is ready.
    assert!(r.manifest.contains("ready_port = 4222"), "{}", r.manifest);
    assert!(
        r.manifest.contains("BROKER_MODE = \"edge\""),
        "{}",
        r.manifest
    );
    assert!(!r.manifest.contains("PATH ="), "{}", r.manifest);
    assert!(r.notes.iter().any(|n| n.contains("tini")), "{:?}", r.notes);
    assert!(
        r.notes.iter().any(|n| n.contains("LICENSE")),
        "{:?}",
        r.notes
    );
    // A valid, signed package that installs.
    let p = package::inspect(&out).unwrap();
    assert!(p.signature.is_some());
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    assert_eq!(fs::read(dest.join("broker")).unwrap(), elf(None));
    assert_eq!(
        fs::read(dest.join("files/etc/broker/broker.conf")).unwrap(),
        b"port 4222\n"
    );
    assert!(dest.join("licenses/LICENSE").exists());
}

#[test]
fn musl_program_runs_with_its_interpreter_patched_to_the_bundled_loader() {
    let d = scratch("musl");
    let (signer, trust) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "lib/ld-musl-x86_64.so.1", &elf(None), true);
    write(
        &base,
        "usr/sbin/mosq",
        &elf(Some("/lib/ld-musl-x86_64.so.1")),
        true,
    );
    fs::create_dir_all(&top).unwrap();
    let img = save(
        &d,
        "musl",
        &config("null", r#"["/usr/sbin/mosq","-v"]"#),
        &base,
        &top,
    );
    let out = d.join("m.slot");
    let mut o = opts();
    o.name = Some("mosq".into());
    let r = import(img.to_str().unwrap(), &out, &signer, &o).unwrap();
    assert_eq!(r.kind, "musl");
    assert!(r.manifest.contains(r#"exec = "mosq""#), "{}", r.manifest);
    assert!(r.manifest.contains(r#"args = ["-v"]"#), "{}", r.manifest);
    assert!(
        r.manifest
            .contains(r#"LD_LIBRARY_PATH = "${SLOT_DIR}/arch/${ARCH}""#),
        "{}",
        r.manifest
    );
    assert!(
        r.manifest.contains(r#"exec_files = ["arch/${ARCH}/ld"]"#),
        "{}",
        r.manifest
    );
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    // The program itself, now asking for the loader through the work
    // folder's `.slot` link; the loader is installed executable.
    let prog = fs::read(dest.join("mosq")).unwrap();
    assert!(prog.windows(21).any(|w| w == b".slot/arch/x86_64/ld\0"));
    assert_eq!(prog.len(), elf(Some("/lib/ld-musl-x86_64.so.1")).len());
    use std::os::unix::fs::PermissionsExt;
    let mode = |p: &str| fs::metadata(dest.join(p)).unwrap().permissions().mode() & 0o777;
    assert_eq!((mode("mosq"), mode("arch/x86_64/ld")), (0o755, 0o755));

    // An interpreter field too short for the new name: run by the loader.
    let (base2, top2) = (d.join("base2"), d.join("top2"));
    write(&base2, "ld-musl.so", &elf(None), true);
    write(&base2, "usr/sbin/mosq", &elf(Some("/ld-musl.so")), true);
    fs::create_dir_all(&top2).unwrap();
    let img2 = save(
        &d,
        "musl2",
        &config("null", r#"["/usr/sbin/mosq","-v"]"#),
        &base2,
        &top2,
    );
    let r = import(img2.to_str().unwrap(), &d.join("m2.slot"), &signer, &o).unwrap();
    assert!(r.manifest.contains(r#"exec = "ld-musl""#), "{}", r.manifest);
    assert!(
        r.manifest.contains(r#"args = ["--library-path", "${SLOT_DIR}/arch/${ARCH}", "--argv0", "mosq", "${SLOT_DIR}/arch/${ARCH}/mosq", "-v"]"#),
        "{}",
        r.manifest
    );
    assert!(!r.manifest.contains("exec_files"), "{}", r.manifest);
}

#[test]
fn glibc_program_runs_with_its_interpreter_patched_to_the_bundled_loader() {
    let d = scratch("glibc");
    let (signer, trust) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "lib64/ld-linux-x86-64.so.2", &elf(None), true);
    // libc.so.6 announces the releases it implements as version nodes.
    let mut libc = elf(None);
    libc.extend(b"GLIBC_2.2.5\0GLIBC_2.34\0GLIBC_PRIVATE\0");
    write(&base, "lib/x86_64-linux-gnu/libc.so.6", &libc, false);
    // Opened at run time: NSS is bundled when present, others with --lib.
    write(
        &base,
        "lib/x86_64-linux-gnu/libnss_dns.so.2",
        &elf(None),
        false,
    );
    write(
        &base,
        "usr/lib/x86_64-linux-gnu/libplug.so",
        &elf(None),
        false,
    );
    write(
        &base,
        "etc/ssl/ca.crt",
        b"-----BEGIN CERTIFICATE-----\n",
        false,
    );
    write(
        &base,
        "fluent-bit/bin/fluent-bit",
        &elf(Some("/lib64/ld-linux-x86-64.so.2")),
        true,
    );
    fs::create_dir_all(&top).unwrap();
    let img = save(
        &d,
        "glibc",
        &config("null", r#"["/fluent-bit/bin/fluent-bit","-i","cpu"]"#).replace(
            r#""BROKER_MODE=edge""#,
            r#""BROKER_MODE=edge","SSL_CERT_FILE=/etc/ssl/ca.crt""#,
        ),
        &base,
        &top,
    );
    let out = d.join("g.slot");
    let mut o = opts();
    o.net = Some("open".into()); // no port in the image, but it serves one
    o.libs = vec!["libmissing.so".into()];
    let e = import(img.to_str().unwrap(), &out, &signer, &o)
        .err()
        .unwrap();
    assert!(e.contains("--lib libmissing.so"), "{e}");
    o.libs = vec!["libplug.so".into()];
    let r = import(img.to_str().unwrap(), &out, &signer, &o).unwrap();
    assert!(
        r.manifest
            .contains(r#"SSL_CERT_FILE = "${SLOT_DIR}/files/etc/ssl/ca.crt""#),
        "{}",
        r.manifest
    );
    assert!(r.manifest.contains("net = \"open\""), "{}", r.manifest);
    assert_eq!(r.kind, "glibc");
    assert!(
        r.manifest.contains(r#"exec = "fluent-bit""#),
        "{}",
        r.manifest
    );
    assert!(
        r.manifest.contains(r#"args = ["-i", "cpu"]"#),
        "{}",
        r.manifest
    );
    assert!(r.notes.iter().any(|n| n.contains("NSS")), "{:?}", r.notes);
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    assert!(dest.join("fluent-bit").exists() && dest.join("arch/x86_64/ld").exists());
    assert!(dest.join("arch/x86_64/libnss_dns.so.2").exists());
    assert!(dest.join("arch/x86_64/libplug.so").exists());
    assert!(dest.join("files/etc/ssl/ca.crt").exists());
}

#[test]
fn old_glibc_and_interpreted_images_are_refused_by_class() {
    let d = scratch("refuse");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(
        &base,
        "usr/bin/svc",
        &elf(Some("/lib64/ld-linux-x86-64.so.2")),
        true,
    );
    write(&base, "lib64/ld-linux-x86-64.so.2", &elf(None), true);
    let mut libc = elf(None);
    libc.extend(b"GLIBC_2.2.5\0GLIBC_2.31\0");
    write(&base, "lib64/libc.so.6", &libc, false);
    write(&base, "app/run.js", b"#!/usr/bin/env node\n", true);
    fs::create_dir_all(&top).unwrap();
    let glibc = save(&d, "glibc", &config("null", r#"["svc"]"#), &base, &top);
    let e = import(glibc.to_str().unwrap(), &d.join("a.slot"), &signer, &opts())
        .err()
        .unwrap();
    assert!(e.contains("glibc older than 2.33"), "{e}");
    let node = save(
        &d,
        "node",
        &config("null", r#"["/app/run.js"]"#),
        &base,
        &top,
    );
    let e = import(node.to_str().unwrap(), &d.join("b.slot"), &signer, &opts())
        .err()
        .unwrap();
    assert!(e.contains("interpreted"), "{e}");
    assert!(!d.join("a.slot").exists() && !d.join("b.slot").exists());
    // `node /app/run.js`: node is a program, but the real one is the
    // script tree, which the package would not carry (faz-12/04).
    write(&base, "usr/local/bin/node", &elf(None), true);
    let node2 = save(
        &d,
        "node2",
        &config("null", r#"["node","/app/run.js"]"#),
        &base,
        &top,
    );
    let e = import(node2.to_str().unwrap(), &d.join("c.slot"), &signer, &opts())
        .err()
        .unwrap();
    assert!(e.contains("script tree is not carried"), "{e}");
}

#[test]
fn interpreted_image_as_a_container_package() {
    let d = scratch("container");
    let (signer, trust) = keys(&d);
    let bin = d.join("container-run");
    write(&d, "container-run", &elf(None), true);
    let mut o = opts();
    o.container = vec![bin];
    o.args = Some(vec!["npm".into(), "start".into()]);
    let out = d.join("nr.slot");
    let r = import("nodered/node-red:4.0.5", &out, &signer, &o).unwrap();
    assert_eq!(
        (r.name.as_str(), r.version.as_str(), r.kind.as_str()),
        ("node-red", "4.0.5", "container")
    );
    assert!(
        r.manifest.contains(
            r#"args = ["--image", "docker.io/nodered/node-red:4.0.5", "--", "npm", "start"]"#
        ),
        "{}",
        r.manifest
    );
    // The socket is declared, not an argument: the runtime binds it (D-124).
    let m = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest).unwrap();
    assert_eq!(m.needs.engine.as_deref(), Some("/run/podman/podman.sock"));
    assert!(edgeslotd::manifest::validate(&d.join("slot.toml"), &m).is_empty());
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    assert!(dest.join("container-run").exists());
    // A docker save file cannot be handed to the engine.
    assert!(import(out.to_str().unwrap(), &d.join("y.slot"), &signer, &o).is_err());
    // What import-compose hands over (faz-13/02): env, named volumes,
    // entrypoint/command, service names, after and the published port.
    let mut o = opts();
    o.container = vec![d.join("container-run")];
    o.name = Some("node-red".into());
    o.env = vec![("TZ".into(), "Europe/Istanbul".into())];
    o.volumes = vec!["/data".into()];
    o.entrypoint = Some(vec!["node".into(), "red.js".into()]);
    o.hosts = vec!["mosquitto".into()];
    o.after = vec!["mosquitto".into()];
    o.ports = vec![1880];
    let r = import("nodered/node-red:4.0.5", &d.join("c.slot"), &signer, &o).unwrap();
    let m = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest).unwrap();
    let a = m.args.join(" ");
    for want in [
        "--env TZ=Europe/Istanbul",
        "--volume edgeslot-node-red-data:/data",
        "--entrypoint node --entrypoint red.js",
        "--add-host mosquitto:127.0.0.1",
    ] {
        assert!(a.contains(want), "{want}: {a}");
    }
    assert!(
        a.ends_with(" --"),
        "a new entrypoint drops the image's command: {a}"
    );
    assert_eq!(
        (m.after, m.ready_port),
        (vec!["mosquitto".to_string()], Some(1880))
    );
}

#[test]
fn split_writes_one_package_per_architecture() {
    let d = scratch("split");
    let (signer, trust) = keys(&d);
    write(&d, "x64/container-run", &elf(None), true);
    let mut arm = elf(None);
    arm[18..20].copy_from_slice(&183u16.to_le_bytes()); // EM_AARCH64
    write(&d, "a64/container-run", &arm, true);
    let mut o = opts();
    o.container = vec![d.join("x64/container-run"), d.join("a64/container-run")];
    o.split = true;
    let out = d.join("nr.slot");
    let r = import("nodered/node-red:4.0.5", &out, &signer, &o).unwrap();
    assert_eq!(r.arches, ["x86_64", "aarch64"]);
    assert_eq!(
        r.files,
        [d.join("nr-x86_64.slot"), d.join("nr-aarch64.slot")]
    );
    assert!(!out.exists());
    for (f, a) in r.files.iter().zip(&r.arches) {
        let p = package::inspect(f).unwrap();
        assert_eq!(p.arches, std::slice::from_ref(a));
        assert_eq!(p.manifest.name, "node-red");
    }
    package::extract(&r.files[0], &d.join("x"), Some("x86_64"), &trust).unwrap();
}

#[test]
fn image_layout_volumes_data_folders_and_config_paths() {
    let d = scratch("layout");
    let (signer, trust) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "bin/app", &elf(None), true);
    write(
        &base,
        "app/app.conf",
        b"store /data/x\nui /usr/share/app/ui\nstate /appdata/db\nlog /var/log/app.log\nurl http://h:1/appdata\n",
        false,
    );
    write(&base, "usr/share/app/ui/index.html", b"<html>", false);
    write(&base, "var/log/.keep", b"", false);
    // A program whose help text shows --config, with a default config.
    let mut agent = elf(None);
    agent.extend(b"usage: agent --config <file>\0");
    write(&base, "bin/agent", &agent, true);
    write(
        &base,
        "etc/agent/agent.conf",
        b"dir = \"/agentdata/q\"\n",
        false,
    );
    fs::create_dir_all(&top).unwrap();

    let img = save(
        &d,
        "layout",
        &config("null", r#"["/bin/app","-c","/app/app.conf"]"#),
        &base,
        &top,
    );
    let out = d.join("a.slot");
    let r = import(img.to_str().unwrap(), &out, &signer, &opts()).unwrap();
    assert!(
        r.manifest
            .contains(r#"work_dirs = ["vol/data", "vol/appdata"]"#),
        "{}",
        r.manifest
    );
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    let conf = fs::read_to_string(dest.join("files/app/app.conf")).unwrap();
    assert_eq!(
        conf,
        "store vol/data/x\nui .slot/files/usr/share/app/ui\nstate vol/appdata/db\nlog /var/log/app.log\nurl http://h:1/appdata\n"
    );
    assert!(dest.join("files/usr/share/app/ui/index.html").exists());

    let img = save(
        &d,
        "agent",
        &config("null", r#"["/bin/agent"]"#),
        &base,
        &top,
    );
    let out = d.join("b.slot");
    let r = import(img.to_str().unwrap(), &out, &signer, &opts()).unwrap();
    assert!(
        r.manifest
            .contains(r#"args = ["--config", "${SLOT_DIR}/files/etc/agent/agent.conf"]"#),
        "{}",
        r.manifest
    );
    assert!(r.manifest.contains(r#""vol/agentdata""#), "{}", r.manifest);
}

#[test]
fn a_port_below_1024_asks_for_low_ports_only() {
    let d = scratch("lowport");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "usr/local/bin/web", &elf(None), true);
    fs::create_dir_all(&top).unwrap();
    let cfg = config("null", r#"["web"]"#).replace("4222/tcp", "80/tcp");
    let img = save(&d, "web", &cfg, &base, &top);
    let r = import(img.to_str().unwrap(), &d.join("web.slot"), &signer, &opts()).unwrap();
    assert!(r.manifest.contains("net = \"open\""), "{}", r.manifest);
    assert!(
        r.manifest.contains("bind_low_ports = true"),
        "{}",
        r.manifest
    );
    let file = d.join("slot.toml");
    let m = edgeslotd::manifest::parse(&file, &r.manifest).unwrap();
    assert!(m.needs.bind_low_ports);
    assert!(edgeslotd::manifest::validate(&file, &m).is_empty());

    // An explicit closed network keeps the port as a note, no capability.
    let mut o = opts();
    o.net = Some("none".into());
    o.after = vec!["db".into()];
    let r = import(img.to_str().unwrap(), &d.join("web2.slot"), &signer, &o).unwrap();
    assert!(!r.manifest.contains("bind_low_ports"), "{}", r.manifest);
    // No ready_port in a network of its own; `after` as given.
    assert!(!r.manifest.contains("ready_port"), "{}", r.manifest);
    assert!(r.manifest.contains("after = [\"db\"]"), "{}", r.manifest);
    assert!(
        r.notes.iter().any(|n| n.contains("bind_low_ports")),
        "{:?}",
        r.notes
    );
}

/// The host's own dynamic `readlink`, its interpreter patched to a loader
/// in the plugin folder, under the runtime: the kernel finds the loader
/// through the work folder's `.slot` link, and the program sees itself
/// (not the loader) as /proc/self/exe.
#[test]
fn a_patched_program_runs_under_the_runtime_and_sees_itself() {
    use edgeslot_tool::import::{kind, set_interp, Kind};
    use edgeslotd::manifest::{self, Loaded};
    use edgeslotd::supervisor::{Config, RunAs, Supervisor};
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, Instant};
    let host = Path::new("/usr/bin/readlink");
    let (Ok(Kind::Glibc(interp)) | Ok(Kind::Musl(interp))) = kind(host) else {
        eprintln!("note: no dynamic /usr/bin/readlink; skipped");
        return;
    };
    let arch = package::native_arch();
    let d = scratch("patched-run");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
    let pdir = d.join("plugins/self");
    fs::create_dir_all(pdir.join(format!("arch/{arch}"))).unwrap();
    let mut prog = fs::read(host).unwrap();
    set_interp(&mut prog, &format!(".slot/arch/{arch}/ld")).unwrap();
    let exe = pdir.join("readlink");
    fs::write(&exe, &prog).unwrap();
    let ld = pdir.join(format!("arch/{arch}/ld"));
    fs::copy(fs::canonicalize(&interp).unwrap(), &ld).unwrap();
    for p in [&exe, &ld] {
        fs::set_permissions(p, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let text =
        "name = \"self\"\nversion = \"1\"\nexec = \"readlink\"\nargs = [\"/proc/self/exe\"]\n";
    let file = pdir.join("slot.toml");
    fs::write(&file, text).unwrap();
    let p = Loaded {
        manifest: manifest::parse(&file, text).unwrap(),
        file,
    };
    let root = std::os::unix::fs::MetadataExt::uid(&fs::metadata("/proc/self").unwrap()) == 0;
    let cfg = Config {
        state_dir: d.join("state"),
        stop_grace: Duration::from_millis(200),
        cgroup: false,
        run_as: if root {
            RunAs::User {
                uid: 65534,
                gid: 65534,
            }
        } else {
            RunAs::Same
        },
        ..Config::default()
    };
    let (mut sup, _) = Supervisor::new(cfg, vec![p]).unwrap();
    sup.start_all();
    let end = Instant::now() + Duration::from_secs(10);
    let log = loop {
        sup.tick();
        let log = fs::read_to_string(sup.log_path("self")).unwrap_or_default();
        if log.contains('/') {
            break log;
        }
        assert!(Instant::now() < end, "{log}\n{:?}", sup.status());
        std::thread::sleep(Duration::from_millis(5));
    };
    sup.shutdown();
    let want = std::path::absolute(&exe).unwrap();
    assert!(
        log.lines()
            .any(|l| l.trim().ends_with(want.to_str().unwrap())),
        "{log}"
    );
}

#[test]
fn a_program_that_finds_its_install_tree_keeps_its_layout() {
    let d = scratch("tree");
    let (signer, trust) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "lib/ld-musl-x86_64.so.1", &elf(None), true);
    let mut prog = elf(Some("/lib/ld-musl-x86_64.so.1"));
    prog.extend(b"\0/usr/local/lib/pgsql\0/usr/local/share/pgsql\0");
    write(&base, "usr/local/bin/pg", &prog, true);
    write(&base, "usr/local/lib/pgsql/plpgsql.so", &elf(None), false);
    write(&base, "usr/local/lib/pgsql/bitcode/x.bc", b"bc", false);
    write(
        &base,
        "usr/local/share/pgsql/timezonesets/Default",
        b"UTC 0\n",
        false,
    );
    // Not named by the program, or not its name: not carried.
    write(&base, "usr/local/share/other/x", b"x", false);
    fs::create_dir_all(&top).unwrap();
    let img = save(&d, "tree", &config("null", r#"["pg"]"#), &base, &top);
    let out = d.join("pg.slot");
    let r = import(img.to_str().unwrap(), &out, &signer, &opts()).unwrap();
    assert!(
        r.manifest
            .contains(r#"exec = "arch/${ARCH}/usr/local/bin/pg""#),
        "{}",
        r.manifest
    );
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    let a = dest.join("arch/x86_64/usr/local");
    assert!(a.join("bin/pg").is_file());
    assert!(a.join("lib/pgsql/plpgsql.so").is_file());
    assert!(a.join("share/pgsql/timezonesets/Default").is_file());
    assert!(!a.join("lib/pgsql/bitcode").exists());
    assert!(!a.join("share/other").exists());
    use std::os::unix::fs::PermissionsExt;
    let mode = fs::metadata(a.join("bin/pg")).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o755);
    let file = dest.join("slot.toml");
    let text = fs::read_to_string(&file).unwrap();
    let l = edgeslotd::manifest::Loaded {
        manifest: edgeslotd::manifest::parse(&file, &text).unwrap(),
        file,
    };
    if package::runnable_arches().contains(&"x86_64") {
        assert_eq!(l.exec_path(), a.join("bin/pg"));
    }
}

#[test]
fn an_init_command_is_packaged_next_to_its_place_in_the_image() {
    let d = scratch("init");
    let (signer, trust) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "lib/ld-musl-x86_64.so.1", &elf(None), true);
    write(
        &base,
        "usr/local/bin/db",
        &elf(Some("/lib/ld-musl-x86_64.so.1")),
        true,
    );
    write(
        &base,
        "usr/local/bin/db-init",
        &elf(Some("/lib/ld-musl-x86_64.so.1")),
        true,
    );
    write(&base, "bin/busybox", &elf(None), true);
    std::os::unix::fs::symlink("busybox", base.join("bin/sleep")).unwrap();
    fs::create_dir_all(&top).unwrap();
    let img = save(&d, "init", &config("null", r#"["db"]"#), &base, &top);
    let mut o = opts();
    o.init = Some(vec!["db-init".into(), "-D".into(), "/data".into()]);
    let out = d.join("db.slot");
    let r = import(img.to_str().unwrap(), &out, &signer, &o).unwrap();
    // The image volume /data is in the work folder; init's argument follows.
    assert!(
        r.manifest.contains(
            "[init]\nexec = \"arch/${ARCH}/usr/local/bin/db-init\"\nargs = [\"-D\", \"vol/data\"]\n"
        ),
        "{}",
        r.manifest
    );
    assert!(
        r.manifest
            .contains(r#"exec_files = ["arch/${ARCH}/ld", "arch/${ARCH}/usr/local/bin/db-init"]"#),
        "{}",
        r.manifest
    );
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    let f = dest.join("arch/x86_64/usr/local/bin/db-init");
    let data = fs::read(&f).unwrap();
    assert!(data.windows(21).any(|w| w == b".slot/arch/x86_64/ld\0"));
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(&f).unwrap().permissions().mode() & 0o777,
        0o755
    );

    // An applet of busybox: busybox is told which one.
    o.init = Some(vec!["sleep".into(), "2".into()]);
    let r = import(img.to_str().unwrap(), &d.join("bb.slot"), &signer, &o).unwrap();
    assert!(
        r.manifest
            .contains("[init]\nexec = \"arch/${ARCH}/bin/busybox\"\nargs = [\"sleep\", \"2\"]\n"),
        "{}",
        r.manifest
    );

    o.init = Some(vec!["nope".into()]);
    let e = import(img.to_str().unwrap(), &d.join("e.slot"), &signer, &o)
        .err()
        .unwrap();
    assert!(e.contains("--init nope"), "{e}");
}

#[test]
fn mounts_put_the_programs_built_in_folders_back_in_place() {
    let d = scratch("mounts");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    // The program's text names its built-in paths, as nginx's does.
    let mut prog = elf(None);
    prog.extend(
        b"\0/etc/web/web.conf\0/var/log/web/error.log\0/var/cache/web/tmp\0/run/web.pid\0\
          /var/lib/data/x\0/etc/ssl/certs/ca.pem\0"
            .iter(),
    );
    write(&base, "usr/local/bin/web", &prog, true);
    write(
        &base,
        "etc/web/web.conf",
        b"pid /run/web.pid;\nroot /usr/share/web/html;\n",
        false,
    );
    write(
        &base,
        "usr/share/web/html/index.html",
        b"<p>hi</p>\n",
        false,
    );
    std::os::unix::fs::symlink("/dev/stderr", {
        fs::create_dir_all(base.join("var/log/web")).unwrap();
        base.join("var/log/web/error.log")
    })
    .unwrap();
    // A link out of the image (cannot be carried): the folder stays a work one.
    std::os::unix::fs::symlink("/etc/passwd", {
        fs::create_dir_all(base.join("var/cache/web")).unwrap();
        base.join("var/cache/web/pw")
    })
    .unwrap();
    write(&base, "etc/ssl/certs/ca.pem", b"x", false);
    fs::create_dir_all(&top).unwrap();
    // /data is the volume: /var/lib/data is not in it, but /data/x would be.
    let img = save(&d, "web", &config("null", r#"["web"]"#), &base, &top);
    let mut o = opts();
    o.mounts = true;
    let r = import(img.to_str().unwrap(), &d.join("web.slot"), &signer, &o).unwrap();
    let file = d.join("slot.toml");
    let m = edgeslotd::manifest::parse(&file, &r.manifest).unwrap();
    assert!(
        edgeslotd::manifest::validate(&file, &m).is_empty(),
        "{}",
        r.manifest
    );
    let got: Vec<(String, String)> = m
        .mount
        .iter()
        .map(|mt| {
            let w = mt
                .source
                .clone()
                .or(mt.work.clone())
                .unwrap_or_else(|| format!("tmpfs={}", mt.tmpfs));
            (mt.target.clone(), w)
        })
        .collect();
    let want: Vec<(String, String)> = [
        ("/etc/web", "files/etc/web"),
        ("/run", "tmpfs=true"),
        ("/var/cache/web", "img/var/cache/web"),
        ("/var/lib/data", "img/var/lib/data"),
        ("/var/log/web", "files/var/log/web"),
        // Named in the config: at its own path too, not rewritten.
        ("/usr/share/web/html", "files/usr/share/web/html"),
    ]
    .iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect();
    assert_eq!(got, want, "{}", r.manifest);
    // The log link to stderr is carried, signed, in the manifest.
    let links: Vec<(&str, &str)> = m
        .link
        .iter()
        .map(|l| (l.path.as_str(), l.target.as_str()))
        .collect();
    assert_eq!(
        links,
        [("files/var/log/web/error.log", "/dev/stderr")],
        "{}",
        r.manifest
    );
    // Made at extraction (x86_64 named: the test also runs as i686).
    let dest = d.join("web-x");
    package::extract(
        &d.join("web.slot"),
        &dest,
        Some("x86_64"),
        &Trust::Keys(vec![signer.public()]),
    )
    .unwrap();
    let link = dest.join("files/var/log/web/error.log");
    assert_eq!(fs::read_link(link).unwrap(), Path::new("/dev/stderr"));
    assert_eq!(
        fs::read_to_string(dest.join("files/etc/web/web.conf")).unwrap(),
        "pid /run/web.pid;\nroot /usr/share/web/html;\n"
    );
    assert!(dest.join("files/usr/share/web/html/index.html").exists());
    // The config stays at its own path, unrewritten; /etc/ssl stays the host's.
    assert!(!r.manifest.contains("--config"), "{}", r.manifest);
    assert!(r
        .notes
        .iter()
        .any(|n| n.contains("needs a runtime running as root")));

    // Without --mounts nothing changes.
    let r = import(
        img.to_str().unwrap(),
        &d.join("web2.slot"),
        &signer,
        &opts(),
    )
    .unwrap();
    assert!(!r.manifest.contains("[[mount]]"), "{}", r.manifest);
}

#[test]
fn an_operators_config_replaces_the_images() {
    let d = scratch("config");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    let mut prog = elf(None);
    prog.extend(b"\0usage: app --config <file>\0".iter());
    write(&base, "usr/bin/app", &prog, true);
    write(&base, "etc/app/app.conf", b"outputs = []\n", false);
    fs::create_dir_all(&top).unwrap();
    let img = save(&d, "app", &config("null", r#"["app"]"#), &base, &top);
    let mine = d.join("mine.conf");
    fs::write(&mine, "outputs = [\"stdout\"]\n").unwrap();
    let extract = |slot: &Path, to: &str| {
        let dest = d.join(to);
        package::extract(slot, &dest, Some("x86_64"), &Trust::AllowUnsigned).unwrap();
        dest
    };
    // No path: the program's default config, passed with its --config.
    let mut o = opts();
    o.config = Some((mine.clone(), None));
    let r = import(img.to_str().unwrap(), &d.join("a.slot"), &signer, &o).unwrap();
    let m = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest).unwrap();
    assert_eq!(
        m.args,
        ["--config", "${SLOT_DIR}/files/etc/app/app.conf"],
        "{}",
        r.manifest
    );
    let dest = extract(&d.join("a.slot"), "a");
    assert_eq!(
        fs::read_to_string(dest.join("files/etc/app/app.conf")).unwrap(),
        "outputs = [\"stdout\"]\n"
    );
    // A path the image does not name: carried there and passed.
    o.config = Some((mine.clone(), Some("/opt/app/site.yaml".into())));
    let r = import(img.to_str().unwrap(), &d.join("b.slot"), &signer, &o).unwrap();
    assert!(
        r.manifest
            .contains("\"${SLOT_DIR}/files/opt/app/site.yaml\""),
        "{}",
        r.manifest
    );
    let dest = extract(&d.join("b.slot"), "b");
    assert!(dest.join("files/opt/app/site.yaml").exists());
    // Not an absolute path in the image: refused.
    o.config = Some((mine, Some("../x.conf".into())));
    let Err(e) = import(img.to_str().unwrap(), &d.join("c.slot"), &signer, &o) else {
        panic!("a relative path was accepted");
    };
    assert!(e.contains("absolute path"), "{e}");
}

#[test]
fn a_compose_file_becomes_one_package_per_service() {
    let d = scratch("compose");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "usr/bin/app", &elf(None), true);
    write(&base, "etc/app/app.conf", b"image = true\n", false);
    fs::create_dir_all(&top).unwrap();
    let img = save(
        &d,
        "app",
        &config("null", r#"["app","--image-default"]"#),
        &base,
        &top,
    );
    fs::write(d.join("site.conf"), "image = false\n").unwrap();
    let compose = d.join("docker-compose.yml");
    fs::write(
        &compose,
        format!(
            r#"services:
  broker:
    image: {img}
    command: app serve --port 4222
    environment:
      - BROKER_MODE=test
    ports: ["14222:4222"]
  worker_1:
    image: {img}
    depends_on:
      broker:
        condition: service_started
    volumes:
      - ./site.conf:/etc/app/app.conf:ro
      - cache:/var/cache/app
volumes:
  cache: {{}}
"#,
            img = img.display()
        ),
    )
    .unwrap();
    let out = d.join("out");
    let r = edgeslot_tool::compose::import_all(&compose, &out, &signer, &opts()).unwrap();
    assert_eq!(r.len(), 2);
    let parse =
        |i: usize| edgeslotd::manifest::parse(&d.join("slot.toml"), &r[i].1.manifest).unwrap();
    let (b, w) = (parse(0), parse(1));
    assert_eq!(b.name, "broker");
    assert_eq!(b.args, ["serve", "--port", "4222"], "{}", r[0].1.manifest);
    assert!(
        r[0].1.manifest.contains("BROKER_MODE = \"test\""),
        "{}",
        r[0].1.manifest
    );
    assert!(r[0].0.notes.iter().any(|n| n.contains("14222:4222")));
    assert_eq!(w.name, "worker-1");
    assert_eq!(w.after, ["broker"]);
    // Ready: the published port; the worker publishes none, so no
    // ready_port from the image's (4222) that it may never open.
    assert_eq!(b.ready_port, Some(4222), "{}", r[0].1.manifest);
    assert_eq!(w.ready_port, None, "{}", r[1].1.manifest);
    assert!(
        w.args.contains(&"--image-default".to_string()),
        "{}",
        r[1].1.manifest
    );
    assert!(
        r[1].1.manifest.contains("var/cache/app"),
        "{}",
        r[1].1.manifest
    );
    let dest = d.join("w");
    package::extract(
        &out.join("worker-1.slot"),
        &dest,
        Some("x86_64"),
        &Trust::AllowUnsigned,
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(dest.join("files/etc/app/app.conf")).unwrap(),
        "image = false\n"
    );
    // With --mounts: service names resolve to 127.0.0.1 in every plugin.
    let mut base = opts();
    base.mounts = true;
    let out2 = d.join("out2");
    let r = edgeslot_tool::compose::import_all(&compose, &out2, &signer, &base).unwrap();
    let w = edgeslotd::manifest::parse(&d.join("slot.toml"), &r[1].1.manifest).unwrap();
    assert!(
        w.mount
            .iter()
            .any(|m| m.target == "/etc/hosts" && m.source.as_deref() == Some("files/etc/hosts")),
        "{}",
        r[1].1.manifest
    );
    let dest = d.join("w2");
    package::extract(
        &out2.join("worker-1.slot"),
        &dest,
        Some("x86_64"),
        &Trust::AllowUnsigned,
    )
    .unwrap();
    let hosts = fs::read_to_string(dest.join("files/etc/hosts")).unwrap();
    assert!(
        hosts.contains("127.0.0.1\tlocalhost broker worker_1 worker-1"),
        "{hosts}"
    );
}

#[test]
fn mounts_put_volumes_at_their_own_path() {
    let d = scratch("volmounts");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    let mut prog = elf(None);
    prog.extend(b"\0usage: db --config /etc/db/db.conf\0".iter());
    write(&base, "usr/bin/db", &prog, true);
    write(
        &base,
        "etc/db/db.conf",
        b"data = \"/var/lib/db/data\"\nscratch = \"/data/tmp\"\n",
        false,
    );
    fs::create_dir_all(base.join("var/lib/db/data")).unwrap();
    fs::create_dir_all(base.join("data")).unwrap();
    fs::create_dir_all(&top).unwrap();
    let cfg = r#"{"architecture":"amd64","os":"linux","config":{"Entrypoint":null,
        "Cmd":["db","--config","/etc/db/db.conf"],
        "Env":["PATH=/usr/bin:/bin","DBDATA=/var/lib/db/data"],
        "Volumes":{"/var/lib/db/data":{},"/data":{}}}}"#;
    let img = save(&d, "db", cfg, &base, &top);
    let mut o = opts();
    o.mounts = true;
    let r = import(img.to_str().unwrap(), &d.join("db.slot"), &signer, &o).unwrap();
    let m = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest).unwrap();
    // Below /var: at its own path, nothing rewritten.
    assert!(
        m.mount
            .iter()
            .any(|x| x.target == "/var/lib/db/data"
                && x.work.as_deref() == Some("vol/var/lib/db/data")),
        "{}",
        r.manifest
    );
    assert_eq!(m.env["DBDATA"], "/var/lib/db/data", "{}", r.manifest);
    // A top folder of its own (/data) stays in the work folder, rewritten.
    assert!(
        !m.mount.iter().any(|x| x.target == "/data"),
        "{}",
        r.manifest
    );
    let dest = d.join("x");
    package::extract(
        &d.join("db.slot"),
        &dest,
        Some("x86_64"),
        &Trust::AllowUnsigned,
    )
    .unwrap();
    let conf = fs::read_to_string(dest.join("files/etc/db/db.conf")).unwrap();
    assert!(conf.contains("data = \"/var/lib/db/data\""), "{conf}");
    assert!(conf.contains("vol/data/tmp"), "{conf}");
    // Without --mounts: relocated as before.
    let r = import(img.to_str().unwrap(), &d.join("db2.slot"), &signer, &opts()).unwrap();
    assert!(r.manifest.contains("vol/var/lib/db/data"), "{}", r.manifest);
    assert!(!r.manifest.contains("[[mount]]"), "{}", r.manifest);
}

#[test]
fn one_service_that_cannot_be_imported_does_not_stop_the_others() {
    let d = scratch("compose-each");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "usr/bin/app", &elf(None), true);
    write(&base, "etc/app/app.conf", b"image = true\n", false);
    write(&base, "usr/local/bin/node", &elf(None), true);
    write(&base, "app/index.js", b"//\n", false);
    fs::create_dir_all(&top).unwrap();
    let app = save(&d, "app", &config("null", r#"["app"]"#), &base, &top);
    let node = save(
        &d,
        "node",
        &config("null", r#"["node","app/index.js"]"#),
        &base,
        &top,
    );
    // A config folder with one file, as mosquitto/config usually is.
    fs::create_dir_all(d.join("conf")).unwrap();
    fs::write(d.join("conf/app.conf"), "image = false\n").unwrap();
    let compose = d.join("docker-compose.yml");
    fs::write(
        &compose,
        format!(
            "services:\n  app:\n    image: {}\n    volumes:\n      - ./conf:/etc/app\n  web:\n    image: {}\n",
            app.display(),
            node.display()
        ),
    )
    .unwrap();
    let out = d.join("out");
    let r = edgeslot_tool::compose::import_each(&compose, &out, &signer, &opts()).unwrap();
    assert_eq!(r.len(), 2);
    let (sv, ok) = &r[0];
    let ok = ok.as_ref().unwrap();
    assert!(
        sv.notes
            .iter()
            .any(|n| n.contains("app.conf is carried as the config")),
        "{:?}",
        sv.notes
    );
    let dest = d.join("x");
    package::extract(
        &out.join("app.slot"),
        &dest,
        Some("x86_64"),
        &Trust::AllowUnsigned,
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(dest.join("files/etc/app/app.conf")).unwrap(),
        "image = false\n",
        "{}",
        ok.manifest
    );
    let e = r[1].1.as_ref().err().unwrap();
    assert!(
        e.starts_with("service web: ") && e.contains("script tree"),
        "{e}"
    );
    assert!(!out.join("web.slot").exists());
    // import_all still stops at the first error.
    assert!(edgeslot_tool::compose::import_all(&compose, &d.join("o2"), &signer, &opts()).is_err());
}

#[test]
fn script_defaults_that_are_volume_paths_apply_for_compose() {
    let d = scratch("script-paths");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(
        &base,
        "usr/local/bin/docker-entrypoint.sh",
        b"#!/bin/sh\n: ${DB_PATH:=/data/db.bolt}\n: ${LOG_LEVEL:=info}\n\
          [ \"$DOCKER_DB_INIT_MODE\" = setup ] && db setup\nexec \"$@\"\n",
        true,
    );
    write(&base, "usr/local/bin/db", &elf(None), true);
    fs::create_dir_all(&top).unwrap();
    let img = save(
        &d,
        "db",
        &config(r#"["docker-entrypoint.sh"]"#, r#"["db"]"#),
        &base,
        &top,
    );
    let mut o = opts();
    o.env = vec![("DOCKER_DB_INIT_MODE".into(), "setup".into())];
    // A plain import only suggests them (D-114).
    let r = import(img.to_str().unwrap(), &d.join("a.slot"), &signer, &o).unwrap();
    assert!(!r.manifest.contains("DB_PATH = "), "{}", r.manifest);
    assert_eq!(r.script_env.len(), 2, "{:?}", r.script_env);
    // import-compose applies the one in the image's volume (/data) only.
    o.script_paths = true;
    let r = import(img.to_str().unwrap(), &d.join("b.slot"), &signer, &o).unwrap();
    let m = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest).unwrap();
    assert!(
        m.env
            .get("DB_PATH")
            .is_some_and(|v| v.ends_with("/data/db.bolt")),
        "{}",
        r.manifest
    );
    assert!(!m.env.contains_key("LOG_LEVEL"), "{}", r.manifest);
    assert_eq!(
        r.script_env,
        [("LOG_LEVEL".to_string(), "info".to_string())]
    );
    assert!(
        r.notes
            .iter()
            .any(|n| n.contains("DOCKER_DB_INIT_MODE are read by the dropped entrypoint script")),
        "{:?}",
        r.notes
    );
}

#[test]
fn compose_serial_devices_become_serial_at() {
    let d = scratch("serial-at");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "usr/bin/reader", &elf(None), true);
    fs::create_dir_all(&top).unwrap();
    let img = save(&d, "reader", &config("null", r#"["reader"]"#), &base, &top);
    let mut o = opts();
    o.serial = vec![("/dev/ttyUSB0".into(), "/dev/ttyACM0".into())];
    let r = import(img.to_str().unwrap(), &d.join("a.slot"), &signer, &o).unwrap();
    let file = d.join("slot.toml");
    let m = edgeslotd::manifest::parse(&file, &r.manifest).unwrap();
    assert_eq!(m.needs.serial.len(), 1, "{}", r.manifest);
    assert_eq!(m.needs.serial[0].path, "/dev/ttyUSB0");
    assert_eq!(m.needs.serial[0].at.as_deref(), Some("/dev/ttyACM0"));
    let bad = edgeslotd::manifest::validate(&file, &m);
    assert!(bad.is_empty(), "{bad:?}\n{}", r.manifest);
}

#[test]
fn compose_limits_become_the_plugin_limits_or_the_engine_ones() {
    let d = scratch("limits");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "usr/bin/reader", &elf(None), true);
    fs::create_dir_all(&top).unwrap();
    let img = save(&d, "reader", &config("null", r#"["reader"]"#), &base, &top);
    let mut o = opts();
    o.memory = Some(256 << 20);
    o.cpus = Some(0.5);
    let r = import(img.to_str().unwrap(), &d.join("a.slot"), &signer, &o).unwrap();
    let file = d.join("slot.toml");
    let m = edgeslotd::manifest::parse(&file, &r.manifest).unwrap();
    assert_eq!(m.limits.memory_mb, Some(256), "{}", r.manifest);
    assert_eq!(m.limits.cpu_percent, Some(50));
    assert!(edgeslotd::manifest::validate(&file, &m).is_empty());
    // The container path: the engine limits the container.
    write(&d, "container-run", &elf(None), true);
    o.container = vec![d.join("container-run")];
    o.cpus = Some(2.0);
    let r = import("nodered/node-red:4.0.5", &d.join("n.slot"), &signer, &o).unwrap();
    let m = edgeslotd::manifest::parse(&file, &r.manifest).unwrap();
    let a = m.args.join(" ");
    assert!(
        a.contains("--memory 268435456") && a.contains("--cpus 2"),
        "{a}"
    );
    assert_eq!(m.limits.memory_mb, None, "{}", r.manifest);
}

#[test]
fn bound_files_and_folders_are_carried_for_the_container_path() {
    let d = scratch("container-binds");
    let (signer, trust) = keys(&d);
    write(&d, "container-run", &elf(None), true);
    write(&d, "compose/data/flows.json", b"[]", false);
    write(&d, "compose/data/lib/x.js", b"1", false);
    write(&d, "compose/app.conf", b"a=1\n", false);
    let mut o = opts();
    o.container = vec![d.join("container-run")];
    o.binds = vec![
        (d.join("compose/data"), "/data".into(), false),
        (d.join("compose/app.conf"), "/etc/app.conf".into(), true),
        (d.join("compose/missing"), "/cache".into(), false),
    ];
    let out = d.join("nr.slot");
    let r = import("nodered/node-red:4.0.5", &out, &signer, &o).unwrap();
    let a = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest)
        .unwrap()
        .args
        .join(" ");
    for want in [
        "--seed ${SLOT_DIR}/binds/0:/data",
        "--seed ${SLOT_DIR}/binds/1/app.conf:/etc/app.conf:ro",
        "--seed ${SLOT_DIR}/binds/2:/cache",
    ] {
        assert!(a.contains(want), "{want} in {a}");
    }
    assert!(
        r.notes.iter().any(|n| n.contains("carried")),
        "{:?}",
        r.notes
    );
    let dest = d.join("x");
    package::extract(&out, &dest, Some("x86_64"), &trust).unwrap();
    assert_eq!(
        fs::read_to_string(dest.join("binds/0/flows.json")).unwrap(),
        "[]"
    );
    assert_eq!(
        fs::read_to_string(dest.join("binds/0/lib/x.js")).unwrap(),
        "1"
    );
    assert_eq!(
        fs::read_to_string(dest.join("binds/1/app.conf")).unwrap(),
        "a=1\n"
    );
}

#[test]
fn serial_devices_are_declared_for_the_container_path() {
    let d = scratch("container-serial");
    let (signer, _) = keys(&d);
    write(&d, "container-run", &elf(None), true);
    let mut o = opts();
    o.container = vec![d.join("container-run")];
    o.serial = vec![("/dev/ttyUSB0".into(), "/dev/ttyACM0".into())];
    o.user = Some("1000:20".into());
    let r = import("koenkk/zigbee2mqtt:2", &d.join("z.slot"), &signer, &o).unwrap();
    let file = d.join("slot.toml");
    let m = edgeslotd::manifest::parse(&file, &r.manifest).unwrap();
    assert!(
        m.args
            .join(" ")
            .contains("--device /dev/ttyUSB0:/dev/ttyACM0")
            && m.args.join(" ").contains("--user 1000:20"),
        "{}",
        r.manifest
    );
    assert_eq!(m.needs.serial[0].at.as_deref(), Some("/dev/ttyACM0"));
    assert!(
        edgeslotd::manifest::validate(&file, &m).is_empty(),
        "{}",
        r.manifest
    );
}

#[test]
fn a_shell_that_is_busybox_is_told_its_applet() {
    let d = scratch("busybox-sh");
    let (signer, _) = keys(&d);
    let (base, top) = (d.join("base"), d.join("top"));
    write(&base, "bin/busybox", &elf(None), true);
    std::os::unix::fs::symlink("busybox", base.join("bin/sh")).unwrap();
    fs::create_dir_all(&top).unwrap();
    let img = save(
        &d,
        "sh",
        &config(r#"["/bin/sh", "-c"]"#, r#"["echo hi"]"#),
        &base,
        &top,
    );
    let r = import(img.to_str().unwrap(), &d.join("a.slot"), &signer, &opts()).unwrap();
    let m = edgeslotd::manifest::parse(&d.join("slot.toml"), &r.manifest).unwrap();
    assert_eq!(m.exec, "busybox", "{}", r.manifest);
    assert_eq!(m.args, ["sh", "-c", "echo hi"], "{}", r.manifest);
}
