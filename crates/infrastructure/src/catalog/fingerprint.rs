//! Match catalog.lock_id's sorted, ASCII-escaped JSON, not the compact wire encoding.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub(crate) fn digest(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}

fn string(text: &str, out: &mut String) {
    // serde_json supplies the JSON short escapes. Python also escapes DEL and all
    // non-ASCII codepoints, including pairs of UTF-16 surrogates for non-BMP text.
    for code in serde_json::to_string(text).unwrap().encode_utf16() {
        if code < 127 {
            out.push(code as u8 as char);
        } else {
            write!(out, "\\u{code:04x}").unwrap();
        }
    }
}

pub(crate) fn float(n: f64, out: &mut String) {
    let mut buf = ryu::Buffer::new();
    let repr = buf.format_finite(n);
    if let Some((mantissa, exponent)) = repr.split_once('e') {
        let exp: i32 = exponent.parse().unwrap();
        write!(out, "{mantissa}e{exp:+03}").unwrap();
    } else if n != 0.0 && n.abs() < 0.0001 {
        // Ryu may still use fixed notation at 1e-5.
        let digits = repr.trim_start_matches('-').trim_start_matches("0.");
        let significant = digits.trim_start_matches('0');
        let exp = digits.len() - significant.len() + 1;
        if n.is_sign_negative() {
            out.push('-');
        }
        out.push_str(&significant[..1]);
        if significant.len() > 1 {
            out.push('.');
            out.push_str(&significant[1..]);
        }
        write!(out, "e-{exp:02}").unwrap();
    } else {
        out.push_str(repr);
    }
}

fn encode(value: &Value, out: &mut String) {
    match value {
        Value::String(s) => string(s, out),
        Value::Object(map) => {
            out.push('{');
            let mut keys: Vec<_> = map.keys().collect();
            keys.sort_unstable();
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                string(key, out);
                out.push_str(": ");
                encode(&map[key], out);
            }
            out.push('}');
        }
        Value::Array(list) => {
            out.push('[');
            for (i, item) in list.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                encode(item, out);
            }
            out.push(']');
        }
        Value::Number(n) if n.is_f64() => float(n.as_f64().unwrap(), out),
        _ => write!(out, "{value}").unwrap(),
    }
}

pub(super) fn lock_id(value: &Value) -> String {
    let mut text = String::new();
    encode(value, &mut text);
    digest(text.as_bytes())
}

#[test]
fn old_lock_vectors() {
    let v = serde_json::json!({"α":"测🎉\n\u{7f}","a":[true,null,-2,1e-7,1.0,1.25]});
    assert_eq!(
        lock_id(&v),
        "793745b286c8d980975fcedcedc8673cf5125e2681fd5f8a141dd25072c23321"
    );
    let mut s = String::new();
    encode(
        &serde_json::json!([-0.0, 1e-4, -1.23e-5, 1e15, 1e16]),
        &mut s,
    );
    assert_eq!(s, "[-0.0, 0.0001, -1.23e-05, 1000000000000000.0, 1e+16]");
}
