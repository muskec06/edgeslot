//! Turning fixed-size little-endian records into JSON objects.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    U8,
    U16,
    U32,
    U64,
    I8,
    I16,
    I32,
    I64,
    F32,
    F64,
}

impl Ty {
    fn size(self) -> usize {
        match self {
            Ty::U8 | Ty::I8 => 1,
            Ty::U16 | Ty::I16 => 2,
            Ty::U32 | Ty::I32 | Ty::F32 => 4,
            Ty::U64 | Ty::I64 | Ty::F64 => 8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// `_` skips the bytes (padding).
    pub name: String,
    pub ty: Ty,
}

/// Parses `name:type,name:type,...`.
pub fn parse_fields(spec: &str) -> Result<Vec<Field>, String> {
    spec.split(',')
        .map(|f| {
            let (name, ty) = f
                .split_once(':')
                .ok_or(format!("field {f:?}: expected name:type"))?;
            let ty = match ty {
                "u8" => Ty::U8,
                "u16" => Ty::U16,
                "u32" => Ty::U32,
                "u64" => Ty::U64,
                "i8" => Ty::I8,
                "i16" => Ty::I16,
                "i32" => Ty::I32,
                "i64" => Ty::I64,
                "f32" => Ty::F32,
                "f64" => Ty::F64,
                t => return Err(format!("field {f:?}: unknown type {t}")),
            };
            let ok =
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !ok {
                return Err(format!("field {f:?}: name must be [A-Za-z0-9_]+"));
            }
            Ok(Field {
                name: name.into(),
                ty,
            })
        })
        .collect()
}

/// Bytes a record needs to hold all fields.
pub fn width(fields: &[Field]) -> usize {
    fields.iter().map(|f| f.ty.size()).sum()
}

fn num(v: f64) -> String {
    if v.is_finite() {
        format!("{v}")
    } else {
        "null".into()
    }
}

/// `{"name":value,...}`; fields past the end of `rec` are left out.
pub fn to_json(fields: &[Field], rec: &[u8]) -> String {
    let mut out = String::from("{");
    let mut at = 0;
    for f in fields {
        let Some(b) = rec.get(at..at + f.ty.size()) else {
            break;
        };
        at += f.ty.size();
        if f.name == "_" {
            continue;
        }
        let v = match f.ty {
            Ty::U8 => b[0].to_string(),
            Ty::I8 => (b[0] as i8).to_string(),
            Ty::U16 => u16::from_le_bytes([b[0], b[1]]).to_string(),
            Ty::I16 => i16::from_le_bytes([b[0], b[1]]).to_string(),
            Ty::U32 => u32::from_le_bytes(b.try_into().unwrap()).to_string(),
            Ty::I32 => i32::from_le_bytes(b.try_into().unwrap()).to_string(),
            Ty::U64 => u64::from_le_bytes(b.try_into().unwrap()).to_string(),
            Ty::I64 => i64::from_le_bytes(b.try_into().unwrap()).to_string(),
            Ty::F32 => num(f64::from(f32::from_le_bytes(b.try_into().unwrap()))),
            Ty::F64 => num(f64::from_le_bytes(b.try_into().unwrap())),
        };
        if out.len() > 1 {
            out.push(',');
        }
        out.push('"');
        out.push_str(&f.name);
        out.push_str("\":");
        out.push_str(&v);
    }
    out.push('}');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modbus_value_record() {
        let f = parse_fields("ts:u64,point:u32,status:u16,code:u16,value:f64").unwrap();
        assert_eq!(width(&f), 24);
        let mut r = Vec::new();
        r.extend_from_slice(&1700u64.to_le_bytes());
        r.extend_from_slice(&2u32.to_le_bytes());
        r.extend_from_slice(&0u16.to_le_bytes());
        r.extend_from_slice(&0u16.to_le_bytes());
        r.extend_from_slice(&230.5f64.to_le_bytes());
        assert_eq!(
            to_json(&f, &r),
            r#"{"ts":1700,"point":2,"status":0,"code":0,"value":230.5}"#
        );
        r[16..].copy_from_slice(&f64::NAN.to_le_bytes());
        assert!(to_json(&f, &r).ends_with(r#""value":null}"#));
    }

    #[test]
    fn padding_and_errors() {
        let f = parse_fields("_:u32,x:i16").unwrap();
        assert_eq!(to_json(&f, &[9, 9, 9, 9, 0xFF, 0xFF]), r#"{"x":-1}"#);
        assert!(parse_fields("x").is_err());
        assert!(parse_fields("x:u128").is_err());
        assert!(parse_fields("a\"b:u8").is_err());
    }
}
