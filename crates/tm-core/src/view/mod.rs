//! The static view (item 79; 11.20; D18; G3; G9): the gate A page set that
//! `tm view --out DIR` writes from the read interface alone. The view never
//! opens the record, the index, or a library directly (item 78): every
//! figure on a page is the result of a section 10 query, and every page
//! embeds the calls it made as its `tm-data` block, a list of
//! `{"query","params","result"}` in call order, which the G9 parity test
//! compares with the CLI's `--json` output.
//!
//! Every value that comes from the record or a registered file is untrusted
//! text and is escaped where it lands: HTML text and attributes through the
//! templates' escaper or [`escape`], owner- and agent-written prose through
//! the Markdown sanitizer ([`markdown`]), and the `tm-data` block through
//! [`tm_data_text`], which writes `<`, `>`, and `&` as `\u` escapes so a
//! cell holding `</script>` cannot end the block (11.20).

pub mod actions;
pub mod pages;

use std::fmt::Write as _;

use serde_json::{Value, json};

pub use crate::audit::escape;

/// One read-interface call a page made: an entry of its `tm-data` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The section 10 query name.
    pub query: &'static str,
    /// Every parameter of the query under its section 10 name, `null` for
    /// one not given; `{}` for a query that takes none.
    pub params: Value,
    /// The exact JSON the query returned, or, when the query was refused
    /// with a catalog error, the 11.12 error object it returned (11.20).
    pub result: std::result::Result<Value, Value>,
}

impl Call {
    /// The entry's JSON: `{"query","params","result"}`, or
    /// `{"query","params","error"}` for a refused query.
    #[must_use]
    pub fn to_json(&self) -> Value {
        match &self.result {
            Ok(result) => json!({"query": self.query, "params": self.params, "result": result}),
            Err(error) => json!({"query": self.query, "params": self.params, "error": error}),
        }
    }

    /// The result, when the query was not refused.
    #[must_use]
    pub fn ok(&self) -> Option<&Value> {
        self.result.as_ref().ok()
    }
}

/// One page of the export.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The path relative to the export directory (`claims/C1.html`).
    pub path: String,
    /// The complete HTML document.
    pub html: String,
    /// The calls the page made, in order (its `tm-data`).
    pub calls: Vec<Call>,
}

/// The text of a `tm-data` block: the calls as one JSON list, with every
/// `<`, `>`, and `&` written as a `\u` escape, so no value can close the
/// `<script>` element or start another; a JSON reader decodes them back.
#[must_use]
pub fn tm_data_text(calls: &[Call]) -> String {
    let list = Value::Array(calls.iter().map(Call::to_json).collect());
    script_json(&list)
}

/// JSON text safe inside a `<script type="application/json">` element:
/// `<`, `>`, `&`, and the separators U+2028 and U+2029 (line ends to a
/// script parser that predates ES2019) as `\u` escapes.
#[must_use]
pub fn script_json(v: &Value) -> String {
    v.to_string()
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

/// The Markdown sanitizer for owner- and agent-written strings (11.20;
/// 4.4's Browser row): the text is rendered as `CommonMark` and the HTML is
/// cleaned by `ammonia`, which drops every script, event handler, and
/// unknown element; images are dropped too, since a page loads no external
/// resource, and links open with `rel="noopener noreferrer"`. The result
/// is block HTML (one or more `<p>`).
#[must_use]
pub fn markdown(text: &str) -> String {
    let parser = pulldown_cmark::Parser::new(text);
    let mut html = String::with_capacity(text.len() + 16);
    pulldown_cmark::html::push_html(&mut html, parser);
    sanitizer().clean(&html).to_string()
}

/// The sanitizer's configuration: `ammonia`'s default allow list without
/// `img`, links with `rel="noopener noreferrer"`, and a link's URL kept
/// only when its scheme is `http`, `https`, or `mailto` (11.20): a
/// relative URL or one of any other scheme (`javascript:`, `data:`) is
/// dropped and the link's text kept, as an `<a>` without a target. The
/// defaults admit no `MathML` or SVG integration point and no raw-text
/// element (`title`, `textarea`, `xmp`, `iframe`, `noembed`, `noframes`,
/// `plaintext`, `noscript`, `style`, `script`), which a test holds them to.
#[must_use]
pub fn sanitizer() -> &'static ammonia::Builder<'static> {
    static SANITIZER: std::sync::LazyLock<ammonia::Builder<'static>> =
        std::sync::LazyLock::new(|| {
            let mut builder = ammonia::Builder::default();
            builder
                .rm_tags(&["img"])
                .link_rel(Some("noopener noreferrer"))
                .url_schemes(["http", "https", "mailto"].into_iter().collect())
                .url_relative(ammonia::UrlRelative::Deny);
            builder
        });
    &SANITIZER
}

/// [`markdown`] for a string shown inline (a title, a sentence in a table
/// cell): a single paragraph loses its `<p>` wrapper.
#[must_use]
pub fn markdown_inline(text: &str) -> String {
    let html = markdown(text);
    let trimmed = html.trim_end();
    match trimmed
        .strip_prefix("<p>")
        .and_then(|r| r.strip_suffix("</p>"))
    {
        Some(inner) if !inner.contains("<p>") => inner.to_owned(),
        _ => html,
    }
}

/// The relative prefix from a page at `path` back to the export root
/// (`""` for `index.html`, `"../"` for `claims/C1.html`).
#[must_use]
pub fn root_prefix(path: &str) -> String {
    "../".repeat(path.matches('/').count())
}

/// The complete HTML document around a rendered body: the shared style
/// sheet, the navigation, the body, the `tm-data` block, and, for a claim
/// page, the `tm-review` block and the review script (11.20). No inline
/// event handlers and no external resources.
#[must_use]
pub fn document(
    title: &str,
    path: &str,
    body: &str,
    calls: &[Call],
    review: Option<&Value>,
) -> String {
    let prefix = root_prefix(path);
    let mut out = String::with_capacity(body.len() + 1024);
    let _ = write!(
        out,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
<title>{title}</title><link rel=\"stylesheet\" href=\"{prefix}static/style.css\"></head>\n<body>\n\
<nav><a href=\"{prefix}index.html\">index</a><a href=\"{prefix}flags.html\">flags</a><a href=\"{prefix}audit.html\">audit</a></nav>\n",
        title = escape(title),
    );
    out.push_str(body);
    let _ = write!(
        out,
        "\n<script type=\"application/json\" id=\"tm-data\">{}</script>\n",
        tm_data_text(calls)
    );
    if let Some(r) = review {
        let _ = write!(
            out,
            "<script type=\"application/json\" id=\"tm-review\">{}</script>\n\
<script src=\"{prefix}static/actions.js\"></script>\n",
            script_json(r)
        );
    }
    out.push_str("</body></html>\n");
    out
}

/// The display text of an 11.6 typed value in its JSON form: the `v`
/// text (positional), `true`/`false`, `missing`, `NaN`, `+Inf`/`-Inf`, a
/// list's members joined by `, `.
#[must_use]
pub fn typed_text(v: &Value) -> String {
    match v.get("t").and_then(Value::as_str) {
        Some("missing") => "missing".to_owned(),
        Some("nan") => "NaN".to_owned(),
        Some("inf") => format!("{}Inf", v.get("s").and_then(Value::as_str).unwrap_or("+")),
        Some("bool") => v
            .get("v")
            .and_then(Value::as_bool)
            .map_or_else(String::new, |b| b.to_string()),
        Some("list") => v
            .get("v")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(typed_text).collect::<Vec<_>>().join(", "))
            .unwrap_or_default(),
        Some(_) => v
            .get("v")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_default(),
        None => match v {
            Value::Null => String::new(),
            Value::String(s) => s.clone(),
            other => other.to_string(),
        },
    }
}

/// A number's text in scientific notation with at most 15 significant
/// digits, for a positional `dec` or `int` too long to read in a cell
/// (11.6: a page may display a number in scientific notation; `tm-data`
/// keeps the positional form). `None` when `text` is not a plain number.
#[must_use]
pub fn scientific(text: &str) -> Option<String> {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", text),
    };
    let (int_part, frac_part) = digits.split_once('.').unwrap_or((digits, ""));
    if int_part.is_empty()
        || !int_part.bytes().all(|b| b.is_ascii_digit())
        || !frac_part.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let all: String = format!("{int_part}{frac_part}");
    let first = all.find(|c: char| c != '0')?;
    let exponent = i64::try_from(int_part.len()).ok()? - i64::try_from(first).ok()? - 1;
    let significant: String = all[first..].chars().take(15).collect();
    let significant = significant.trim_end_matches('0');
    let (lead, rest) = significant.split_at(1);
    let mantissa = if rest.is_empty() {
        lead.to_owned()
    } else {
        format!("{lead}.{rest}")
    };
    Some(format!("{sign}{mantissa}e{exponent}"))
}

/// A typed value as an escaped table cell: `missing` and the non-finite
/// values in a muted span, a number longer than 20 characters shown in
/// scientific notation with the positional text in its `title`, except in
/// an emphasized cell (one in a row or column the assertion names), which
/// keeps the positional text so a reviewer compares it with `expected`
/// digit for digit (11.20).
#[must_use]
pub fn typed_cell(v: &Value, emphasized: bool) -> String {
    let t = v.get("t").and_then(Value::as_str).unwrap_or("");
    let text = typed_text(v);
    match t {
        "missing" | "nan" | "inf" => format!("<span class=\"missing\">{}</span>", escape(&text)),
        "int" | "dec" if !emphasized && text.len() > 20 => match scientific(&text) {
            Some(s) => format!("<span title=\"{}\">{}</span>", escape(&text), escape(&s)),
            None => escape(&text),
        },
        _ => escape(&text),
    }
}

/// How a table of typed values is drawn.
#[derive(Debug, Clone, Default)]
pub struct TableStyle<'a> {
    /// Columns drawn emphasized (the assertion's and a `cells` citation's).
    pub emphasized_columns: &'a [String],
    /// 0-based rows drawn emphasized (the rows the assertion names).
    pub emphasized_rows: &'a [usize],
    /// Every row is a cited row (the final step).
    pub cited: bool,
    /// The 1-based position of the first row, shown in a leading column.
    pub first_position: u64,
}

/// An HTML table of typed-value rows: `columns` are `{"name","type"}`
/// objects, `rows` lists of typed values in column order. Every cell is
/// escaped.
#[must_use]
pub fn typed_table(columns: &[Value], rows: &[Vec<Value>], style: &TableStyle<'_>) -> String {
    let names: Vec<&str> = columns
        .iter()
        .map(|c| c.get("name").and_then(Value::as_str).unwrap_or(""))
        .collect();
    let em: Vec<bool> = names
        .iter()
        .map(|n| style.emphasized_columns.iter().any(|e| e == n))
        .collect();
    let mut out = String::from("<table><thead><tr><th>#</th>");
    for (i, c) in columns.iter().enumerate() {
        let ty = c.get("type").and_then(Value::as_str).unwrap_or("");
        let _ = write!(
            out,
            "<th{}>{} <span class=\"muted\">{}</span></th>",
            if em[i] { " class=\"em\"" } else { "" },
            escape(names[i]),
            escape(ty)
        );
    }
    out.push_str("</tr></thead><tbody>");
    if rows.is_empty() {
        let _ = write!(
            out,
            "<tr><td colspan=\"{}\" class=\"muted\">no rows</td></tr>",
            columns.len() + 1
        );
    }
    for (r, row) in rows.iter().enumerate() {
        let mut classes = Vec::new();
        if style.cited {
            classes.push("cited");
        }
        if style.emphasized_rows.contains(&r) {
            classes.push("emphasized");
        }
        let class = if classes.is_empty() {
            String::new()
        } else {
            format!(" class=\"{}\"", classes.join(" "))
        };
        let position = style.first_position + u64::try_from(r).unwrap_or(0);
        let _ = write!(out, "<tr{class}><td class=\"muted\">{position}</td>");
        let row_emphasized = style.emphasized_rows.contains(&r);
        for (i, _) in columns.iter().enumerate() {
            let cell = row
                .get(i)
                .map_or_else(String::new, |v| typed_cell(v, em[i] || row_emphasized));
            let _ = write!(
                out,
                "<td{}>{cell}</td>",
                if em[i] { " class=\"em\"" } else { "" }
            );
        }
        out.push_str("</tr>");
    }
    out.push_str("</tbody></table>");
    out
}

/// An outcome word as a verdict span whose class names its check
/// (`evidence` or `assertion`) and its outcome: `holds`, `fails`,
/// `not_checkable`, or `error` (with its code). G1 and 11.20: nothing but
/// the `holds` outcome is ever shown as "holds"; an error verdict shows its
/// code; a word is never shown without its check, in the class here and in
/// the text beside it, so a reader and the G1 scan pair the two. `None` is
/// 7.2's "no system check".
#[must_use]
pub fn outcome_html(check: &str, outcome: Option<&str>, error_code: Option<&str>) -> String {
    let check = escape(check);
    match outcome {
        Some("holds") => format!("<span class=\"verdict {check} holds\">holds</span>"),
        Some("fails") => format!("<span class=\"verdict {check} fails\">fails</span>"),
        Some("not_checkable") => {
            format!("<span class=\"verdict {check} not-checkable\">not checkable</span>")
        }
        Some("error") => format!(
            "<span class=\"verdict {check} error\">error ({})</span>",
            escape(error_code.unwrap_or("no code"))
        ),
        Some(other) => format!(
            "<span class=\"verdict {check} error\">{}</span>",
            escape(other)
        ),
        None => "<span class=\"muted\">no system check</span>".to_owned(),
    }
}

/// One cell listing a claim's checks (a claim link on the index, a claim
/// page, or a file page; 11.20; a report page shows the two outcomes in
/// columns of their own, through `outcome_html`): a check that does not hold is listed first, and the cell's
/// class is `checks all-hold` only when every check holds (a qualitative
/// claim's one check is its evidence: `assertion` is the shown outcome,
/// `crate::read::claims::shown_assertion`, `None` only for a claim with no
/// assertion check), else `checks not-all-hold`, inside
/// which the style sheet withholds the holds color. So a cell neither leads
/// with "holds" nor shows it in the holds color unless every check holds.
#[must_use]
pub fn checks_html(
    evidence: Option<&str>,
    assertion: Option<&str>,
    error_code: Option<&str>,
) -> String {
    let evidence_part = format!(
        "evidence {}",
        outcome_html("evidence", evidence, error_code)
    );
    let assertion_part = format!(
        "assertion {}",
        outcome_html("assertion", assertion, error_code)
    );
    let evidence_holds = evidence == Some("holds");
    let assertion_holds = assertion.is_none_or(|a| a == "holds");
    let all_hold = evidence_holds && assertion_holds;
    let (first, second) = if evidence_holds && !assertion_holds {
        (assertion_part, evidence_part)
    } else {
        (evidence_part, assertion_part)
    };
    format!(
        "<span class=\"checks {}\">{first}; {second}</span>",
        if all_hold { "all-hold" } else { "not-all-hold" }
    )
}

/// A count with `,` as the thousands separator (11.18.4's rendering).
#[must_use]
pub fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "a test")]

    use super::*;

    #[test]
    fn tm_data_cannot_close_its_script_element() {
        let calls = [Call {
            query: "files.rows",
            params: json!({"version": "F1@v1"}),
            result: Ok(json!({"cell": "</script><script>alert(1)</script>", "amp": "a&b"})),
        }];
        let text = tm_data_text(&calls);
        assert!(!text.contains('<') && !text.contains('>') && !text.contains('&'));
        let back: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(
            back[0]["result"]["cell"],
            "</script><script>alert(1)</script>"
        );
        assert_eq!(back[0]["result"]["amp"], "a&b");
        assert_eq!(back[0]["query"], "files.rows");
    }

    /// 11.20: a refused query's entry carries `error` and no `result`.
    #[test]
    fn a_refused_call_is_an_error_entry() {
        let call = Call {
            query: "claims.evidence",
            params: json!({"ref": "C2", "limit": 500}),
            result: Err(json!({"code": "E3203", "message": "bytes missing"})),
        };
        let entry = call.to_json();
        assert_eq!(entry["error"]["code"], "E3203", "{entry}");
        assert!(entry.get("result").is_none(), "{entry}");
        assert_eq!(entry["params"]["limit"], 500, "{entry}");
        assert!(call.ok().is_none());
    }

    #[test]
    fn markdown_is_rendered_and_sanitized() {
        let html = markdown(
            "Gene *X* is <script>alert(1)</script> up <a href=\"javascript:x()\" onclick=\"y()\">here</a> ![i](http://x/y.png)",
        );
        assert!(html.contains("<em>X</em>"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("onclick"));
        assert!(!html.contains("javascript:"));
        assert!(!html.contains("<img"));
        let inline = markdown_inline("plain *text*");
        assert_eq!(inline, "plain <em>text</em>");
        let two = markdown_inline("one\n\ntwo");
        assert!(two.starts_with("<p>one</p>"));
        let link = markdown_inline("[t](https://example.org/)");
        assert!(link.contains("rel=\"noopener noreferrer\""), "{link}");
    }

    /// 11.20's URL rule, one case per scheme: `http`, `https`, and
    /// `mailto` keep their URL; `javascript:`, `data:`, another scheme, a
    /// protocol-relative, a root-relative, a plain relative, and a
    /// fragment URL are dropped with the link text kept.
    #[test]
    fn links_keep_only_http_https_and_mailto_urls() {
        for url in [
            "https://example.org/p",
            "http://example.org/p",
            "mailto:a@example.org",
        ] {
            let html = markdown_inline(&format!("[kept]({url})"));
            assert!(
                html.contains(&format!("href=\"{url}\"")),
                "{url} is kept: {html}"
            );
            assert!(html.contains(">kept</a>"), "{html}");
        }
        for url in [
            "javascript:alert(1)",
            "JAVASCRIPT:alert(1)",
            "data:text/html,x",
            "ftp://example.org/p",
            "//example.org/p",
            "/abs",
            "foo.html",
            "#frag",
        ] {
            let html = markdown_inline(&format!("[text]({url})"));
            assert!(!html.contains("href="), "{url} is dropped: {html}");
            assert!(!html.contains(url), "{url} is gone: {html}");
            assert!(html.contains(">text</a>"), "the text is kept: {html}");
        }
        let schemes = sanitizer().clone_url_schemes();
        assert_eq!(schemes.len(), 3, "{schemes:?}");
        for s in ["http", "https", "mailto"] {
            assert!(schemes.contains(s), "{schemes:?}");
        }
    }

    /// RUSTSEC-2026-0533 (mutation XSS through `MathML` and SVG integration
    /// points, fixed in ammonia 4.2.5): the configuration admits none of
    /// the elements the attack needs, and a nested input loses all of them.
    #[test]
    fn the_sanitizer_allows_no_integration_point_or_raw_text_element() {
        const DENIED: [&str; 12] = [
            "math",
            "svg",
            "title",
            "textarea",
            "xmp",
            "iframe",
            "noembed",
            "noframes",
            "plaintext",
            "noscript",
            "style",
            "script",
        ];
        let tags = sanitizer().clone_tags();
        for t in DENIED {
            assert!(!tags.contains(t), "{t} is allowed");
        }
        assert!(tags.contains("em") && !tags.contains("img"));
        let html = markdown(
            "<math><mtext><svg><title><p onmouseover=\"x()\">a</p></title>\
<style>b{}</style><textarea>&lt;img onerror=y()&gt;</textarea></svg></mtext></math>\
<svg onload=\"z()\"><script>w()</script><noscript>n</noscript></svg> *ok*",
        );
        for t in DENIED {
            assert!(!html.contains(&format!("<{t}")), "{t} survived: {html}");
            assert!(!html.contains(&format!("</{t}")), "{t} survived: {html}");
        }
        for handler in ["onmouseover", "onerror", "onload"] {
            assert!(!html.contains(handler), "{handler} survived: {html}");
        }
        assert!(html.contains("<em>ok</em>"), "{html}");
    }

    #[test]
    fn outcomes_show_holds_only_for_holds_and_name_their_check() {
        assert_eq!(
            outcome_html("evidence", Some("holds"), None),
            "<span class=\"verdict evidence holds\">holds</span>"
        );
        for (o, code) in [
            (Some("fails"), None),
            (Some("not_checkable"), None),
            (Some("error"), Some("E5002")),
            (None, None),
        ] {
            let h = outcome_html("assertion", o, code);
            assert!(!h.contains("holds"), "{h}");
            if o.is_some() {
                assert!(h.contains("class=\"verdict assertion "), "{h}");
            }
        }
        assert!(outcome_html("assertion", Some("error"), Some("E5002")).contains("E5002"));
    }

    /// 11.20: the cell leads with holds and carries `all-hold` only when
    /// every check holds; otherwise the check that does not hold comes
    /// first and the cell is `not-all-hold`.
    #[test]
    fn a_checks_cell_leads_with_holds_only_when_every_check_holds() {
        let both = checks_html(Some("holds"), Some("holds"), None);
        assert!(both.starts_with("<span class=\"checks all-hold\">evidence <span class=\"verdict evidence holds\">holds</span>; assertion"), "{both}");
        let qualitative = checks_html(Some("holds"), None, None);
        assert!(
            qualitative.starts_with("<span class=\"checks all-hold\">evidence"),
            "{qualitative}"
        );
        assert!(qualitative.contains("no system check"), "{qualitative}");
        let c2 = checks_html(Some("holds"), Some("fails"), None);
        assert!(
            c2.starts_with("<span class=\"checks not-all-hold\">assertion <span class=\"verdict assertion fails\">fails</span>; evidence <span class=\"verdict evidence holds\">holds</span>"),
            "{c2}"
        );
        let evidence_fails = checks_html(Some("fails"), Some("holds"), None);
        assert!(evidence_fails.starts_with("<span class=\"checks not-all-hold\">evidence <span class=\"verdict evidence fails\">fails</span>; assertion"), "{evidence_fails}");
        let error = checks_html(Some("holds"), Some("error"), Some("E5002"));
        assert!(error.starts_with("<span class=\"checks not-all-hold\">assertion <span class=\"verdict assertion error\">error (E5002)</span>"), "{error}");
        let none = checks_html(None, None, None);
        assert!(
            none.starts_with("<span class=\"checks not-all-hold\">"),
            "{none}"
        );
    }

    #[test]
    fn numbers_and_cells() {
        assert_eq!(
            scientific("0.000000000000000000000000494065645841247").unwrap(),
            "4.94065645841247e-25"
        );
        assert_eq!(
            scientific("123456789012345678901234567890").unwrap(),
            "1.23456789012345e29"
        );
        assert_eq!(scientific("-1500.0").unwrap(), "-1.5e3");
        assert_eq!(scientific("0.00"), None);
        assert_eq!(scientific("abc"), None);
        assert_eq!(typed_text(&json!({"t":"dec","v":"0.00310"})), "0.00310");
        assert_eq!(typed_text(&json!({"t":"inf","s":"-"})), "-Inf");
        assert_eq!(
            typed_cell(&json!({"t":"str","v":"<b>"}), false),
            "&lt;b&gt;"
        );
        assert!(typed_cell(&json!({"t":"missing"}), false).contains("missing"));
        // 11.20: a long number is scientific in an ordinary cell and
        // positional in an emphasized one.
        let long = json!({"t":"int","v":"123456789012345678901234567890"});
        let plain = typed_cell(&long, false);
        assert!(plain.contains("1.23456789012345e29"), "{plain}");
        assert!(
            plain.contains("title=\"123456789012345678901234567890\""),
            "{plain}"
        );
        assert_eq!(typed_cell(&long, true), "123456789012345678901234567890");
        assert_eq!(thousands(4812), "4,812");
        assert_eq!(thousands(20000), "20,000");
        assert_eq!(thousands(7), "7");
        assert_eq!(root_prefix("claims/C1.html"), "../");
        assert_eq!(root_prefix("index.html"), "");
    }

    #[test]
    fn typed_table_escapes_and_emphasizes() {
        let cols = vec![
            json!({"name": "gene_id", "type": "str"}),
            json!({"name": "padj", "type": "dec"}),
        ];
        let rows = vec![
            vec![json!({"t":"str","v":"<G1>"}), json!({"t":"dec","v":"0.01"})],
            vec![json!({"t":"str","v":"G2"}), json!({"t":"missing"})],
        ];
        let em_cols = vec!["padj".to_owned()];
        let html = typed_table(
            &cols,
            &rows,
            &TableStyle {
                emphasized_columns: &em_cols,
                emphasized_rows: &[1],
                cited: true,
                first_position: 1,
            },
        );
        assert!(html.contains("&lt;G1&gt;"));
        assert!(!html.contains("<G1>"));
        assert!(html.contains("<tr class=\"cited emphasized\">"));
        assert!(html.contains("<th class=\"em\">padj"));
        let long_rows = vec![
            vec![
                json!({"t":"str","v":"G1"}),
                json!({"t":"dec","v":"0.000000000000000000000000494065645841247"}),
            ],
            vec![
                json!({"t":"str","v":"G2"}),
                json!({"t":"dec","v":"0.000000000000000000000000494065645841247"}),
            ],
        ];
        let no_em_cols: Vec<String> = Vec::new();
        let html = typed_table(
            &cols,
            &long_rows,
            &TableStyle {
                emphasized_columns: &no_em_cols,
                emphasized_rows: &[1],
                cited: true,
                first_position: 1,
            },
        );
        assert!(
            html.contains("<td>0.000000000000000000000000494065645841247</td>"),
            "the emphasized row keeps the positional text: {html}"
        );
        assert!(
            html.contains(">4.94065645841247e-25</span>"),
            "the other row is scientific: {html}"
        );
    }
}
