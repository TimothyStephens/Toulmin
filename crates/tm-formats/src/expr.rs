//! The expression grammar of `filter.where` and `derive.expr` (design
//! 11.18.1, item 17): a hand-written recursive-descent parser to an AST,
//! the 11.18.4 `{expr}` serializer over it, and type checking per 11.18.2.
//!
//! Codes: `E6006` syntax error, `E6005` unknown column, `E6004` type error;
//! every error's `field` is the pointer of the expression string.

use std::fmt::Write as _;

use bigdecimal::BigDecimal;
use bigdecimal::num_bigint::BigInt;

use crate::errors::{Code, Error};
use crate::typed_value::{Tag, TypedValue};

/// A literal, kept as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lit {
    /// `INT`, digits as written.
    Int(String),
    /// `DEC` or `EXPNUM` (11.18.1), as written, an exponent included; a
    /// literal with an exponent is a `dec` whose positional value 11.6
    /// states, and `{expr}` keeps it as written (11.18.4).
    Dec(String),
    /// `STRING`, decoded.
    Str(String),
    /// `true` or `false`.
    Bool(bool),
    /// `missing`.
    Missing,
}

impl Lit {
    /// The literal's typed value, the one the evaluator uses (11.18.1).
    /// An `INT` is its digits; a `DEC` keeps its fraction digits as scale;
    /// a literal with an exponent is converted to positional notation
    /// before any arithmetic, its scale the digits after the point once
    /// written positionally, minimum 0, so `1e3` is `1000` (scale 0) and
    /// `1.5e-2` is `0.015` (scale 3) (11.6; rulings 32 and 45). `None` for
    /// a number whose written exponent does not fit an `i64`; validation
    /// refuses any literal outside the context range first (ruling 36), so
    /// a validated expression never gives `None`.
    #[must_use]
    pub fn value(&self) -> Option<TypedValue> {
        Some(match self {
            Lit::Int(s) => TypedValue::Int(s.parse().ok()?),
            Lit::Dec(s) => {
                let (mantissa, exp) = match s.find(['e', 'E']) {
                    Some(at) => (&s[..at], s[at + 1..].parse::<i64>().ok()?),
                    None => (s.as_str(), 0),
                };
                let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
                let n: BigInt = [int, frac].concat().parse().ok()?;
                let scale = i64::try_from(frac.len()).ok()?.checked_sub(exp)?;
                if scale >= 0 {
                    TypedValue::Dec(BigDecimal::new(n, scale))
                } else {
                    let shift = u32::try_from(-scale).ok()?;
                    TypedValue::Dec(BigDecimal::new(n * BigInt::from(10).pow(shift), 0))
                }
            }
            Lit::Str(s) => TypedValue::str_nfc(s),
            Lit::Bool(b) => TypedValue::Bool(*b),
            Lit::Missing => TypedValue::Missing,
        })
    }
}

/// A binary operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    /// `or`
    Or,
    /// `and`
    And,
    /// `=`
    Eq,
    /// `!=`
    Ne,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `>=`
    Ge,
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
}

impl BinOp {
    fn text(self) -> &'static str {
        match self {
            BinOp::Or => "or",
            BinOp::And => "and",
            BinOp::Eq => "=",
            BinOp::Ne => "!=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
        }
    }

    fn prec(self) -> u8 {
        match self {
            BinOp::Or => 1,
            BinOp::And => 2,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 4,
            BinOp::Add | BinOp::Sub => 5,
            BinOp::Mul | BinOp::Div => 6,
        }
    }

    fn is_cmp(self) -> bool {
        self.prec() == 4
    }
}

/// A function of the `call` rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Func {
    /// `abs`
    Abs,
    /// `log` (natural)
    Log,
    /// `log2`
    Log2,
    /// `log10`
    Log10,
    /// `exp`
    Exp,
    /// `coalesce`
    Coalesce,
}

impl Func {
    fn parse(s: &str) -> Option<Func> {
        Some(match s {
            "abs" => Func::Abs,
            "log" => Func::Log,
            "log2" => Func::Log2,
            "log10" => Func::Log10,
            "exp" => Func::Exp,
            "coalesce" => Func::Coalesce,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Func::Abs => "abs",
            Func::Log => "log",
            Func::Log2 => "log2",
            Func::Log10 => "log10",
            Func::Exp => "exp",
            Func::Coalesce => "coalesce",
        }
    }
}

/// An expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// A literal.
    Lit(Lit),
    /// A column reference.
    Col(String),
    /// Unary minus.
    Neg(Box<Expr>),
    /// `not`.
    Not(Box<Expr>),
    /// A binary operation.
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// A function call.
    Call(Func, Vec<Expr>),
}

const RESERVED: &[&str] = &["and", "or", "not", "true", "false", "missing"];

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Int(String),
    Dec(String),
    Str(String),
    Ident(String),
    Quoted(String),
    Op(&'static str),
}

impl Tok {
    /// The token as the expression spells it, for a message.
    fn text(&self) -> String {
        match self {
            Tok::Int(s) | Tok::Dec(s) | Tok::Ident(s) => s.clone(),
            Tok::Str(s) => format!("{s:?}"),
            Tok::Quoted(s) => format!("`{s}`"),
            Tok::Op(o) => (*o).to_owned(),
        }
    }
}

/// The decimal context's exponent range, IEEE 754-2008 decimal128's
/// (11.6, 11.18.2; rulings 35 and 56).
pub const EMAX: i64 = 6144;
/// See [`EMAX`].
pub const EMIN: i64 = -6143;

/// The adjusted exponent of a numeric literal as written (`INT`, `DEC`,
/// or `EXPNUM`): its exponent plus its number of significant digits,
/// minus one, as Python's `Decimal.adjusted` gives it (`0.000` is -3).
/// `None` when the written exponent does not fit an `i64`, which is far
/// outside the context's range either way.
#[must_use]
pub fn adjusted_exponent(literal: &str) -> Option<i128> {
    let (mantissa, exp) = match literal.find(['e', 'E']) {
        Some(at) => (&literal[..at], literal[at + 1..].parse::<i64>().ok()?),
        None => (literal, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    let digits = [int, frac].concat();
    let significant = digits.trim_start_matches('0').len().max(1);
    let exponent = i128::from(exp) - i128::try_from(frac.len()).ok()?;
    Some(exponent + i128::try_from(significant).ok()? - 1)
}

/// `E6004` for a literal whose adjusted exponent is outside
/// [`EMIN`, `EMAX`] (11.18.1; rulings 36 and 56), at the expression's pointer.
fn check_literal_range(literal: &str, at: &str) -> Result<(), Error> {
    match adjusted_exponent(literal) {
        Some(a) if (i128::from(EMIN)..=i128::from(EMAX)).contains(&a) => Ok(()),
        _ => Err(Error::at(
            Code::E6004,
            at,
            format!(
                "the literal {literal} is outside the decimal context's exponent range ({EMIN} to {EMAX})"
            ),
        )),
    }
}

fn syntax(at: &str, msg: impl Into<String>) -> Error {
    Error::at(Code::E6006, at, msg)
}

#[allow(
    clippy::many_single_char_names,
    clippy::too_many_lines,
    reason = "one hand-written lexer over bytes reads best as one loop"
)]
fn lex(src: &str, at: &str) -> Result<Vec<Tok>, Error> {
    let b = src.as_bytes();
    let mut i = 0;
    let mut out = Vec::new();
    while i < b.len() {
        let c = b[i];
        // 11.18.1: whitespace is a space, tab, CR or LF; a form feed is
        // not (`is_ascii_whitespace` would take it).
        if matches!(c, b' ' | b'\t' | b'\r' | b'\n') {
            i += 1;
            continue;
        }
        if c.is_ascii_digit() {
            let s = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let mut dec = false;
            if i < b.len() && b[i] == b'.' {
                let p = i;
                i += 1;
                let fs = i;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
                if i == fs {
                    return Err(syntax(
                        at,
                        format!("a decimal needs digits after the point at offset {p}"),
                    ));
                }
                dec = true;
            }
            // EXPNUM: `[eE][+-]?DIGIT+` after an INT or DEC (11.18.1); the
            // sign belongs to the literal. An `e` not followed by exponent
            // digits is left to lex as a name, which the parser refuses.
            if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                let sign = usize::from(matches!(b.get(i + 1), Some(b'+' | b'-')));
                if b.get(i + 1 + sign).is_some_and(u8::is_ascii_digit) {
                    i += 1 + sign;
                    while i < b.len() && b[i].is_ascii_digit() {
                        i += 1;
                    }
                    dec = true;
                }
            }
            let text = src[s..i].to_owned();
            out.push(if dec { Tok::Dec(text) } else { Tok::Int(text) });
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let s = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(Tok::Ident(src[s..i].to_owned()));
            continue;
        }
        match c {
            b'"' => {
                i += 1;
                let mut s = String::new();
                loop {
                    let Some(&ch) = b.get(i) else {
                        return Err(syntax(at, "unterminated string"));
                    };
                    if ch == b'"' {
                        i += 1;
                        break;
                    }
                    if ch == b'\\' {
                        match b.get(i + 1) {
                            Some(b'"') => s.push('"'),
                            Some(b'\\') => s.push('\\'),
                            _ => {
                                return Err(syntax(
                                    at,
                                    "a backslash in a string escapes only '\"' or '\\'",
                                ));
                            }
                        }
                        i += 2;
                        continue;
                    }
                    // Copy one UTF-8 character.
                    let len = src[i..].chars().next().map_or(1, char::len_utf8);
                    s.push_str(&src[i..i + len]);
                    i += len;
                }
                out.push(Tok::Str(s));
            }
            b'`' => {
                let s = i + 1;
                let Some(end) = src[s..].find('`') else {
                    return Err(syntax(at, "unterminated backtick name"));
                };
                if end == 0 {
                    return Err(syntax(at, "empty backtick name"));
                }
                out.push(Tok::Quoted(src[s..s + end].to_owned()));
                i = s + end + 1;
            }
            _ => {
                let two = src.get(i..i + 2);
                let op = match two {
                    Some("!=") => Some("!="),
                    Some("<=") => Some("<="),
                    Some(">=") => Some(">="),
                    _ => None,
                };
                if let Some(op) = op {
                    out.push(Tok::Op(op));
                    i += 2;
                    continue;
                }
                let op = match c {
                    b'=' => "=",
                    b'<' => "<",
                    b'>' => ">",
                    b'+' => "+",
                    b'-' => "-",
                    b'*' => "*",
                    b'/' => "/",
                    b'(' => "(",
                    b')' => ")",
                    b',' => ",",
                    _ => {
                        let ch = src[i..].chars().next().unwrap_or('?');
                        return Err(syntax(at, format!("unexpected character {ch:?}")));
                    }
                };
                out.push(Tok::Op(op));
                i += 1;
            }
        }
    }
    Ok(out)
}

/// The most tokens an expression may hold. The parse tree is no deeper
/// than its token count, and checking, rendering and dropping it recurse
/// once per level, so this bounds that recursion for any input. See
/// docs/decisions.md, "2026-12-23 full review row 13".
pub const MAX_TOKENS: usize = 512;

/// The deepest nesting an expression may have: parentheses, unary minus,
/// `not`, and function-call arguments, each a level. The parser recurses
/// several frames per level.
pub const MAX_NESTING: usize = 64;

struct P<'a> {
    toks: Vec<Tok>,
    i: usize,
    at: &'a str,
    depth: usize,
}

impl P<'_> {
    /// One more level of nesting, refused past [`MAX_NESTING`].
    fn enter(&mut self) -> Result<(), Error> {
        self.depth += 1;
        if self.depth > MAX_NESTING {
            return Err(syntax(
                self.at,
                format!("the expression nests deeper than {MAX_NESTING} levels"),
            ));
        }
        Ok(())
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn peek_op(&self, op: &str) -> bool {
        matches!(self.peek(), Some(Tok::Op(o)) if *o == op)
    }

    fn peek_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(Tok::Ident(s)) if s == kw)
    }

    fn err(&self, msg: &str) -> Error {
        let near = self
            .peek()
            .map_or("end of expression".to_owned(), Tok::text);
        syntax(self.at, format!("{msg} (at {near})"))
    }

    fn or(&mut self) -> Result<Expr, Error> {
        let mut l = self.and()?;
        while self.peek_kw("or") {
            self.i += 1;
            let r = self.and()?;
            l = Expr::Bin(BinOp::Or, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn and(&mut self) -> Result<Expr, Error> {
        let mut l = self.not()?;
        while self.peek_kw("and") {
            self.i += 1;
            let r = self.not()?;
            l = Expr::Bin(BinOp::And, Box::new(l), Box::new(r));
        }
        Ok(l)
    }

    fn not(&mut self) -> Result<Expr, Error> {
        if self.peek_kw("not") {
            self.i += 1;
            self.enter()?;
            let inner = self.not()?;
            self.depth -= 1;
            return Ok(Expr::Not(Box::new(inner)));
        }
        self.cmp()
    }

    fn cmp_op(&self) -> Option<BinOp> {
        match self.peek() {
            Some(Tok::Op("=")) => Some(BinOp::Eq),
            Some(Tok::Op("!=")) => Some(BinOp::Ne),
            Some(Tok::Op("<")) => Some(BinOp::Lt),
            Some(Tok::Op("<=")) => Some(BinOp::Le),
            Some(Tok::Op(">")) => Some(BinOp::Gt),
            Some(Tok::Op(">=")) => Some(BinOp::Ge),
            _ => None,
        }
    }

    fn cmp(&mut self) -> Result<Expr, Error> {
        let l = self.add()?;
        if let Some(op) = self.cmp_op() {
            self.i += 1;
            let r = self.add()?;
            if self.cmp_op().is_some() {
                return Err(self.err("comparisons do not chain"));
            }
            return Ok(Expr::Bin(op, Box::new(l), Box::new(r)));
        }
        Ok(l)
    }

    fn add(&mut self) -> Result<Expr, Error> {
        let mut l = self.mul()?;
        loop {
            let op = if self.peek_op("+") {
                BinOp::Add
            } else if self.peek_op("-") {
                BinOp::Sub
            } else {
                return Ok(l);
            };
            self.i += 1;
            let r = self.mul()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn mul(&mut self) -> Result<Expr, Error> {
        let mut l = self.unary()?;
        loop {
            let op = if self.peek_op("*") {
                BinOp::Mul
            } else if self.peek_op("/") {
                BinOp::Div
            } else {
                return Ok(l);
            };
            self.i += 1;
            let r = self.unary()?;
            l = Expr::Bin(op, Box::new(l), Box::new(r));
        }
    }

    fn unary(&mut self) -> Result<Expr, Error> {
        if self.peek_op("-") {
            self.i += 1;
            self.enter()?;
            let inner = self.unary()?;
            self.depth -= 1;
            return Ok(Expr::Neg(Box::new(inner)));
        }
        self.primary()
    }

    fn primary(&mut self) -> Result<Expr, Error> {
        let Some(t) = self.peek().cloned() else {
            return Err(self.err("expected a value"));
        };
        self.i += 1;
        match t {
            // The range check is a shape check, made as the parser reaches
            // the literal (11.18.1, 11.8; checker-diffs D21).
            Tok::Int(s) => check_literal_range(&s, self.at).map(|()| Expr::Lit(Lit::Int(s))),
            Tok::Dec(s) => check_literal_range(&s, self.at).map(|()| Expr::Lit(Lit::Dec(s))),
            Tok::Str(s) => Ok(Expr::Lit(Lit::Str(s))),
            Tok::Quoted(s) => Ok(Expr::Col(s)),
            Tok::Op("(") => {
                self.enter()?;
                let e = self.or()?;
                if !self.peek_op(")") {
                    return Err(self.err("expected ')'"));
                }
                self.i += 1;
                self.depth -= 1;
                Ok(e)
            }
            Tok::Ident(s) => match s.as_str() {
                "true" => Ok(Expr::Lit(Lit::Bool(true))),
                "false" => Ok(Expr::Lit(Lit::Bool(false))),
                "missing" => Ok(Expr::Lit(Lit::Missing)),
                "and" | "or" | "not" => {
                    self.i -= 1;
                    Err(self.err("reserved word where a value belongs"))
                }
                _ if self.peek_op("(") => self.call(&s),
                _ => Ok(Expr::Col(s)),
            },
            Tok::Op(_) => {
                self.i -= 1;
                Err(self.err("expected a value"))
            }
        }
    }

    fn call(&mut self, name: &str) -> Result<Expr, Error> {
        let Some(f) = Func::parse(name) else {
            return Err(syntax(self.at, format!("unknown function {name:?}")));
        };
        self.i += 1; // "("
        self.enter()?;
        let mut args = vec![self.or()?];
        while self.peek_op(",") {
            self.i += 1;
            args.push(self.or()?);
        }
        if !self.peek_op(")") {
            return Err(self.err("expected ',' or ')'"));
        }
        self.i += 1;
        self.depth -= 1;
        let ok = if f == Func::Coalesce {
            args.len() >= 2
        } else {
            args.len() == 1
        };
        if !ok {
            return Err(syntax(
                self.at,
                format!(
                    "{} takes {}, got {}",
                    f.name(),
                    if f == Func::Coalesce {
                        "two or more arguments"
                    } else {
                        "one argument"
                    },
                    args.len()
                ),
            ));
        }
        Ok(Expr::Call(f, args))
    }
}

/// Parse an expression. `at` is the pointer of the expression string.
///
/// # Errors
/// `E6006` for anything 11.18.1 does not derive, for more than
/// [`MAX_TOKENS`] tokens (checked after the tokens, before the parse), and
/// for nesting deeper than [`MAX_NESTING`]; `E6004` for a numeric literal
/// outside the context's range, checked as the parser reaches it
/// (11.18.1: a token error anywhere, or a syntax error before the
/// literal, comes first).
pub fn parse(src: &str, at: &str) -> Result<Expr, Error> {
    let toks = lex(src, at)?;
    if toks.len() > MAX_TOKENS {
        return Err(syntax(
            at,
            format!(
                "the expression has {} tokens; at most {MAX_TOKENS} are read",
                toks.len()
            ),
        ));
    }
    let mut p = P {
        toks,
        i: 0,
        at,
        depth: 0,
    };
    let e = p.or()?;
    if p.i != p.toks.len() {
        return Err(p.err("unexpected token after the expression"));
    }
    Ok(e)
}

// ---------------------------------------------------------------- {expr}

fn prec(e: &Expr) -> u8 {
    match e {
        Expr::Bin(op, ..) => op.prec(),
        Expr::Not(_) => 3,
        Expr::Neg(_) => 7,
        Expr::Lit(_) | Expr::Col(_) | Expr::Call(..) => 8,
    }
}

fn is_ident(s: &str) -> bool {
    let mut b = s.bytes();
    matches!(b.next(), Some(c) if c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn write_child(out: &mut String, e: &Expr, parens: bool) {
    if parens {
        out.push('(');
    }
    write(out, e);
    if parens {
        out.push(')');
    }
}

fn write(out: &mut String, e: &Expr) {
    match e {
        Expr::Lit(Lit::Int(s) | Lit::Dec(s)) => out.push_str(s),
        Expr::Lit(Lit::Str(s)) => {
            out.push('"');
            for c in s.chars() {
                if c == '"' || c == '\\' {
                    out.push('\\');
                }
                out.push(c);
            }
            out.push('"');
        }
        Expr::Lit(Lit::Bool(b)) => out.push_str(if *b { "true" } else { "false" }),
        Expr::Lit(Lit::Missing) => out.push_str("missing"),
        Expr::Col(c) => {
            if is_ident(c) && !RESERVED.contains(&c.as_str()) {
                out.push_str(c);
            } else {
                let _ = write!(out, "`{c}`");
            }
        }
        Expr::Neg(x) => {
            out.push('-');
            write_child(out, x, prec(x) < 7);
        }
        Expr::Not(x) => {
            out.push_str("not ");
            write_child(out, x, prec(x) < 3);
        }
        Expr::Bin(op, l, r) => {
            let p = op.prec();
            let lp = prec(l);
            write_child(out, l, lp < p || (op.is_cmp() && lp == p));
            let _ = write!(out, " {} ", op.text());
            write_child(out, r, prec(r) <= p);
        }
        Expr::Call(f, args) => {
            out.push_str(f.name());
            out.push('(');
            for (i, a) in args.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                write(out, a);
            }
            out.push(')');
        }
    }
}

impl Expr {
    /// The 11.18.4 `{expr}` rendering, re-serialized from the tree.
    #[must_use]
    pub fn render(&self) -> String {
        let mut s = String::new();
        write(&mut s, self);
        s
    }

    /// Every column the expression names, in order of appearance.
    #[must_use]
    pub fn columns(&self) -> Vec<&str> {
        let mut out = Vec::new();
        self.collect_columns(&mut out);
        out
    }

    fn collect_columns<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            Expr::Col(c) => out.push(c),
            Expr::Lit(_) => {}
            Expr::Neg(x) | Expr::Not(x) => x.collect_columns(out),
            Expr::Bin(_, l, r) => {
                l.collect_columns(out);
                r.collect_columns(out);
            }
            Expr::Call(_, args) => args.iter().for_each(|a| a.collect_columns(out)),
        }
    }

    /// The result type under 11.18.2, given the type of each column.
    /// `Ok(None)` is the untyped `missing` literal (or an expression made
    /// only of it). `at` is the pointer of the expression string.
    ///
    /// # Errors
    /// `E6005` for a column `column_type` does not know, `E6004` for an
    /// operand type error.
    pub fn type_of(
        &self,
        column_type: &dyn Fn(&str) -> Option<Tag>,
        at: &str,
    ) -> Result<Option<Tag>, Error> {
        let mismatch = |msg: String| Error::at(Code::E6004, at, msg);
        let numeric = |t: Option<Tag>| matches!(t, None | Some(Tag::Int | Tag::Dec));
        Ok(match self {
            Expr::Lit(Lit::Int(_)) => Some(Tag::Int),
            Expr::Lit(Lit::Dec(_)) => Some(Tag::Dec),
            Expr::Lit(Lit::Str(_)) => Some(Tag::Str),
            Expr::Lit(Lit::Bool(_)) => Some(Tag::Bool),
            Expr::Lit(Lit::Missing) => None,
            Expr::Col(c) => Some(
                column_type(c)
                    .ok_or_else(|| Error::at(Code::E6005, at, format!("unknown column `{c}`")))?,
            ),
            Expr::Neg(x) => {
                let t = x.type_of(column_type, at)?;
                if !numeric(t) {
                    return Err(mismatch(format!("unary minus on {}", type_name(t))));
                }
                t
            }
            Expr::Not(x) => {
                let t = x.type_of(column_type, at)?;
                if !matches!(t, None | Some(Tag::Bool)) {
                    return Err(mismatch(format!("not on {}", type_name(t))));
                }
                Some(Tag::Bool)
            }
            Expr::Bin(op, l, r) => {
                let lt = l.type_of(column_type, at)?;
                let rt = r.type_of(column_type, at)?;
                let operands = || {
                    let (l, r) = (type_name(lt), type_name(rt));
                    mismatch(format!("{} on {l} and {r}", op.text()))
                };
                match op {
                    BinOp::And | BinOp::Or => {
                        if !matches!(lt, None | Some(Tag::Bool))
                            || !matches!(rt, None | Some(Tag::Bool))
                        {
                            return Err(operands());
                        }
                        Some(Tag::Bool)
                    }
                    BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div => {
                        if !numeric(lt) || !numeric(rt) {
                            return Err(operands());
                        }
                        if *op == BinOp::Div {
                            Some(Tag::Dec)
                        } else {
                            match (lt, rt) {
                                (None, None) => None,
                                (Some(Tag::Int), Some(Tag::Int) | None)
                                | (None, Some(Tag::Int)) => Some(Tag::Int),
                                _ => Some(Tag::Dec),
                            }
                        }
                    }
                    _ => {
                        if !comparable(lt, rt, matches!(op, BinOp::Eq | BinOp::Ne)) {
                            return Err(operands());
                        }
                        Some(Tag::Bool)
                    }
                }
            }
            Expr::Call(f, args) => {
                let mut types = Vec::with_capacity(args.len());
                for a in args {
                    types.push(a.type_of(column_type, at)?);
                }
                match f {
                    Func::Abs | Func::Log | Func::Log2 | Func::Log10 | Func::Exp => {
                        if !numeric(types[0]) {
                            let t = type_name(types[0]);
                            return Err(mismatch(format!("{} of {t}", f.name())));
                        }
                        if *f == Func::Abs {
                            types[0]
                        } else {
                            Some(Tag::Dec)
                        }
                    }
                    Func::Coalesce => {
                        let mut common: Option<Tag> = None;
                        for t in types.into_iter().flatten() {
                            common = Some(match (common, t) {
                                (None, t) => t,
                                (Some(a), b) if a == b => a,
                                (Some(Tag::Int | Tag::Dec), Tag::Int | Tag::Dec) => Tag::Dec,
                                (Some(a), b) => {
                                    let (a, b) = (a.as_str(), b.as_str());
                                    return Err(mismatch(format!("coalesce of {a} and {b}")));
                                }
                            });
                        }
                        common
                    }
                }
            }
        })
    }
}

/// The 11.6 name of an operand type for a message; `None` is an untyped
/// `missing`.
#[must_use]
pub fn type_name(t: Option<Tag>) -> &'static str {
    t.map_or("untyped missing", Tag::as_str)
}

/// Whether two operand types compare under 11.18.2 (`eq_ne` for `=` and
/// `!=`, which also admit `bool`).
#[must_use]
pub fn comparable(a: Option<Tag>, b: Option<Tag>, eq_ne: bool) -> bool {
    match (a, b) {
        (None, _) | (_, None) => true,
        (Some(a), Some(b)) => match (a, b) {
            (Tag::Int | Tag::Dec, Tag::Int | Tag::Dec)
            | (Tag::Str, Tag::Str)
            | (Tag::Date, Tag::Date)
            | (Tag::DateTime, Tag::DateTime) => true,
            (Tag::Bool, Tag::Bool) => eq_ne,
            _ => false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inputs that would recurse past the stack are refused with `E6006`:
    /// 100,000 unary minus signs or parentheses (the token limit), a long
    /// chain (the token limit), and 65 nested `not` (the nesting limit).
    #[test]
    fn deep_or_long_expressions_are_e6006_not_a_stack_overflow() {
        let minus = format!("{}x", "-".repeat(100_000));
        let parens = format!("{}x{}", "(".repeat(50_000), ")".repeat(50_000));
        let chain = format!("x{}", " or x".repeat(20_000));
        let nots = format!("{}x", "not ".repeat(MAX_NESTING + 1));
        for src in [&minus, &parens, &chain, &nots] {
            let e = parse(src, "/where").unwrap_err();
            assert_eq!((e.code, e.field.as_deref()), (Code::E6006, Some("/where")));
        }
        let at_limit = format!("{}x", "not ".repeat(MAX_NESTING));
        assert!(parse(&at_limit, "/where").is_ok());
    }

    fn r(s: &str) -> String {
        parse(s, "/x").unwrap().render()
    }

    fn code(s: &str) -> Code {
        parse(s, "/x").unwrap_err().code
    }

    #[test]
    fn renders() {
        assert_eq!(r("a+b*c"), "a + b * c");
        assert_eq!(r("(a+b)*c"), "(a + b) * c");
        assert_eq!(r("a-(b-c)"), "a - (b - c)");
        assert_eq!(r("(a-b)-c"), "a - b - c");
        assert_eq!(r("a -5"), "a - 5");
        assert_eq!(r("- - 5"), "--5");
        assert_eq!(r("-(a*b)"), "-(a * b)");
        assert_eq!(r("not   a=b"), "not a = b");
        assert_eq!(r("(not a) = b"), "(not a) = b");
        assert_eq!(r("a or b and c"), "a or b and c");
        assert_eq!(r("(a or b) and c"), "(a or b) and c");
        assert_eq!(r("coalesce( a ,b,1.50 )"), "coalesce(a, b, 1.50)");
        assert_eq!(r("`gene_id` = \"a\\\"b\""), "gene_id = \"a\\\"b\"");
        assert_eq!(
            r("`log2 FC` > 1 and `and` = true"),
            "`log2 FC` > 1 and `and` = true"
        );
        assert_eq!(r("log > 1"), "log > 1");
        assert_eq!(r("(a < b) = c"), "(a < b) = c");
        assert_eq!(r("a>1e5"), "a > 1e5");
        assert_eq!(r("a * -1.50e-2"), "a * -1.50e-2");
        assert_eq!(r("-1e-10"), "-1e-10");
        assert_eq!(r("a -1E+3"), "a - 1E+3");
        assert_eq!(r("2.5E10/a"), "2.5E10 / a");
    }

    #[test]
    fn syntax_errors() {
        for s in [
            "a < b < c",
            "foo(a)",
            "abs(a, b)",
            "coalesce(a)",
            "\"x",
            "`x",
            "``",
            "\"\\n\"",
            "1.",
            "a b",
            "",
            "and",
            "(a",
            "a !b",
            "a = = b",
            "1e",
            "1e+",
            "1e-a",
            "1e5e5",
            "1 e5",
            "1.e5",
        ] {
            assert_eq!(code(s), Code::E6006, "{s}");
        }
    }

    #[test]
    fn exponent_literals_are_positional_decs() {
        // Ruling 45: positional before any arithmetic.
        let v = |s: &str| match parse(s, "/x").unwrap() {
            Expr::Lit(l) => l.value().unwrap(),
            other => panic!("{other:?}"),
        };
        let scale = |s: &str| match v(s) {
            TypedValue::Dec(d) => (
                crate::typed_value::dec_text(&d),
                d.as_bigint_and_exponent().1,
            ),
            other => panic!("{other:?}"),
        };
        assert_eq!(scale("1e3"), ("1000".into(), 0));
        assert_eq!(scale("1.5e-2"), ("0.015".into(), 3));
        assert_eq!(scale("1.50e-2"), ("0.0150".into(), 4));
        assert_eq!(scale("1.500E+2"), ("150.0".into(), 1));
        assert_eq!(scale("2.50"), ("2.50".into(), 2));
        assert_eq!(scale("007.5e1"), ("75".into(), 0));
        assert_eq!(v("042"), TypedValue::Int(42.into()));
        // 1.5 * 1e3 is 1500.0: the scales add once 1e3 is positional.
        let (TypedValue::Dec(a), TypedValue::Dec(b)) = (v("1.5"), v("1e3")) else {
            panic!()
        };
        assert_eq!(crate::typed_value::dec_text(&(a * b)), "1500.0");
    }

    #[test]
    fn types() {
        let cols = |c: &str| match c {
            "i" => Some(Tag::Int),
            "d" => Some(Tag::Dec),
            "s" => Some(Tag::Str),
            "b" => Some(Tag::Bool),
            "t" => Some(Tag::Date),
            "u" => Some(Tag::DateTime),
            _ => None,
        };
        let ty = |s: &str| parse(s, "/x").and_then(|e| e.type_of(&cols, "/x"));
        assert_eq!(ty("i + i").unwrap(), Some(Tag::Int));
        assert_eq!(ty("i + d").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("i / i").unwrap(), Some(Tag::Dec));
        assert_eq!(
            ty("1e3").unwrap(),
            Some(Tag::Dec),
            "an exponent makes a dec"
        );
        assert_eq!(ty("i + 1e3").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("-1e-10").unwrap(), Some(Tag::Dec));
        // Rulings 36 and 56: a literal outside decimal128's range
        // (adjusted exponent -6143 to 6144) is E6004.
        assert_eq!(ty("1e6144").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("9.9e6144").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("1e-6143").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("1e6145").unwrap_err().code, Code::E6004);
        assert_eq!(ty("10e6144").unwrap_err().code, Code::E6004);
        assert_eq!(ty("1e-6144").unwrap_err().code, Code::E6004);
        assert_eq!(ty("0.1e-6143").unwrap_err().code, Code::E6004);
        assert_eq!(ty("1e999999").unwrap_err().code, Code::E6004);
        assert_eq!(ty("i + 1e1000000").unwrap_err().code, Code::E6004);
        assert_eq!(ty("1e-1000000").unwrap_err().code, Code::E6004);
        // An INT literal of 6,145 digits is in range and has its value;
        // one more digit is E6004.
        let nines = "9".repeat(6145);
        assert_eq!(ty(&format!("i + {nines}")).unwrap(), Some(Tag::Int));
        assert_eq!(ty(&format!("{nines}9")).unwrap_err().code, Code::E6004);
        let Some(TypedValue::Int(n)) = Lit::Int(nines.clone()).value() else {
            panic!("an int")
        };
        assert_eq!(n.to_string(), nines);
        assert_eq!(ty("1e99999999999999999999").unwrap_err().code, Code::E6004);
        assert_eq!(adjusted_exponent("0.000"), Some(-3));
        assert_eq!(adjusted_exponent("007.50e2"), Some(2));
        assert_eq!(adjusted_exponent("1.50e-2"), Some(-2));
        assert_eq!(ty("log(i)").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("coalesce(i, missing, d)").unwrap(), Some(Tag::Dec));
        assert_eq!(ty("missing").unwrap(), None);
        assert_eq!(ty("b = true and not missing").unwrap(), Some(Tag::Bool));
        assert_eq!(ty("s < \"x\"").unwrap(), Some(Tag::Bool));
        assert_eq!(ty("s = 1").unwrap_err().code, Code::E6004);
        assert_eq!(ty("b < true").unwrap_err().code, Code::E6004);
        assert_eq!(ty("t = u").unwrap_err().code, Code::E6004);
        assert_eq!(ty("t + 1").unwrap_err().code, Code::E6004);
        assert_eq!(ty("i and b").unwrap_err().code, Code::E6004);
        assert_eq!(ty("coalesce(s, i)").unwrap_err().code, Code::E6004);
        assert_eq!(ty("nope = 1").unwrap_err().code, Code::E6005);
    }
}
