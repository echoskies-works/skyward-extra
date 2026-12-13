//! The calculator the desktop opens: the sum it holds and the keys that
//! write it. The page that shows it is in `pages`.

/// The two faces of the calculator: the sum being worked, and the page that
/// converts units. The words across the top show one at a time, and a finger
/// dragged level across the page turns to the other, as the clock's does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcFace {
    /// The sum and the keys that write it.
    Sum,
    /// The units page: named, and not built.
    Convert,
}

/// The four sums the calculator works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl CalcOp {
    /// The sum worked, or nothing where it cannot be: a division by zero,
    /// or one whose answer runs past what a number can hold.
    fn apply(self, a: f64, b: f64) -> Option<f64> {
        let r = match self {
            CalcOp::Add => a + b,
            CalcOp::Sub => a - b,
            CalcOp::Mul => a * b,
            CalcOp::Div if b == 0.0 => return None,
            CalcOp::Div => a / b,
        };
        r.is_finite().then_some(r)
    }
}

/// A key of the calculator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalcKey {
    Digit(u8),
    Dot,
    /// Turn the keypad over to the scientific one. Named, and not built: it
    /// answers a touch with nothing until that keypad exists.
    Science,
    /// Take a hundredth of the number typed.
    Percent,
    Op(CalcOp),
    Eq,
    /// Start the sum over.
    Clear,
    /// Rub out the last figure typed.
    Erase,
}

/// How many figures the display takes before the keys stop adding to them.
/// A phone's calculator holds sixteen, which a double writes out exactly:
/// every whole number below 2^53 has that many figures or fewer.
const CALC_FIGURES: usize = 16;

/// A number as the calculator's display reads it: no trailing zeros, and
/// in an exponent once it is too long for the line.
fn calc_number(v: f64) -> String {
    if !v.is_finite() {
        return "Error".to_string();
    }
    if v == 0.0 {
        return "0".to_string();
    }
    if v.abs() >= 1e16 || v.abs() < 1e-9 {
        return format!("{v:e}");
    }
    let s = format!("{v:.8}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() { "0".to_string() } else { s.to_string() }
}

/// The figures with a comma every three, as the phone sets them: the way a
/// long sum is read at a glance. Only the whole part is cut up — what comes
/// after the point is left as it was typed.
pub fn grouped(text: &str) -> String {
    let (sign, rest) = match text.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", text),
    };
    let (whole, tail) = match rest.find('.') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, ""),
    };
    if whole.len() <= 3 || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + whole.len() / 3);
    out.push_str(sign);
    let lead = whole.len() % 3;
    for (i, b) in whole.bytes().enumerate() {
        if i > 0 && (i - lead) % 3 == 0 {
            out.push(',');
        }
        out.push(char::from(b));
    }
    out.push_str(tail);
    out
}

/// The calculator's sum so far: the number being typed, the number the
/// operator waiting works on, and the answer last reached.
#[derive(Clone, Debug, PartialEq)]
pub struct Calc {
    /// The number being typed, as the keys wrote it; empty before the
    /// first key is pressed.
    pub entry: String,
    /// The number the operator waiting works on.
    pub acc: Option<f64>,
    /// The operator waiting for the number typed next.
    pub op: Option<CalcOp>,
    /// The keys start a new number, as they do after `=` and after an
    /// operator.
    pub fresh: bool,
    /// The sum stopped, as it was divided by zero; the next key starts a
    /// new one.
    pub broken: bool,
}

impl Default for Calc {
    fn default() -> Self {
        Calc { entry: String::new(), acc: None, op: None, fresh: true, broken: false }
    }
}

impl Calc {
    /// What the display reads.
    pub fn shown(&self) -> String {
        if self.broken {
            return "Error".to_string();
        }
        if self.entry.is_empty() {
            return "0".to_string();
        }
        self.entry.clone()
    }

    /// What the second line reads: the sum so far worked out, under an `=`.
    /// Nothing while there is nothing typed — a calculator's paper is blank
    /// until the first key, not a `= 0` waiting for one. An operator with no
    /// number after it yet answers with the number before it, the way the
    /// phone's does, rather than working it on itself.
    pub fn answer(&self) -> Option<String> {
        if self.broken || self.entry.is_empty() {
            return None;
        }
        let v = self.value();
        match (self.acc, self.op, self.fresh) {
            (Some(a), Some(_), true) => Some(calc_number(a)),
            (Some(a), Some(op), false) => op.apply(a, v).map(calc_number),
            _ => Some(calc_number(v)),
        }
    }

    /// The number typed so far.
    fn value(&self) -> f64 {
        if self.entry.is_empty() { 0.0 } else { self.entry.parse().unwrap_or(0.0) }
    }

    /// Carry out a tapped key.
    pub fn press(&mut self, key: CalcKey) {
        if self.broken {
            *self = Calc::default();
            if matches!(key, CalcKey::Clear | CalcKey::Erase) {
                return;
            }
        }
        match key {
            // With nothing typed the key starts the whole sum over, and reads
            // `AC`; with figures on the line it rubs those out and leaves the
            // sum waiting, and reads `C`.
            CalcKey::Clear => {
                if self.entry.is_empty() || self.broken {
                    *self = Calc::default();
                } else {
                    self.entry.clear();
                    self.fresh = true;
                }
            }
            CalcKey::Erase => {
                if self.fresh {
                    self.entry.clear();
                    self.fresh = false;
                } else {
                    self.entry.pop();
                }
            }
            CalcKey::Digit(d) => {
                if self.fresh {
                    self.entry.clear();
                    self.fresh = false;
                }
                // A leading zero is the figure itself, not the one before
                // it.
                if self.entry == "0" {
                    self.entry.clear();
                }
                if self.entry.len() < CALC_FIGURES {
                    self.entry.push(char::from(b'0' + d));
                }
                if self.entry.is_empty() {
                    self.entry.push('0');
                }
            }
            CalcKey::Dot => {
                if self.fresh {
                    self.entry = "0.".to_string();
                    self.fresh = false;
                } else if !self.entry.contains('.') {
                    if self.entry.is_empty() {
                        self.entry.push('0');
                    }
                    self.entry.push('.');
                }
            }
            CalcKey::Science => {}
            CalcKey::Percent => {
                let v = self.value() / 100.0;
                self.entry = calc_number(v);
                self.fresh = false;
            }
            CalcKey::Op(op) => {
                let v = self.value();
                let next = match (self.acc, self.op) {
                    // An operator pressed after a number works out the sum
                    // waiting first, as a calculator's chained sums do.
                    (Some(a), Some(waiting)) if !self.fresh => match waiting.apply(a, v) {
                        Some(r) => r,
                        None => {
                            self.broken = true;
                            self.acc = None;
                            self.op = None;
                            return;
                        }
                    },
                    // An operator pressed after another only changes it.
                    (Some(a), Some(_)) => a,
                    _ => v,
                };
                self.acc = Some(next);
                self.op = Some(op);
                self.fresh = true;
                self.entry = calc_number(next);
            }
            CalcKey::Eq => {
                let v = self.value();
                if let (Some(a), Some(op)) = (self.acc, self.op) {
                    match op.apply(a, v) {
                        Some(r) => {
                            self.entry = calc_number(r);
                            self.acc = Some(r);
                        }
                        None => {
                            self.broken = true;
                            self.acc = None;
                            self.op = None;
                            return;
                        }
                    }
                }
                self.op = None;
                self.fresh = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Type a sum as a finger would, one key at a time.
    fn typed(keys: &[CalcKey]) -> Calc {
        let mut calc = Calc::default();
        for key in keys {
            calc.press(*key);
        }
        calc
    }

    #[test]
    fn the_figures_are_cut_into_threes_and_a_point_stops_the_cutting() {
        assert_eq!(grouped("0"), "0");
        assert_eq!(grouped("12"), "12");
        assert_eq!(grouped("123"), "123");
        assert_eq!(grouped("1234"), "1,234");
        assert_eq!(grouped("7813917891131378"), "7,813,917,891,131,378");
        assert_eq!(grouped("1234.5678"), "1,234.5678");
        assert_eq!(grouped("1234."), "1,234.");
        assert_eq!(grouped("-1234"), "-1,234");
        assert_eq!(grouped("Error"), "Error");
        assert_eq!(grouped("1e16"), "1e16");
    }

    #[test]
    fn the_second_line_works_out_the_sum_as_the_figures_stand() {
        // Nothing typed: no second line at all.
        assert_eq!(Calc::default().answer(), None);
        // One number: itself.
        assert_eq!(typed(&[CalcKey::Digit(7)]).answer().as_deref(), Some("7"));
        // An operator with nothing after it yet answers with the number
        // before it, and not with the number worked on itself.
        let waiting = typed(&[CalcKey::Digit(1), CalcKey::Digit(2), CalcKey::Op(CalcOp::Add)]);
        assert_eq!(waiting.answer().as_deref(), Some("12"));
        // A sum being worked: the answer follows every figure typed.
        let mut sum = waiting.clone();
        sum.press(CalcKey::Digit(3));
        assert_eq!(sum.answer().as_deref(), Some("15"));
        // Answered: the second line repeats the answer under the figures.
        sum.press(CalcKey::Eq);
        assert_eq!(sum.answer().as_deref(), Some("15"));
    }

    #[test]
    fn the_clear_key_reads_ac_with_nothing_on_the_line_and_c_with_figures() {
        let mut calc = typed(&[CalcKey::Digit(5)]);
        assert_eq!(calc.shown(), "5");
        // `C` rubs the figures out and leaves the sum waiting.
        calc.press(CalcKey::Op(CalcOp::Add));
        calc.press(CalcKey::Clear);
        assert_eq!(calc.shown(), "0");
        assert_eq!(calc.acc, Some(5.0));
        assert_eq!(calc.op, Some(CalcOp::Add));
        // `AC`, with nothing on the line, starts the whole sum over.
        calc.press(CalcKey::Clear);
        assert_eq!(calc.acc, None);
        assert_eq!(calc.op, None);
    }

    #[test]
    fn sixteen_figures_fit_and_the_seventeenth_is_left_out() {
        let keys: Vec<CalcKey> = std::iter::repeat_n(CalcKey::Digit(1), 17).collect();
        assert_eq!(typed(&keys).shown().len(), CALC_FIGURES);
    }
}
