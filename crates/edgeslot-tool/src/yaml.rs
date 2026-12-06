//! The YAML a docker-compose file uses, read into a JSON value (faz-10/03):
//! block mappings and sequences by indentation, plain and quoted scalars,
//! flow sequences (`[a, "b"]`) and empty flow mappings, comments. Anchors,
//! tags, multi-line scalars (`|`, `>`) and multiple documents are refused
//! with the line they are on. Scalars stay strings (compose reads most of
//! them as strings anyway); `null`/`~`/empty become null.

use serde_json::{Map, Value};

struct Line<'a> {
    no: usize,
    indent: usize,
    text: &'a str,
}

/// Parses `src`; errors name the line.
pub fn parse(src: &str) -> Result<Value, String> {
    let mut lines = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let no = i + 1;
        if raw.contains('\t') && raw.trim_start().len() != raw.trim_start_matches('\t').len() {
            return Err(format!("line {no}: tab in indentation"));
        }
        let text = strip_comment(raw).trim_end();
        let body = text.trim_start();
        if body.is_empty() {
            continue;
        }
        if body == "---" && lines.is_empty() {
            continue;
        }
        if body == "---" || body == "..." {
            return Err(format!("line {no}: more than one document"));
        }
        lines.push(Line {
            no,
            indent: text.len() - body.len(),
            text: body,
        });
    }
    if lines.is_empty() {
        return Ok(Value::Null);
    }
    let mut pos = 0;
    let v = block(&lines, &mut pos, lines[0].indent)?;
    if pos < lines.len() {
        return Err(format!("line {}: unexpected indentation", lines[pos].no));
    }
    Ok(v)
}

/// `#` starts a comment outside quotes, at the start or after a space.
fn strip_comment(s: &str) -> &str {
    let (mut single, mut double) = (false, false);
    let b = s.as_bytes();
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'\'' if !double => single = !single,
            b'"' if !single => double = !double,
            b'#' if !single && !double && (i == 0 || b[i - 1] == b' ') => return &s[..i],
            _ => {}
        }
    }
    s
}

fn block(lines: &[Line], pos: &mut usize, indent: usize) -> Result<Value, String> {
    if lines[*pos].text == "-" || lines[*pos].text.starts_with("- ") {
        sequence(lines, pos, indent)
    } else {
        mapping(lines, pos, indent)
    }
}

fn sequence(lines: &[Line], pos: &mut usize, indent: usize) -> Result<Value, String> {
    let mut out = Vec::new();
    while *pos < lines.len() && lines[*pos].indent == indent {
        let l = &lines[*pos];
        // A key at this indentation ends a list sitting at its key's level.
        let Some(rest) = l
            .text
            .strip_prefix('-')
            .filter(|r| r.is_empty() || r.starts_with(' '))
        else {
            break;
        };
        let rest = rest.trim_start();
        if rest.is_empty() {
            *pos += 1;
            if *pos < lines.len() && lines[*pos].indent > indent {
                let inner = lines[*pos].indent;
                out.push(block(lines, pos, inner)?);
            } else {
                out.push(Value::Null);
            }
            continue;
        }
        if key_of(rest).is_some() {
            // `- key: value` starts a mapping indented past the dash.
            let inner = indent + (l.text.len() - rest.len());
            let mut first = vec![Line {
                no: l.no,
                indent: inner,
                text: rest,
            }];
            *pos += 1;
            while *pos < lines.len() && lines[*pos].indent >= inner {
                first.push(Line {
                    no: lines[*pos].no,
                    indent: lines[*pos].indent,
                    text: lines[*pos].text,
                });
                *pos += 1;
            }
            let mut p = 0;
            out.push(mapping(&first, &mut p, inner)?);
            if p < first.len() {
                return Err(format!("line {}: unexpected indentation", first[p].no));
            }
            continue;
        }
        out.push(scalar(rest, l.no)?);
        *pos += 1;
    }
    Ok(Value::Array(out))
}

fn mapping(lines: &[Line], pos: &mut usize, indent: usize) -> Result<Value, String> {
    let mut out = Map::new();
    while *pos < lines.len() && lines[*pos].indent == indent {
        let l = &lines[*pos];
        let Some((key, rest)) = key_of(l.text) else {
            return Err(format!("line {}: expected `key: value`", l.no));
        };
        let key = unquote(key, l.no)?;
        *pos += 1;
        let v = if rest.is_empty() {
            match lines.get(*pos) {
                Some(n) if n.indent > indent => block(lines, pos, n.indent)?,
                // A list may sit at the key's own indentation.
                Some(n) if n.indent == indent && (n.text == "-" || n.text.starts_with("- ")) => {
                    sequence(lines, pos, indent)?
                }
                _ => Value::Null,
            }
        } else {
            scalar(rest, l.no)?
        };
        if out.insert(key.clone(), v).is_some() {
            return Err(format!("line {}: key `{key}` twice", l.no));
        }
    }
    Ok(Value::Object(out))
}

/// `key: rest` (rest trimmed), the colon outside quotes and followed by a
/// space or the end of the line.
fn key_of(s: &str) -> Option<(&str, &str)> {
    let b = s.as_bytes();
    let (mut single, mut double) = (false, false);
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'\'' if !double => single = !single,
            b'"' if !single => double = !double,
            b'[' | b'{' if i == 0 => return None,
            b':' if !single && !double && (i + 1 == b.len() || b[i + 1] == b' ') => {
                let k = s[..i].trim();
                return (!k.is_empty()).then(|| (k, s[i + 1..].trim()));
            }
            _ => {}
        }
    }
    None
}

fn scalar(s: &str, no: usize) -> Result<Value, String> {
    let s = s.trim();
    if s.starts_with(['&', '*', '!']) {
        return Err(format!(
            "line {no}: anchors, aliases and tags are not supported"
        ));
    }
    if s == "|" || s == ">" || s.starts_with("|-") || s.starts_with(">-") || s == "|+" {
        return Err(format!("line {no}: multi-line scalars are not supported"));
    }
    if let Some(inner) = s.strip_prefix('[') {
        let inner = inner
            .strip_suffix(']')
            .ok_or(format!("line {no}: a flow list must end on its line"))?;
        let mut out = Vec::new();
        for item in split_flow(inner) {
            let item = item.trim();
            if !item.is_empty() {
                out.push(scalar(item, no)?);
            }
        }
        return Ok(Value::Array(out));
    }
    if s.starts_with('{') {
        return if s
            .trim_start_matches('{')
            .trim_end_matches('}')
            .trim()
            .is_empty()
        {
            Ok(Value::Object(Map::new()))
        } else {
            Err(format!("line {no}: flow mappings are not supported"))
        };
    }
    if s == "~" || s == "null" || s.is_empty() {
        return Ok(Value::Null);
    }
    Ok(Value::String(unquote(s, no)?))
}

/// Splits a flow list's inside on commas outside quotes.
fn split_flow(s: &str) -> Vec<&str> {
    let (mut out, mut start) = (Vec::new(), 0);
    let (mut single, mut double) = (false, false);
    for (i, c) in s.char_indices() {
        match c {
            '\'' if !double => single = !single,
            '"' if !single => double = !double,
            ',' if !single && !double => {
                out.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(&s[start..]);
    out
}

fn unquote(s: &str, no: usize) -> Result<String, String> {
    if let Some(inner) = s.strip_prefix('"') {
        let inner = inner
            .strip_suffix('"')
            .ok_or(format!("line {no}: unterminated string"))?;
        let mut out = String::new();
        let mut it = inner.chars();
        while let Some(c) = it.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            match it.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(c @ ('"' | '\\' | '/')) => out.push(c),
                Some(c) => return Err(format!("line {no}: escape \\{c} is not supported")),
                None => return Err(format!("line {no}: unterminated string")),
            }
        }
        return Ok(out);
    }
    if let Some(inner) = s.strip_prefix('\'') {
        let inner = inner
            .strip_suffix('\'')
            .ok_or(format!("line {no}: unterminated string"))?;
        return Ok(inner.replace("''", "'"));
    }
    Ok(s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_compose_file() {
        let src = r#"
# a comment
version: "3.8"
services:
  broker:
    image: eclipse-mosquitto:2   # trailing comment
    command: ["mosquitto", "-p", '1883']
    ports:
      - "1883:1883"
    environment:
      - TZ=UTC
      - URL=http://x#y
  telegraf:
    image: telegraf:1.32
    depends_on:
    - broker
    environment:
      MODE: edge
      EMPTY:
    volumes:
      - ./telegraf.conf:/etc/telegraf/telegraf.conf:ro
      - type: volume
        source: data
        target: /var/lib/x
volumes:
  data: {}
"#;
        let v = parse(src).unwrap();
        assert_eq!(v["version"], "3.8");
        let b = &v["services"]["broker"];
        assert_eq!(b["image"], "eclipse-mosquitto:2");
        assert_eq!(b["command"], json!(["mosquitto", "-p", "1883"]));
        assert_eq!(b["ports"], json!(["1883:1883"]));
        assert_eq!(b["environment"], json!(["TZ=UTC", "URL=http://x#y"]));
        let t = &v["services"]["telegraf"];
        assert_eq!(t["depends_on"], json!(["broker"]));
        assert_eq!(t["environment"], json!({"MODE": "edge", "EMPTY": null}));
        assert_eq!(
            t["volumes"][0],
            "./telegraf.conf:/etc/telegraf/telegraf.conf:ro"
        );
        assert_eq!(
            t["volumes"][1],
            json!({"type": "volume", "source": "data", "target": "/var/lib/x"})
        );
        assert_eq!(v["volumes"]["data"], json!({}));
    }

    #[test]
    fn unsupported_yaml_names_the_line() {
        for (src, want) in [
            ("a: &x 1\n", "line 1: anchors"),
            ("a:\n  b: |\n    text\n", "line 2: multi-line"),
            ("a: 1\na: 2\n", "line 2: key `a` twice"),
            ("a: 1\n---\nb: 2\n", "line 2: more than one document"),
            ("a: {b: 1}\n", "line 1: flow mappings"),
            ("a:\n  b: 1\n c: 2\n", "line 3"),
        ] {
            let e = parse(src).unwrap_err();
            assert!(e.contains(want), "{src:?}: {e}");
        }
    }
}
