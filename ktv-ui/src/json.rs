// Just enough JSON for what app.js sends.
#[derive(Clone, Debug, PartialEq)]
pub enum J { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }
static NULL: J = J::Null;
impl J {
    pub fn get(&self, k: &str) -> &J { if let J::Obj(o) = self { o.iter().find(|x| x.0 == k).map_or(&NULL, |x| &x.1) } else { &NULL } }
    pub fn at(&self, i: usize) -> &J { if let J::Arr(a) = self { a.get(i).unwrap_or(&NULL) } else { &NULL } }
    pub fn s(&self, k: &str) -> &str { self.get(k).str() }
    pub fn n(&self, k: &str) -> f32 { self.get(k).num() }
    pub fn str(&self) -> &str { if let J::Str(s) = self { s } else { "" } }
    pub fn num(&self) -> f32 { match self { J::Num(n) => *n as f32, J::Bool(true) => 1., _ => 0. } }
    pub fn yes(&self) -> bool { !matches!(self, J::Null | J::Bool(false)) && !matches!(self, J::Num(n) if *n == 0.) && !matches!(self, J::Str(s) if s.is_empty()) }
    pub fn list(&self) -> &[J] { if let J::Arr(a) = self { a } else { &[] } }
    pub fn parse(t: &str) -> Option<J> { let mut p = P { b: t.as_bytes(), i: 0, d: 0 }; let v = p.val()?; p.ws(); if p.i == p.b.len() { Some(v) } else { None } }
}
struct P<'a> { b: &'a [u8], i: usize, d: u8 }
impl P<'_> {
    fn ws(&mut self) { while self.i < self.b.len() && self.b[self.i] <= b' ' { self.i += 1 } }
    fn eat(&mut self, c: u8) -> bool { self.ws(); let y = self.b.get(self.i) == Some(&c); if y { self.i += 1 } y }
    fn word(&mut self, w: &str, v: J) -> Option<J> { if self.b[self.i..].starts_with(w.as_bytes()) { self.i += w.len(); Some(v) } else { None } }
    fn val(&mut self) -> Option<J> {
        self.ws(); self.d += 1; if self.d > 40 { return None } // nested deeper than anything app.js sends
        let v = match *self.b.get(self.i)? {
            b'{' => { self.i += 1; let mut o = vec![]; if !self.eat(b'}') { loop { self.ws(); let k = self.string()?; if !self.eat(b':') { return None } o.push((k, self.val()?)); if self.eat(b'}') { break } if !self.eat(b',') { return None } } } J::Obj(o) }
            b'[' => { self.i += 1; let mut a = vec![]; if !self.eat(b']') { loop { a.push(self.val()?); if self.eat(b']') { break } if !self.eat(b',') { return None } } } J::Arr(a) }
            b'"' => J::Str(self.string()?),
            b't' => self.word("true", J::Bool(true))?, b'f' => self.word("false", J::Bool(false))?, b'n' => self.word("null", J::Null)?,
            _ => { let s = self.i; while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { self.i += 1 } J::Num(std::str::from_utf8(&self.b[s..self.i]).ok()?.parse().ok()?) }
        };
        self.d -= 1; Some(v)
    }
    fn hex(&mut self) -> Option<u32> { let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?; self.i += 4; u32::from_str_radix(h, 16).ok() }
    fn string(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') { return None } self.i += 1; let mut out: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?; self.i += 1;
            match c {
                b'"' => return String::from_utf8(out).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?; self.i += 1;
                    let ch = match e { b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' | b'f' => ' ',
                        b'u' => { let mut u = self.hex()?; if (0xd800..0xdc00).contains(&u) && self.b[self.i..].starts_with(b"\\u") { self.i += 2; let l = self.hex()?; u = 0x10000 + ((u - 0xd800) << 10) + (l.wrapping_sub(0xdc00) & 0x3ff) } char::from_u32(u).unwrap_or('\u{fffd}') }
                        c => c as char };
                    out.extend(ch.encode_utf8(&mut [0; 4]).bytes());
                }
                c => out.push(c),
            }
        }
    }
}
#[test]
fn reads_what_the_page_sends() {
    let j = J::parse(r#" {"a":[1,-2.5e1,"x\"\u00e9\ud83d\ude00"],"b":{"c":true,"d":null},"e":""} "#).unwrap();
    assert_eq!((j.get("a").at(1).num(), j.get("a").at(2).str(), j.get("b").n("c"), j.get("e").yes()), (-25., "x\"é😀", 1., false));
    for bad in ["{", "[1,", "{\"a\" 1}", "\"\\u12", "tru", "1 2", "", &"[".repeat(5000)] { assert!(J::parse(bad).is_none(), "{bad}"); }
}
