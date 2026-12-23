"""The expression grammar (checker.md 11.18.1): tokens, parser, static type
check (11.18.2 Types), evaluation (11.18.2), and re-serialization for the
description templates (11.18.4 `{expr}`).

Nodes are tuples:
  ("lit", kind, text, value)   kind in int, dec, str, bool, missing
  ("col", name)
  ("call", name, [args])
  ("neg", operand)
  ("not", operand)
  ("bin", op, left, right)     op in + - * / = != < <= > >= and or
"""

import decimal
import math
import re
from decimal import Decimal

from errors import CheckError
from typed_values import (
    CONTEXT,
    EMAX,
    EMIN,
    INT_LIMIT,
    MISSING,
    NUMBER_TYPES,
    Value,
    as_decimal,
    compare_present,
    dec_from_double,
    equal,
    nfc,
    to_positional,
)

IDENT_RE = re.compile(r"[A-Za-z_][A-Za-z0-9_]*")
NUMBER_RE = re.compile(r"[0-9]+(\.[0-9]+)?([eE][+-]?[0-9]+)?")
RESERVED = {"and", "or", "not", "true", "false", "missing"}
CALLS = {"abs", "log", "log2", "log10", "exp", "coalesce"}
CMP_OPS = {"=", "!=", "<", "<=", ">", ">="}
# libmpdec's MAX_EMAX, 999999999999999999, has 18 digits (D22).
EXPONENT_DIGITS = 18

# Precedence levels for re-serialization (higher binds tighter).
PREC_OR, PREC_AND, PREC_NOT, PREC_CMP, PREC_ADD, PREC_MUL, PREC_UNARY, PREC_PRIMARY = range(1, 9)


def syntax(msg):
    return CheckError("E6006", f"expression syntax error: {msg}")


# --- tokens -----------------------------------------------------------------


def tokenize(text):
    """Yields (kind, text) with kind in NUM, STR, IDENT, COL (backticked), OP."""
    tokens = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c in " \t\r\n":
            i += 1
            continue
        # ASCII digits only: str.isdigit() also accepts "²" and other
        # Unicode digits, which NUMBER_RE then fails to match.
        if "0" <= c <= "9":
            m = NUMBER_RE.match(text, i)
            tokens.append(("NUM", m.group(0)))
            i = m.end()
            continue
        if c == '"':
            j = i + 1
            while True:
                if j >= n:
                    raise syntax("unterminated string")
                if text[j] == "\\":
                    if j + 1 >= n or text[j + 1] not in '"\\':
                        raise syntax("bad escape in string")
                    j += 2
                    continue
                if text[j] == '"':
                    break
                j += 1
            tokens.append(("STR", text[i : j + 1]))
            i = j + 1
            continue
        if c == "`":
            j = text.find("`", i + 1)
            if j < 0:
                raise syntax("unterminated backtick name")
            if j == i + 1:
                raise syntax("empty backtick name")
            tokens.append(("COL", text[i + 1 : j]))
            i = j + 1
            continue
        m = IDENT_RE.match(text, i)
        if m:
            tokens.append(("IDENT", m.group(0)))
            i = m.end()
            continue
        two = text[i : i + 2]
        if two in ("!=", "<=", ">="):
            tokens.append(("OP", two))
            i += 2
            continue
        if c in "=<>+-*/(),":
            tokens.append(("OP", c))
            i += 1
            continue
        raise syntax(f"unexpected character {c!r}")
    return tokens


# --- parser -----------------------------------------------------------------


# Rust's expr::MAX_TOKENS and MAX_NESTING (docs/decisions.md, "2026-12-23
# full review row 13"): the same refusals, at the same points.
MAX_TOKENS = 512
MAX_NESTING = 64


class Parser:
    def __init__(self, text):
        self.tokens = tokenize(text)
        self.pos = 0
        self.depth = 0

    def enter(self):
        self.depth += 1
        if self.depth > MAX_NESTING:
            raise syntax(f"the expression nests deeper than {MAX_NESTING} levels")

    def leave(self):
        self.depth -= 1

    def peek(self):
        return self.tokens[self.pos] if self.pos < len(self.tokens) else (None, None)

    def take(self):
        tok = self.peek()
        self.pos += 1
        return tok

    def is_op(self, *texts):
        kind, text = self.peek()
        return kind == "OP" and text in texts

    def is_word(self, word):
        kind, text = self.peek()
        return kind == "IDENT" and text == word

    def expect_op(self, text):
        kind, got = self.take()
        if kind != "OP" or got != text:
            raise syntax(f"expected {text!r}")

    def parse(self):
        if len(self.tokens) > MAX_TOKENS:
            raise syntax(f"the expression has {len(self.tokens)} tokens; at most {MAX_TOKENS} are read")
        node = self.p_or()
        if self.peek()[0] is not None:
            raise syntax(f"unexpected token {self.peek()[1]!r}")
        return node

    def p_or(self):
        node = self.p_and()
        while self.is_word("or"):
            self.take()
            node = ("bin", "or", node, self.p_and())
        return node

    def p_and(self):
        node = self.p_not()
        while self.is_word("and"):
            self.take()
            node = ("bin", "and", node, self.p_not())
        return node

    def p_not(self):
        if self.is_word("not"):
            self.take()
            self.enter()
            inner = self.p_not()
            self.leave()
            return ("not", inner)
        return self.p_cmp()

    def p_cmp(self):
        node = self.p_add()
        kind, text = self.peek()
        if kind == "OP" and text in CMP_OPS:
            self.take()
            node = ("bin", text, node, self.p_add())
        return node

    def p_add(self):
        node = self.p_mul()
        while self.is_op("+", "-"):
            op = self.take()[1]
            node = ("bin", op, node, self.p_mul())
        return node

    def p_mul(self):
        node = self.p_unary()
        while self.is_op("*", "/"):
            op = self.take()[1]
            node = ("bin", op, node, self.p_unary())
        return node

    def p_unary(self):
        if self.is_op("-"):
            self.take()
            self.enter()
            inner = self.p_unary()
            self.leave()
            return ("neg", inner)
        return self.p_primary()

    def p_primary(self):
        kind, text = self.take()
        if kind == "NUM":
            return number_literal(text)
        if kind == "STR":
            return ("lit", "str", text, nfc(unescape(text)))
        if kind == "COL":
            return ("col", text)
        if kind == "IDENT":
            if text == "true":
                return ("lit", "bool", text, True)
            if text == "false":
                return ("lit", "bool", text, False)
            if text == "missing":
                return ("lit", "missing", text, None)
            if text in RESERVED:
                raise syntax(f"reserved word {text!r}")
            if self.is_op("("):
                if text not in CALLS:
                    raise syntax(f"unknown function {text!r}")
                self.take()
                self.enter()
                args = [self.p_or()]
                while self.is_op(","):
                    self.take()
                    args.append(self.p_or())
                self.expect_op(")")
                self.leave()
                if text == "coalesce":
                    if len(args) < 2:
                        raise syntax("coalesce takes two or more arguments")
                elif len(args) != 1:
                    raise syntax(f"{text} takes one argument")
                return ("call", text, args)
            return ("col", text)
        if kind == "OP" and text == "(":
            self.enter()
            node = self.p_or()
            self.expect_op(")")
            self.leave()
            return node
        if kind is None:
            raise syntax("unexpected end of expression")
        raise syntax(f"unexpected token {text!r}")


def unescape(token):
    body = token[1:-1]
    return body.replace('\\"', '"').replace("\\\\", "\\")


def adjusted_exponent(text):
    """The adjusted exponent of a numeric literal, computed from its text
    with Python ints, as tm-formats' adjusted_exponent does: the exponent
    less the fraction's length, plus the count of significant digits less
    one, a zero coefficient counting one digit (so 0e5 is 5, 0.0e5 is 4, as
    Decimal.adjusted() gives). Does not construct a Decimal, so it holds
    any exponent the caller lets through; the caller must first have
    refused an exponent of more than 18 significant digits, as
    number_literal does. The exponent's sign and leading zeros
    are stripped before int() converts it: CPython's int-string limit
    (4,300 digit characters) counts leading zeros, which the caller's
    18-significant-digit check does not, so 1e followed by 4,300 zeros and
    1 would otherwise raise ValueError (checker-diffs D22, re-audit of
    2026-11-27); canonical_json._parse_int guards the same limit."""
    mantissa, _, exponent = text.lower().partition("e")
    sign = -1 if exponent.startswith("-") else 1
    exp = sign * int(exponent.lstrip("+-").lstrip("0") or "0")
    integer, _, frac = mantissa.partition(".")
    significant = max(len((integer + frac).lstrip("0")), 1)
    return exp - len(frac) + significant - 1


def number_literal(text):
    """INT, DEC, or EXPNUM. An EXPNUM is a dec converted exactly to positional
    notation. Every numeric literal's adjusted exponent must lie within the
    context, Emin -6143 to Emax 6144 (E6004; rulings 36 and 56).

    The range is checked on the text before Decimal() is called, which is
    only for a literal that passed: Decimal() raises InvalidOperation when
    the adjusted exponent is past libmpdec's MAX_EMAX (999999999999999999,
    18 digits). An exponent of more than 18 significant digits is refused
    first, without being converted; one of 18 digits or fewer is converted
    with Python ints, which have no such limit, its sign and leading zeros
    stripped first so CPython's int-string limit cannot be reached, and the
    adjusted exponent is computed from the text (checker-diffs D22 and its
    re-audits)."""
    _, _, exponent = text.lower().partition("e")
    if len(exponent.lstrip("+-").lstrip("0")) > EXPONENT_DIGITS:
        raise CheckError(
            "E6004", f"literal {text[:40]} has an adjusted exponent outside the context"
        )
    adjusted = adjusted_exponent(text)
    if adjusted > EMAX or adjusted < EMIN:
        raise CheckError(
            "E6004", f"literal {text[:40]} has an adjusted exponent outside the context"
        )
    d = Decimal(text)
    if "e" in text or "E" in text:
        return ("lit", "dec", text, to_positional(d))
    if "." in text:
        return ("lit", "dec", text, Decimal(text))
    # int(Decimal) is exact and, unlike int(str), not bound by CPython's
    # int-string limit (4,300 digits): an INT literal of up to 6,145 digits
    # is in range (ruling 56) and must evaluate.
    return ("lit", "int", text, int(d))


def parse(text):
    """Parse an expression string. Raises CheckError E6006 (syntax) or E6004
    (literal out of range) with `field` unset."""
    return Parser(text).parse()


# --- static types (11.18.2 Types) -------------------------------------------


def type_error(msg):
    return CheckError("E6004", f"operand type error: {msg}")


def infer(node, schema):
    """The static type of `node` over `schema` (dict name -> type), or None
    for an expression that has no type (the literal `missing`). Raises
    E6005 for an unknown column and E6004 for an operand type error."""
    kind = node[0]
    if kind == "lit":
        return None if node[1] == "missing" else node[1]
    if kind == "col":
        name = node[1]
        if name not in schema:
            raise CheckError("E6005", f"unknown column {name!r}")
        t = schema[name]
        return "dec" if t == "float64" else t
    if kind == "neg":
        t = infer(node[1], schema)
        if t is None or t in NUMBER_TYPES:
            return t
        raise type_error(f"unary - on {t}")
    if kind == "not":
        t = infer(node[1], schema)
        if t is None or t == "bool":
            return "bool"
        raise type_error(f"not on {t}")
    if kind == "call":
        name, args = node[1], node[2]
        types = [infer(a, schema) for a in args]
        if name == "coalesce":
            common = None
            for t in types:
                if t is None:
                    continue
                if common is None:
                    common = t
                elif common == t:
                    continue
                elif common in NUMBER_TYPES and t in NUMBER_TYPES:
                    common = "dec"
                else:
                    raise type_error(f"coalesce of {common} and {t}")
            return common
        t = types[0]
        if t is not None and t not in NUMBER_TYPES:
            raise type_error(f"{name} on {t}")
        if name == "abs":
            return t
        return "dec"
    op, left, right = node[1], node[2], node[3]
    lt, rt = infer(left, schema), infer(right, schema)
    if op in ("and", "or"):
        for t in (lt, rt):
            if t is not None and t != "bool":
                raise type_error(f"{op} on {t}")
        return "bool"
    if op in CMP_OPS:
        if lt is None or rt is None:
            return "bool"
        if lt in NUMBER_TYPES and rt in NUMBER_TYPES:
            return "bool"
        if lt != rt:
            raise type_error(f"{lt} {op} {rt}")
        if lt == "bool" and op not in ("=", "!="):
            raise type_error(f"{op} on bool")
        return "bool"
    # arithmetic
    for t in (lt, rt):
        if t is not None and t not in NUMBER_TYPES:
            raise type_error(f"{op} on {t}")
    if op == "/":
        return "dec"
    if lt is None:
        return rt
    if rt is None:
        return lt
    return "int" if lt == "int" and rt == "int" else "dec"


# --- evaluation (11.18.2) ---------------------------------------------------


def bind(node, schema):
    """The tree prepared for evaluation over tables of `schema`: every
    `coalesce` whose static type is `dec` is marked, as a fourth element,
    to widen the value it chooses, so an `int` cell chosen beside a `dec`
    column is a `dec` at run time and the arithmetic around it rounds at 34
    digits (11.18.2 Precision, "arithmetic is performed in the expression's
    static type"; ruling D19 of 2026-11-20). `infer` must have accepted the
    tree over `schema` first."""
    kind = node[0]
    if kind in ("lit", "col"):
        return node
    if kind in ("neg", "not"):
        return (kind, bind(node[1], schema))
    if kind == "call":
        args = [bind(a, schema) for a in node[2]]
        if node[1] == "coalesce" and infer(node, schema) == "dec":
            return ("call", "coalesce", args, True)
        return ("call", node[1], args)
    return (kind, node[1], bind(node[2], schema), bind(node[3], schema))


def evaluate(node, row, result_type=None):
    """Evaluate over `row` (dict name -> Value); `node` comes from `bind`.
    `result_type` is the static type of the whole expression; a number
    result is widened to it (an int widened to dec has scale 0). Raises
    E5002 on decimal Overflow."""
    value = _eval(node, row)
    if result_type == "dec" and value.t == "int":
        return Value("dec", Decimal(value.v))
    return value


def _eval(node, row):
    kind = node[0]
    if kind == "lit":
        k = node[1]
        if k == "missing":
            return MISSING
        return Value(k, node[3])
    if kind == "col":
        return row[node[1]]
    if kind == "neg":
        v = _eval(node[1], row)
        if v.absent:
            return MISSING
        if v.t == "int":
            return Value("int", -v.v)
        return Value("dec", _fix(CONTEXT.minus, v.v))
    if kind == "not":
        v = _eval(node[1], row)
        if v.absent:
            return MISSING
        return Value("bool", not v.v)
    if kind == "call":
        return _call(node, row)
    op, left, right = node[1], node[2], node[3]
    if op in ("and", "or"):
        lv, rv = _eval(left, row), _eval(right, row)
        decisive = op == "or"  # true decides an or, false decides an and
        if (lv.t == "bool" and lv.v is decisive) or (rv.t == "bool" and rv.v is decisive):
            return Value("bool", decisive)
        if lv.absent or rv.absent:
            return MISSING
        return Value("bool", not decisive)
    lv, rv = _eval(left, row), _eval(right, row)
    if lv.absent or rv.absent:
        return MISSING
    if op in CMP_OPS:
        return Value("bool", _compare(op, lv, rv))
    return arith(op, lv, rv)


def _compare(op, a, b):
    if op == "=":
        return equal(a, b)
    if op == "!=":
        return not equal(a, b)
    c = compare_present(a, b)
    return {"<": c < 0, "<=": c <= 0, ">": c > 0, ">=": c >= 0}[op]


def int_result(n):
    """An int result: E5002 when its adjusted exponent exceeds Emax 6144,
    more than 6,145 digits (ruling 57); Python's int has no bound."""
    if abs(n) >= INT_LIMIT:
        raise CheckError("E5002", "arithmetic overflow")
    return Value("int", n)


def arith(op, a, b):
    """+ - * / on two present numbers; both int gives int except for /."""
    if a.t == "int" and b.t == "int" and op != "/":
        if op == "+":
            return int_result(a.v + b.v)
        if op == "-":
            return int_result(a.v - b.v)
        return int_result(a.v * b.v)
    da, db = as_decimal(a), as_decimal(b)
    try:
        if op == "+":
            r = CONTEXT.add(da, db)
        elif op == "-":
            r = CONTEXT.subtract(da, db)
        elif op == "*":
            r = CONTEXT.multiply(da, db)
        else:
            if db.is_zero():
                return MISSING
            r = CONTEXT.divide(da, db)
    except decimal.Overflow:
        raise CheckError("E5002", "arithmetic overflow") from None
    return Value("dec", r)


def _fix(operation, d):
    """A one-operand context operation (minus, abs): rounds to 34 digits,
    E5002 on Overflow like the other arithmetic."""
    try:
        return operation(d)
    except decimal.Overflow:
        raise CheckError("E5002", "arithmetic overflow") from None


def _call(node, row):
    name, args = node[1], node[2]
    if name == "coalesce":
        widen = len(node) > 3 and node[3]
        for a in args:
            v = _eval(a, row)
            if not v.absent:
                if widen and v.t == "int":
                    return Value("dec", Decimal(v.v))
                return v
        return MISSING
    v = _eval(args[0], row)
    if v.absent:
        return MISSING
    if name == "abs":
        if v.t == "int":
            return Value("int", abs(v.v))
        return Value("dec", _fix(CONTEXT.abs, v.v))
    return log_family(name, v)


def log_family(name, v):
    """log, log2, log10, exp through IEEE double, rounded to 15 significant
    digits (11.18.2 `log` family). Domain errors give missing."""
    d = as_decimal(v)
    try:
        x = float(d)
    except OverflowError:
        x = math.inf if d > 0 else -math.inf
    try:
        if name == "exp":
            r = math.exp(x)
        else:
            if x <= 0:
                return MISSING
            r = {"log": math.log, "log2": math.log2, "log10": math.log10}[name](x)
    except (OverflowError, ValueError):
        return MISSING
    out = dec_from_double(r)
    if out is None:
        return MISSING
    return Value("dec", out)


# --- re-serialization (11.18.4 {expr}) --------------------------------------


def needs_backticks(name):
    return not IDENT_RE.fullmatch(name) or name in RESERVED


def render_column(name):
    return f"`{name}`" if needs_backticks(name) else name


def precedence(node):
    kind = node[0]
    if kind in ("lit", "col", "call"):
        return PREC_PRIMARY
    if kind == "neg":
        return PREC_UNARY
    if kind == "not":
        return PREC_NOT
    op = node[1]
    if op == "or":
        return PREC_OR
    if op == "and":
        return PREC_AND
    if op in CMP_OPS:
        return PREC_CMP
    if op in ("+", "-"):
        return PREC_ADD
    return PREC_MUL


def render(node):
    kind = node[0]
    if kind == "lit":
        return node[2]
    if kind == "col":
        return render_column(node[1])
    if kind == "call":
        return node[1] + "(" + ", ".join(render(a) for a in node[2]) + ")"
    if kind == "neg":
        return "-" + _wrap(node[1], PREC_UNARY)
    if kind == "not":
        return "not " + _wrap(node[1], PREC_NOT)
    op, left, right = node[1], node[2], node[3]
    level = precedence(node)
    # Left-associative: the right operand needs parentheses at equal
    # precedence to keep the parse tree; a comparison does not chain.
    lhs = _wrap(left, level if op not in CMP_OPS else level + 1)
    rhs = _wrap(right, level + 1)
    return f"{lhs} {op} {rhs}"


def _wrap(node, minimum):
    text = render(node)
    if precedence(node) < minimum:
        return "(" + text + ")"
    return text
