//! Delta downloads (faz-6/02, D-085): a package is cut into content-defined
//! chunks (a gear rolling hash, so an insertion moves only the chunks around
//! it); the repository keeps the list next to the package
//! (`pkgs/<file>.chunks`), the agent keeps one per cached package
//! (`<sha256>.chunks`). A new version is assembled from chunks the cache
//! already has plus HTTP byte ranges for the rest; the result is still
//! checked against the signed index (size, SHA-256) and the package
//! signature, so the lists need no signature of their own: a wrong list only
//! costs a full download.
//!
//! List format (text): `edgeslot-chunks 1 <total bytes>`, then one
//! `<sha256 hex> <length>` line per chunk, in file order.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use edgeslotd::sha256::{self, Sha256};

const MIN: usize = 16 << 10;
const MAX: usize = 256 << 10;
/// 16 bits: a cut on average every 64 KiB past MIN.
const MASK: u64 = (1 << 16) - 1;
const HEADER: &str = "edgeslot-chunks 1";

/// Missing ranges closer than this are fetched as one (fewer requests).
const MERGE_GAP: u64 = 32 << 10;
/// With more than this share of the bytes missing, download the whole file.
const MAX_MISSING_PERCENT: u64 = 70;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chunk {
    pub sha256: String,
    pub len: u64,
}

fn gear() -> [u64; 256] {
    // splitmix64 from a fixed seed: the same table in every build.
    let mut t = [0u64; 256];
    let mut x: u64 = 0x6564_6765_736c_6f74; // "edgeslot"
    for v in t.iter_mut() {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        *v = z ^ (z >> 31);
    }
    t
}

/// The chunks of everything `r` yields.
pub fn chunks(mut r: impl Read) -> io::Result<Vec<Chunk>> {
    let g = gear();
    let mut out = Vec::new();
    let mut buf = vec![0u8; 64 << 10];
    let mut cur = Sha256::default();
    let (mut len, mut h) = (0usize, 0u64);
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let mut start = 0;
        for (i, &b) in buf[..n].iter().enumerate() {
            len += 1;
            h = (h << 1).wrapping_add(g[b as usize]);
            if (len >= MIN && h & MASK == 0) || len >= MAX {
                cur.update(&buf[start..=i]);
                let done = std::mem::take(&mut cur);
                out.push(Chunk {
                    sha256: sha256::hex(&done.finish()),
                    len: len as u64,
                });
                start = i + 1;
                len = 0;
                h = 0;
            }
        }
        cur.update(&buf[start..n]);
    }
    if len > 0 {
        out.push(Chunk {
            sha256: sha256::hex(&cur.finish()),
            len: len as u64,
        });
    }
    Ok(out)
}

pub fn render(list: &[Chunk]) -> String {
    let total: u64 = list.iter().map(|c| c.len).sum();
    let mut s = format!("{HEADER} {total}\n");
    for c in list {
        s += &format!("{} {}\n", c.sha256, c.len);
    }
    s
}

/// Parses a list; `size` is the file length it must add up to.
pub fn parse(text: &str, size: u64) -> Result<Vec<Chunk>, String> {
    let mut lines = text.lines();
    let total = lines
        .next()
        .and_then(|l| l.strip_prefix(HEADER))
        .and_then(|t| t.trim().parse::<u64>().ok())
        .ok_or("not a chunk list")?;
    let mut out = Vec::new();
    for l in lines {
        let (h, n) = l.split_once(' ').ok_or("bad chunk line")?;
        let len: u64 = n.parse().map_err(|_| "bad chunk length")?;
        if h.len() != 64
            || !h.bytes().all(|b| b.is_ascii_hexdigit())
            || len == 0
            || len > MAX as u64
        {
            return Err("bad chunk line".into());
        }
        out.push(Chunk {
            sha256: h.to_string(),
            len,
        });
    }
    let sum: u64 = out.iter().map(|c| c.len).sum();
    if sum != total || total != size {
        return Err(format!("chunk list covers {sum} of {size} bytes"));
    }
    Ok(out)
}

/// Writes `<file>.chunks` next to `file` (the repository side).
pub fn write_list_for(file: &Path, list_path: &Path) -> Result<(), String> {
    let f = fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let list = chunks(io::BufReader::new(f)).map_err(|e| format!("{}: {e}", file.display()))?;
    crate::fetch::write_atomic(list_path, render(&list).as_bytes())
}

/// Where each chunk the cache holds can be read: sha256 -> (file, offset, len).
pub fn local_chunks(cache: &Path) -> HashMap<String, (PathBuf, u64, u64)> {
    let mut map = HashMap::new();
    let Ok(rd) = fs::read_dir(cache) else {
        return map;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.extension().and_then(|e| e.to_str()) != Some("chunks") {
            continue;
        }
        let slot = p.with_extension("slot");
        let (Ok(text), Ok(meta)) = (fs::read_to_string(&p), fs::metadata(&slot)) else {
            continue;
        };
        let Ok(list) = parse(&text, meta.len()) else {
            continue;
        };
        let mut off = 0;
        for c in list {
            map.entry(c.sha256).or_insert((slot.clone(), off, c.len));
            off += c.len;
        }
    }
    map
}

/// What assembling a file from `list` needs: per chunk, a local source or
/// a byte range of the remote file.
pub enum Piece {
    Local(PathBuf, u64, u64),
    Remote(u64, u64),
}

/// Pieces in file order (adjacent and near remote ranges merged) and the
/// remote byte count, or None when so much is missing that a whole download
/// is simpler.
pub fn plan(
    list: &[Chunk],
    have: &HashMap<String, (PathBuf, u64, u64)>,
) -> Option<(Vec<Piece>, u64)> {
    let total: u64 = list.iter().map(|c| c.len).sum();
    let mut pieces: Vec<Piece> = Vec::new();
    let mut off = 0;
    for c in list {
        match have.get(&c.sha256) {
            Some((f, o, n)) if *n == c.len => pieces.push(Piece::Local(f.clone(), *o, *n)),
            _ => match pieces.last_mut() {
                Some(Piece::Remote(s, e)) if *e == off => *e = off + c.len,
                _ => pieces.push(Piece::Remote(off, off + c.len)),
            },
        }
        off += c.len;
    }
    // Fetch a short local stretch between two remote ranges remotely too.
    let mut merged: Vec<Piece> = Vec::new();
    let mut i = 0;
    while i < pieces.len() {
        if let (
            Some(Piece::Remote(_, e)),
            Some(Piece::Local(_, _, n)),
            Some(Piece::Remote(s2, e2)),
        ) = (merged.last(), pieces.get(i), pieces.get(i + 1))
        {
            if *n <= MERGE_GAP && *e + n == *s2 {
                let e2 = *e2;
                if let Some(Piece::Remote(_, e)) = merged.last_mut() {
                    *e = e2;
                }
                i += 2;
                continue;
            }
        }
        merged.push(match &pieces[i] {
            Piece::Local(f, o, n) => Piece::Local(f.clone(), *o, *n),
            Piece::Remote(s, e) => Piece::Remote(*s, *e),
        });
        i += 1;
    }
    let remote: u64 = merged
        .iter()
        .map(|p| match p {
            Piece::Remote(s, e) => e - s,
            Piece::Local(..) => 0,
        })
        .sum();
    (total > 0 && remote * 100 <= total * MAX_MISSING_PERCENT).then_some((merged, remote))
}

/// Writes the file `pieces` describe to `out`; `remote(start, end, sink)`
/// fetches a byte range. Returns the bytes fetched.
pub fn assemble(
    pieces: &[Piece],
    out: &mut fs::File,
    remote: &mut dyn FnMut(u64, u64, &mut dyn Write) -> io::Result<u64>,
) -> io::Result<u64> {
    let mut fetched = 0;
    let mut buf = vec![0u8; 64 << 10];
    for p in pieces {
        match p {
            Piece::Local(f, o, n) => {
                let mut src = fs::File::open(f)?;
                src.seek(SeekFrom::Start(*o))?;
                let mut left = *n;
                while left > 0 {
                    let k = buf.len().min(left as usize);
                    src.read_exact(&mut buf[..k])?;
                    out.write_all(&buf[..k])?;
                    left -= k as u64;
                }
            }
            Piece::Remote(s, e) => {
                let got = remote(*s, *e, out)?;
                if got != e - s {
                    return Err(io::Error::other(format!("range {s}-{e}: got {got} bytes")));
                }
                fetched += got;
            }
        }
    }
    out.flush()?;
    Ok(fetched)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(seed: u64, n: usize) -> Vec<u8> {
        let mut x = seed;
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                x as u8
            })
            .collect()
    }

    #[test]
    fn chunks_are_content_defined() {
        let a = data(1, 3 << 20);
        let ca = chunks(&a[..]).unwrap();
        assert_eq!(ca.iter().map(|c| c.len).sum::<u64>(), a.len() as u64);
        assert!(ca.iter().all(|c| c.len <= MAX as u64));
        assert!(ca.len() > 20 && ca.len() < 100, "{} chunks", ca.len());
        // Bytes inserted near the start change only the chunks around them.
        let mut b = a[..1000].to_vec();
        b.extend(b"inserted");
        b.extend(&a[1000..]);
        let cb = chunks(&b[..]).unwrap();
        let shared = cb.iter().filter(|c| ca.contains(c)).count();
        assert!(shared + 3 >= ca.len(), "{shared} of {}", ca.len());
        // Text round trip.
        assert_eq!(parse(&render(&ca), a.len() as u64).unwrap(), ca);
        assert!(parse(&render(&ca), a.len() as u64 + 1).is_err());
    }

    #[test]
    fn plan_reuses_local_chunks_and_merges_ranges() {
        let d = std::env::temp_dir().join(format!("es-delta-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        let old = data(2, 2 << 20);
        let mut new = old.clone();
        new[1 << 20] ^= 0xff; // one byte changed in the middle
        fs::write(d.join("aa.slot"), &old).unwrap();
        fs::write(d.join("aa.chunks"), render(&chunks(&old[..]).unwrap())).unwrap();
        let list = chunks(&new[..]).unwrap();
        let have = local_chunks(&d);
        let (pieces, remote) = plan(&list, &have).unwrap();
        assert!(remote > 0 && remote <= 2 * MAX as u64, "{remote}");
        let mut out = fs::File::create(d.join("new")).unwrap();
        let fetched = assemble(&pieces, &mut out, &mut |s, e, w| {
            w.write_all(&new[s as usize..e as usize])?;
            Ok(e - s)
        })
        .unwrap();
        assert_eq!(fetched, remote);
        assert_eq!(fs::read(d.join("new")).unwrap(), new);
        // Nothing in common: no plan, a whole download instead.
        assert!(plan(&chunks(&data(3, 1 << 20)[..]).unwrap(), &have).is_none());
    }
}
