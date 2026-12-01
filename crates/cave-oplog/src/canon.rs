//! The canonical encoding of an operation and its content hash.
//!
//! Defined over data, not over any library's text output, so native and wasm builds, and any serde version, give
//! the same bytes (spec `docs/superpowers/specs/2026-12-01-oplog-format-v2-design.md`, D2). The payload is parsed
//! by the strict parser here and written again in the form of RFC 8785 (JCS), restricted to what payloads use.

use crate::error::OplogError;
use sha2::{Digest, Sha256};

/// A parsed JSON value, keeping object members as a list so duplicate keys can be refused.
enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

fn bad(why: &str) -> OplogError {
    OplogError::Decode(format!("payload is not canonical JSON: {why}"))
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && matches!(self.s[self.i], b' ' | b'\t' | b'\n' | b'\r') {
            self.i += 1;
        }
    }

    fn eat(&mut self, c: u8) -> Result<(), OplogError> {
        if self.s.get(self.i) == Some(&c) {
            self.i += 1;
            Ok(())
        } else {
            Err(bad(&format!("expected {:?} at {}", c as char, self.i)))
        }
    }

    fn lit(&mut self, word: &str, v: J) -> Result<J, OplogError> {
        if self.s[self.i..].starts_with(word.as_bytes()) {
            self.i += word.len();
            Ok(v)
        } else {
            Err(bad("unknown word"))
        }
    }

    fn value(&mut self, depth: usize) -> Result<J, OplogError> {
        if depth > 64 {
            return Err(bad("nested too deeply"));
        }
        self.ws();
        match self.s.get(self.i) {
            None => Err(bad("ends early")),
            Some(b'n') => self.lit("null", J::Null),
            Some(b't') => self.lit("true", J::Bool(true)),
            Some(b'f') => self.lit("false", J::Bool(false)),
            Some(b'"') => Ok(J::Str(self.string()?)),
            Some(b'[') => {
                self.i += 1;
                let mut v = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Ok(J::Arr(v));
                }
                loop {
                    v.push(self.value(depth + 1)?);
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b']') => {
                            self.i += 1;
                            return Ok(J::Arr(v));
                        }
                        _ => return Err(bad("bad array")),
                    }
                }
            }
            Some(b'{') => {
                self.i += 1;
                let mut v: Vec<(String, J)> = Vec::new();
                self.ws();
                if self.s.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Ok(J::Obj(v));
                }
                loop {
                    self.ws();
                    let k = self.string()?;
                    if v.iter().any(|(o, _)| *o == k) {
                        return Err(bad("duplicate key"));
                    }
                    self.ws();
                    self.eat(b':')?;
                    v.push((k, self.value(depth + 1)?));
                    self.ws();
                    match self.s.get(self.i) {
                        Some(b',') => self.i += 1,
                        Some(b'}') => {
                            self.i += 1;
                            return Ok(J::Obj(v));
                        }
                        _ => return Err(bad("bad object")),
                    }
                }
            }
            Some(_) => self.number(),
        }
    }

    fn number(&mut self) -> Result<J, OplogError> {
        let start = self.i;
        while self.i < self.s.len()
            && matches!(
                self.s[self.i],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.i += 1;
        }
        let text = std::str::from_utf8(&self.s[start..self.i]).map_err(|_| bad("number"))?;
        let x: f64 = text.parse().map_err(|_| bad("number"))?;
        if !x.is_finite() {
            return Err(bad("number out of range"));
        }
        Ok(J::Num(x))
    }

    fn hex4(&mut self) -> Result<u32, OplogError> {
        let h = self
            .s
            .get(self.i..self.i + 4)
            .ok_or_else(|| bad("escape"))?;
        let t = std::str::from_utf8(h).map_err(|_| bad("escape"))?;
        self.i += 4;
        u32::from_str_radix(t, 16).map_err(|_| bad("escape"))
    }

    fn string(&mut self) -> Result<String, OplogError> {
        self.eat(b'"')?;
        let mut out = String::new();
        loop {
            let c = *self.s.get(self.i).ok_or_else(|| bad("string ends early"))?;
            self.i += 1;
            match c {
                b'"' => return Ok(out),
                b'\\' => {
                    let e = *self.s.get(self.i).ok_or_else(|| bad("escape"))?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let hi = self.hex4()?;
                            let cp = if (0xD800..0xDC00).contains(&hi) {
                                if self.s.get(self.i..self.i + 2) != Some(b"\\u") {
                                    return Err(bad("lone surrogate"));
                                }
                                self.i += 2;
                                let lo = self.hex4()?;
                                if !(0xDC00..0xE000).contains(&lo) {
                                    return Err(bad("lone surrogate"));
                                }
                                0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00)
                            } else {
                                hi
                            };
                            out.push(char::from_u32(cp).ok_or_else(|| bad("lone surrogate"))?);
                        }
                        _ => return Err(bad("escape")),
                    }
                }
                _ if c < 0x20 => return Err(bad("control character in string")),
                _ => {
                    // copy the whole UTF-8 sequence
                    let len = match c {
                        0..=0x7f => 1,
                        0xc0..=0xdf => 2,
                        0xe0..=0xef => 3,
                        _ => 4,
                    };
                    let seq = self
                        .s
                        .get(self.i - 1..self.i - 1 + len)
                        .ok_or_else(|| bad("utf-8"))?;
                    out.push_str(std::str::from_utf8(seq).map_err(|_| bad("utf-8"))?);
                    self.i += len - 1;
                }
            }
        }
    }
}

fn write_string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// A number as ECMAScript's `Number::toString` writes it (RFC 8785, 3.2.2.3), integers up to 2^53 as plain digits.
fn write_number(out: &mut String, x: f64) {
    if x == 0.0 {
        out.push('0'); // also -0
        return;
    }
    if x.fract() == 0.0 && x.abs() <= 9_007_199_254_740_992.0 {
        out.push_str(&(x as i64).to_string());
        return;
    }
    if x < 0.0 {
        out.push('-');
    }
    // the shortest digits that round-trip, from std: d.ddde<exp>
    let sci = format!("{:e}", x.abs());
    let (mant, exp) = sci.split_once('e').expect("exponent form");
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let e: i32 = exp.parse().expect("exponent");
    let k = digits.len() as i32;
    let n = e + 1;
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if n - 1 < 0 { '-' } else { '+' });
        out.push_str(&(n - 1).abs().to_string());
    }
}

fn write(out: &mut String, j: &J) {
    match j {
        J::Null => out.push_str("null"),
        J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        J::Num(x) => write_number(out, *x),
        J::Str(s) => write_string(out, s),
        J::Arr(v) => {
            out.push('[');
            for (i, x) in v.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(out, x);
            }
            out.push(']');
        }
        J::Obj(v) => {
            let mut sorted: Vec<&(String, J)> = v.iter().collect();
            // UTF-16 code unit order (RFC 8785)
            sorted.sort_by(|a, b| a.0.encode_utf16().cmp(b.0.encode_utf16()));
            out.push('{');
            for (i, (k, x)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_string(out, k);
                out.push(':');
                write(out, x);
            }
            out.push('}');
        }
    }
}

/// The canonical text of a JSON document: keys sorted, no spaces, numbers and strings in their one spelling.
/// Refuses duplicate keys, non-finite numbers, lone surrogates and anything that is not JSON.
pub fn canon_json(text: &str) -> Result<String, OplogError> {
    let mut p = Parser {
        s: text.as_bytes(),
        i: 0,
    };
    let j = p.value(0)?;
    p.ws();
    if p.i != p.s.len() {
        return Err(bad("text after the value"));
    }
    let mut out = String::with_capacity(text.len());
    write(&mut out, &j);
    Ok(out)
}

/// The bytes an operation is hashed from (`CCOP1`, then stamp, kind, target, field, payload version, payload).
pub fn op_bytes(
    actor: u64,
    clock: u64,
    kind: &str,
    target_id: &str,
    field: &str,
    pv: u32,
    payload: &str,
) -> Result<Vec<u8>, OplogError> {
    let canon = canon_json(payload)?;
    Ok(
        format!("CCOP1\n{actor}\n{clock}\n{kind}\n{target_id}\n{field}\n{pv}\n{canon}")
            .into_bytes(),
    )
}

/// SHA-256 of [`op_bytes`]: the identity of an operation.
pub fn op_hash(
    actor: u64,
    clock: u64,
    kind: &str,
    target_id: &str,
    field: &str,
    pv: u32,
    payload: &str,
) -> Result<[u8; 32], OplogError> {
    let bytes = op_bytes(actor, clock, kind, target_id, field, pv, payload)?;
    Ok(Sha256::digest(bytes).into())
}

/// Lowercase hex of bytes.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Reads 64 lowercase hex digits back into a hash.
pub fn unhex(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(out)
}

/// Adds one hash to a running set hash (256-bit addition, wrapping): order-independent.
pub fn set_add(acc: &mut [u8; 32], h: &[u8; 32]) {
    let mut carry = 0u16;
    for i in (0..32).rev() {
        let s = u16::from(acc[i]) + u16::from(h[i]) + carry;
        acc[i] = (s & 0xff) as u8;
        carry = s >> 8;
    }
}

/// Takes one hash out of a running set hash (the inverse of [`set_add`]).
pub fn set_sub(acc: &mut [u8; 32], h: &[u8; 32]) {
    let mut borrow = 0i16;
    for i in (0..32).rev() {
        let mut d = i16::from(acc[i]) - i16::from(h[i]) - borrow;
        if d < 0 {
            d += 256;
            borrow = 1;
        } else {
            borrow = 0;
        }
        acc[i] = d as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_is_canonical() {
        for (input, want) in [
            (
                r#"{"b":1,"a":[true,null,"x"]}"#,
                r#"{"a":[true,null,"x"],"b":1}"#,
            ),
            (r#"{ "v" : 1.0 }"#, r#"{"v":1}"#),
            (r#"{"v":1e0}"#, r#"{"v":1}"#),
            (r#"{"v":-0}"#, r#"{"v":0}"#),
            (
                r#"{"v":0.30000000000000004}"#,
                r#"{"v":0.30000000000000004}"#,
            ),
            (r#"{"v":1e21}"#, r#"{"v":1e+21}"#),
            (r#"{"v":1e-7}"#, r#"{"v":1e-7}"#),
            (r#"{"v":0.000001}"#, r#"{"v":0.000001}"#),
            (
                r#"{"v":123456789012345680000}"#,
                r#"{"v":123456789012345680000}"#,
            ),
            (r#"{"v":-12.5}"#, r#"{"v":-12.5}"#),
            (
                r#"{"v":"é\u0001\n\"\\\/"}"#,
                "{\"v\":\"é\\u0001\\n\\\"\\\\/\"}",
            ),
            (r#"{"v":"😀"}"#, "{\"v\":\"😀\"}"),
        ] {
            assert_eq!(canon_json(input).unwrap(), want, "{input}");
        }
        for bad in [
            r#"{"a":1,"a":2}"#,
            "{",
            "",
            "[1,]",
            r#"{"a":1} x"#,
            r#""\ud800""#,
            "01x",
            "1e999",
        ] {
            assert!(canon_json(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn keys_sort_by_utf16_units() {
        // U+FF5E (BMP) sorts after U+1F600 (surrogate pair d83d) in UTF-16 order
        let out = canon_json("{\"\u{ff5e}\":1,\"\u{1f600}\":2}").unwrap();
        assert_eq!(out, "{\"😀\":2,\"\u{ff5e}\":1}");
    }

    #[test]
    fn the_same_op_hashes_equal_however_its_payload_was_written() {
        let h = |p: &str| op_hash(7, 9, "set", "abc", "ShotDistance", 1, p).unwrap();
        let a = h(r#"{"v":{"Number":12.5},"w":1.0}"#);
        assert_eq!(a, h(r#"{ "w" : 1, "v" : { "Number" : 1.25e1 } }"#));
        assert_ne!(a, h(r#"{"v":{"Number":12.50001},"w":1}"#));
        // different pv or stamp is a different op
        assert_ne!(
            a,
            op_hash(
                7,
                9,
                "set",
                "abc",
                "ShotDistance",
                2,
                r#"{"v":{"Number":12.5},"w":1}"#
            )
            .unwrap()
        );
        assert_ne!(
            a,
            op_hash(
                7,
                10,
                "set",
                "abc",
                "ShotDistance",
                1,
                r#"{"v":{"Number":12.5},"w":1}"#
            )
            .unwrap()
        );
    }

    #[test]
    fn known_answers_never_change() {
        // frozen on 2026-12-01, computed outside this code with `shasum -a 256` on the byte strings in the spec:
        // if one of these changes, the format changed
        let id1 = "00000000000000000000000000000001";
        assert_eq!(
            hex(&Sha256::digest(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let cases = [
            (
                op_hash(1, 1, "create", id1, "", 1, r#"{ "k" : "Station" }"#),
                "435884c4b7ba8648f739d271b6fb2d708b606f61bce357f0658eec591886b8c2",
            ),
            (
                op_hash(
                    u64::MAX,
                    7,
                    "set",
                    "00000000000000000000000000000002",
                    "ShotDistance",
                    1,
                    r#"{"v":{"Number":1.25e1}}"#,
                ),
                "1977525678fea4b738b9fcedb46e9aa0ff77de22614a6c5362ef39d7deb72ea1",
            ),
            (
                op_hash(
                    2,
                    3,
                    "remove",
                    "0000000000000000000000000000ffff",
                    "",
                    1,
                    r#"{"k":"Shot"}"#,
                ),
                "2c8b7b3926008ae951bb779b4b3ef54a5b7dfeec7946bdbcf9d4c740d38565b3",
            ),
        ];
        for (got, want) in cases {
            assert_eq!(hex(&got.unwrap()), want);
        }
    }

    #[test]
    fn set_hash_is_order_independent_and_reversible() {
        let hs: Vec<[u8; 32]> = (0..200u32)
            .map(|i| op_hash(1, u64::from(i), "set", "x", "F", 1, "{}").unwrap())
            .collect();
        let mut a = [0u8; 32];
        for h in &hs {
            set_add(&mut a, h);
        }
        let mut b = [0u8; 32];
        for h in hs.iter().rev() {
            set_add(&mut b, h);
        }
        assert_eq!(a, b);
        for h in &hs {
            set_sub(&mut a, h);
        }
        assert_eq!(a, [0u8; 32]);
        assert_eq!(unhex(&hex(&hs[3])), Some(hs[3]));
    }
}
