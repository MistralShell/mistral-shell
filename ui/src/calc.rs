//! Spotlight calculator and unit converter (pure Rust, no eval).

/// Evaluate a math expression like "2+2*3", "(4^2)/3", "sqrt(16)", "15%*200".
/// Returns None when the text is not a calculation.
pub fn calculate(input: &str) -> Option<f64> {
    let src: String = input.trim().replace(',', ".").replace('×', "*").replace('÷', "/").to_lowercase();
    if src.is_empty() || !src.chars().any(|c| c.is_ascii_digit() || src.contains("pi")) {
        return None;
    }
    // A bare number is not a calculation.
    if src.parse::<f64>().is_ok() {
        return None;
    }
    let mut p = Parser { s: src.as_bytes(), i: 0 };
    let v = p.expr()?;
    p.ws();
    (p.i == p.s.len() && v.is_finite()).then_some(v)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
}

impl Parser<'_> {
    fn ws(&mut self) {
        while self.i < self.s.len() && self.s[self.i] == b' ' {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<u8> {
        self.ws();
        self.s.get(self.i).copied()
    }
    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(c) = self.peek() {
            match c {
                b'+' => { self.i += 1; v += self.term()?; }
                b'-' => { self.i += 1; v -= self.term()?; }
                _ => break,
            }
        }
        Some(v)
    }
    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        while let Some(c) = self.peek() {
            match c {
                b'*' => { self.i += 1; v *= self.power()?; }
                b'/' => { self.i += 1; v /= self.power()?; }
                _ => break,
            }
        }
        Some(v)
    }
    fn power(&mut self) -> Option<f64> {
        let base = self.unary()?;
        if self.peek() == Some(b'^') {
            self.i += 1;
            let e = self.power()?; // right-assoc
            return Some(base.powf(e));
        }
        Some(base)
    }
    fn unary(&mut self) -> Option<f64> {
        match self.peek()? {
            b'-' => { self.i += 1; Some(-self.unary()?) }
            b'+' => { self.i += 1; self.unary() }
            _ => self.postfix(),
        }
    }
    fn postfix(&mut self) -> Option<f64> {
        let mut v = self.atom()?;
        if self.peek() == Some(b'%') {
            self.i += 1;
            v /= 100.0;
        }
        Some(v)
    }
    fn atom(&mut self) -> Option<f64> {
        let c = self.peek()?;
        if c == b'(' {
            self.i += 1;
            let v = self.expr()?;
            if self.peek() != Some(b')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        if c.is_ascii_digit() || c == b'.' {
            let start = self.i;
            while self.i < self.s.len() && (self.s[self.i].is_ascii_digit() || self.s[self.i] == b'.') {
                self.i += 1;
            }
            return std::str::from_utf8(&self.s[start..self.i]).ok()?.parse().ok();
        }
        if c.is_ascii_alphabetic() {
            let start = self.i;
            while self.i < self.s.len() && self.s[self.i].is_ascii_alphabetic() {
                self.i += 1;
            }
            let name = std::str::from_utf8(&self.s[start..self.i]).ok()?;
            match name {
                "pi" => return Some(std::f64::consts::PI),
                "e" => return Some(std::f64::consts::E),
                _ => {}
            }
            let arg = self.atom()?;
            return Some(match name {
                "sqrt" | "pierw" => arg.sqrt(),
                "sin" => arg.to_radians().sin(),
                "cos" => arg.to_radians().cos(),
                "tan" | "tg" => arg.to_radians().tan(),
                "log" => arg.log10(),
                "ln" => arg.ln(),
                "abs" => arg.abs(),
                "round" => arg.round(),
                _ => return None,
            });
        }
        None
    }
}

/// Nice number text: no float noise, Polish decimal comma.
pub fn format_number(v: f64) -> String {
    let mut s = format!("{:.10}", v);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    if s == "-0" {
        s = "0".into();
    }
    if crate::i18n::is_polish() {
        s = s.replace('.', ",");
    }
    s
}

// ---------- units ----------

/// (names, kind, factor to the base unit)
const UNITS: &[(&[&str], &str, f64)] = &[
    (&["mm"], "len", 0.001),
    (&["cm"], "len", 0.01),
    (&["m", "metr", "metry", "metrów"], "len", 1.0),
    (&["km"], "len", 1000.0),
    (&["in", "inch", "cal", "cale"], "len", 0.0254),
    (&["ft", "feet", "stopa", "stopy"], "len", 0.3048),
    (&["yd"], "len", 0.9144),
    (&["mi", "mile", "mila", "mil"], "len", 1609.344),
    (&["g"], "mass", 0.001),
    (&["kg"], "mass", 1.0),
    (&["t", "ton"], "mass", 1000.0),
    (&["lb", "lbs", "funt", "funty"], "mass", 0.45359237),
    (&["oz"], "mass", 0.028349523125),
    (&["ml"], "vol", 0.001),
    (&["l", "litr", "litry"], "vol", 1.0),
    (&["gal"], "vol", 3.785411784),
    (&["b", "bajt", "byte"], "data", 1.0),
    (&["kb"], "data", 1024.0),
    (&["mb"], "data", 1048576.0),
    (&["gb"], "data", 1073741824.0),
    (&["tb"], "data", 1099511627776.0),
    (&["s", "sek"], "time", 1.0),
    (&["min"], "time", 60.0),
    (&["h", "godz"], "time", 3600.0),
    (&["d", "dni", "dzień", "days"], "time", 86400.0),
    (&["kmh", "km/h"], "speed", 1.0 / 3.6),
    (&["mph"], "speed", 0.44704),
    (&["ms", "m/s"], "speed", 1.0),
];

fn unit(name: &str) -> Option<(&'static str, f64, &'static str)> {
    UNITS.iter().find(|(n, ..)| n.contains(&name)).map(|(n, k, f)| (*k, *f, n[0]))
}

/// "10 km to mi", "5 kg w lb", "100 c na f" → (value, unit) text
pub fn convert(input: &str) -> Option<String> {
    let s = input.trim().to_lowercase().replace(',', ".");
    let words: Vec<&str> = s.split_whitespace().collect();
    // number + unit may be glued: "10km"
    let (num, from, to) = match words.as_slice() {
        [n, f, sep, t] if ["to", "w", "na", "in", "->", "="].contains(sep) => (n.to_string(), f.to_string(), t.to_string()),
        [nf, sep, t] if ["to", "w", "na", "in", "->", "="].contains(sep) => {
            let split = nf.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-'))?;
            (nf[..split].to_string(), nf[split..].to_string(), t.to_string())
        }
        _ => return None,
    };
    let v: f64 = num.parse().ok()?;
    let temp = |u: &str| match u {
        "c" | "°c" | "celsius" => Some('c'),
        "f" | "°f" | "fahrenheit" => Some('f'),
        "k" | "kelvin" => Some('k'),
        _ => None,
    };
    if let (Some(a), Some(b)) = (temp(&from), temp(&to)) {
        let c = match a { 'c' => v, 'f' => (v - 32.0) * 5.0 / 9.0, _ => v - 273.15 };
        let r = match b { 'c' => c, 'f' => c * 9.0 / 5.0 + 32.0, _ => c + 273.15 };
        let sym = match b { 'c' => "°C", 'f' => "°F", _ => "K" };
        return Some(format!("{} {}", format_number((r * 100.0).round() / 100.0), sym));
    }
    let (k1, f1, _) = unit(&from)?;
    let (k2, f2, name2) = unit(&to)?;
    if k1 != k2 {
        return None;
    }
    let r = v * f1 / f2;
    let rounded = if r.abs() >= 1.0 { (r * 1000.0).round() / 1000.0 } else { (r * 1e6).round() / 1e6 };
    Some(format!("{} {}", format_number(rounded), name2))
}
