//! Port of LanguageTool's `Language.toAdvancedTypography` with its Catalan, French and German overrides.

use std::sync::LazyLock;

use regex::{Captures, Regex};

const OPEN_TAG: &str = "<suggestion>";
const CLOSE_TAG: &str = "</suggestion>";

macro_rules! pattern {
    ($name:ident, $re:expr) => {
        static $name: LazyLock<Regex> =
            LazyLock::new(|| Regex::new($re).expect("a static pattern is valid"));
    };
}

pattern!(
    INSIDE_SUGGESTION,
    "<suggestion>([^\n\r\u{85}\u{2028}\u{2029}]+?)</suggestion>"
);
pattern!(MARK, r"\A\p{Mn}");
pattern!(APOSTROPHE, r"([\p{L}0-9-])'([\p{L}«])");
pattern!(NBSPACE1, r"(?-u:\b)([a-zA-Z]\.) ([a-zA-Z]\.)");
pattern!(NBSPACE2, r"(?-u:\b)([a-zA-Z]\.) ");
pattern!(QUOTED_CHAR, " '([^\n\r\u{85}\u{2028}\u{2029}])'");
pattern!(SINGLE_OPENING, "([\u{202f}\u{a0} «\"(])'");
pattern!(SINGLE_CLOSING, "'([\u{202f}\u{a0} !?,.;:\")])");
pattern!(GENITIVE, r"‘s(?-u:\b)([^’])");
pattern!(DOUBLE_OPENING, "([ (])\"");
pattern!(DOUBLE_CLOSING, "\"([\u{202f}\u{a0} !?,.;:)])");
pattern!(CA_APOSTROPHE, r"((?-u:\b)[lmnstdLMNSTD])'");
pattern!(CA_APOSTROPHE_DOUBLE, "((?-u:\\b)[lmnstdLMNSTD])’\"");
pattern!(CA_APOSTROPHE_SINGLE, r"((?-u:\b)[lmnstdLMNSTD])’'");
pattern!(DE_ABBREVIATION, r"(?-u:\b)([a-zA-Z]\.)([a-zA-Z]\.)");
pattern!(FR_APOSTROPHE, &format!("((?-u:\\b){FR_BEFORE_APOS})'"));
pattern!(
    FR_APOSTROPHE_DOUBLE,
    &format!("((?-u:\\b){FR_BEFORE_APOS})’\"")
);
pattern!(
    FR_APOSTROPHE_SINGLE,
    &format!("((?-u:\\b){FR_BEFORE_APOS})’'")
);

const FR_BEFORE_APOS: &str = "([cjnmtsldCJNMTSLD]|qu|jusqu|lorsqu|puisqu|quoiqu|Qu|Jusqu|Lorsqu|Puisqu|Quoiqu|QU|JUSQU|LORSQU|PUISQU|QUOIQU)";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Override {
    None,
    Catalan,
    French,
    German,
}

#[derive(Clone, Copy)]
struct Typography {
    double: (&'static str, &'static str),
    single: (&'static str, &'static str),
    advanced: bool,
    extra: Override,
}

const GUILLEMETS: (&str, &str) = ("«", "»");
const CURLY_DOUBLE: (&str, &str) = ("“", "”");
const CURLY_SINGLE: (&str, &str) = ("‘", "’");

/// `pt` alone is `pt-PT`, the variant the engine runs without one.
fn typography(variant: &str) -> Typography {
    let lower = variant.to_ascii_lowercase().replace('_', "-");
    let mut parts = lower.split('-');
    let base = parts.next().unwrap_or_default();
    let region = parts.next().unwrap_or_default();
    let advanced = |double, single, extra| Typography {
        double,
        single,
        advanced: true,
        extra,
    };
    match base {
        "uk" => Typography {
            double: GUILLEMETS,
            single: CURLY_SINGLE,
            advanced: false,
            extra: Override::None,
        },
        "be" | "es" | "ru" => advanced(GUILLEMETS, CURLY_SINGLE, Override::None),
        "ca" => advanced(GUILLEMETS, CURLY_SINGLE, Override::Catalan),
        "fr" => advanced(GUILLEMETS, CURLY_SINGLE, Override::French),
        "en" | "nl" => advanced(CURLY_DOUBLE, CURLY_SINGLE, Override::None),
        "pt" if matches!(region, "" | "pt") => advanced(GUILLEMETS, CURLY_SINGLE, Override::None),
        "pt" => advanced(CURLY_DOUBLE, CURLY_SINGLE, Override::None),
        "de" if region == "ch" => advanced(GUILLEMETS, ("‚", "‘"), Override::German),
        "de" => advanced(("„", "“"), ("‚", "‘"), Override::German),
        _ => Typography {
            double: ("\"", "\""),
            single: ("'", "'"),
            advanced: false,
            extra: Override::None,
        },
    }
}

/// A rule message as LanguageTool's HTTP API writes it for `variant`.
pub fn to_advanced_typography(variant: &str, input: &str) -> String {
    let typography = typography(variant);
    let (open, close) = typography.double;
    if !typography.advanced {
        return input.replace(OPEN_TAG, open).replace(CLOSE_TAG, close);
    }
    let (open_single, close_single) = typography.single;
    let mut output = input.to_owned();

    let mut preserved: Vec<&str> = Vec::new();
    for caps in INSIDE_SUGGESTION.captures_iter(input) {
        let inner = caps.get(1).map_or("", |m| m.as_str());
        let tagged = format!("{OPEN_TAG}{inner}{CLOSE_TAG}");
        output = output.replacen(&tagged, &format!("\\{}", preserved.len()), 1);
        preserved.push(inner);
    }

    output = output.replace("...", "…");
    output = replace_at_word_start(&NBSPACE1, &output, |caps| {
        format!("{}\u{a0}{}", &caps[1], &caps[2])
    });
    output = replace_at_word_start(&NBSPACE2, &output, |caps| format!("{}\u{a0}", &caps[1]));
    output = APOSTROPHE.replace_all(&output, "${1}’${2}").into_owned();

    if let Some(rest) = output.strip_prefix('\'') {
        output = format!("{open_single}{rest}");
    }
    if let Some(rest) = output.strip_suffix('\'') {
        output = format!("{rest}{close_single}");
    }
    output = QUOTED_CHAR
        .replace_all(&output, |caps: &Captures| {
            format!(" {open_single}{}{close_single}", &caps[1])
        })
        .into_owned();
    output = SINGLE_OPENING
        .replace_all(&output, |caps: &Captures| {
            format!("{}{open_single}", &caps[1])
        })
        .into_owned();
    output = SINGLE_CLOSING
        .replace_all(&output, |caps: &Captures| {
            format!("{close_single}{}", &caps[1])
        })
        .into_owned();
    output = GENITIVE
        .replace_all(&output, |caps: &Captures| {
            if caps[1].starts_with(is_mark) {
                caps[0].to_owned()
            } else {
                format!("’s{}", &caps[1])
            }
        })
        .into_owned();

    if let Some(rest) = output.strip_prefix('"') {
        output = format!("{open}{rest}");
    }
    if let Some(rest) = output.strip_suffix('"') {
        output = format!("{rest}{close}");
    }
    output = DOUBLE_OPENING
        .replace_all(&output, |caps: &Captures| format!("{}{open}", &caps[1]))
        .into_owned();
    output = DOUBLE_CLOSING
        .replace_all(&output, |caps: &Captures| format!("{close}{}", &caps[1]))
        .into_owned();

    for (index, inner) in preserved.iter().enumerate() {
        output = output.replacen(&format!("\\{index}"), &format!("{open}{inner}{close}"), 1);
    }
    output = output.replace(OPEN_TAG, open).replace(CLOSE_TAG, close);

    match typography.extra {
        Override::None => output,
        Override::Catalan => catalan(&output, open, open_single),
        Override::French => french(&output, open, open_single),
        Override::German => german(&output),
    }
}

fn elisions(input: &str, patterns: [&Regex; 3], open: &str, open_single: &str) -> String {
    let [bare, double, single] = patterns;
    let output = replace_at_word_start(bare, input, |caps| format!("{}’", &caps[1]));
    let output = replace_at_word_start(double, &output, |caps| format!("{}’{open}", &caps[1]));
    replace_at_word_start(single, &output, |caps| {
        format!("{}’{open_single}", &caps[1])
    })
}

fn catalan(input: &str, open: &str, open_single: &str) -> String {
    let patterns = [
        &*CA_APOSTROPHE,
        &*CA_APOSTROPHE_DOUBLE,
        &*CA_APOSTROPHE_SINGLE,
    ];
    elisions(input, patterns, open, open_single)
}

fn german(input: &str) -> String {
    let spaced = |caps: &Captures| format!("{}\u{a0}{}", &caps[1], &caps[2]);
    let output = replace_at_word_start(&DE_ABBREVIATION, input, spaced);
    replace_at_word_start(&DE_ABBREVIATION, &output, spaced)
}

fn french(input: &str, open: &str, open_single: &str) -> String {
    let patterns = [
        &*FR_APOSTROPHE,
        &*FR_APOSTROPHE_DOUBLE,
        &*FR_APOSTROPHE_SINGLE,
    ];
    let output = elisions(input, patterns, open, open_single);
    [
        ("\u{a0};", "\u{202f};"),
        ("\u{a0}!", "\u{202f}!"),
        ("\u{a0}?", "\u{202f}?"),
        (";", "\u{202f};"),
        ("!", "\u{202f}!"),
        ("?", "\u{202f}?"),
        (":", "\u{a0}:"),
        ("»", "\u{a0}»"),
        ("«", "«\u{a0}"),
        ("\u{a0}\u{a0}", "\u{a0}"),
        ("\u{202f}\u{202f}", "\u{202f}"),
        ("  ", " "),
        ("\u{a0} ", "\u{a0}"),
        (" \u{a0}", "\u{a0}"),
        (" \u{202f}", "\u{202f}"),
        ("\u{202f} ", "\u{202f}"),
    ]
    .into_iter()
    .fold(output, |text, (from, to)| text.replace(from, to))
}

fn is_mark(c: char) -> bool {
    MARK.is_match(c.encode_utf8(&mut [0; 4]))
}

/// Java's `\b` counts a BMP non-spacing mark after a letter or digit as part of the word.
fn mark_ends_word(text: &str, at: usize) -> bool {
    let mut before = text[..at].chars().rev();
    before.next().is_some_and(|c| is_mark(c) && c <= '\u{ffff}')
        && before
            .find(|c| !is_mark(*c))
            .is_some_and(char::is_alphanumeric)
}

fn replace_at_word_start(re: &Regex, text: &str, replace: impl Fn(&Captures) -> String) -> String {
    re.replace_all(text, |caps: &Captures| {
        let whole = caps.get(0).expect("group 0 is the whole match");
        if mark_ends_word(text, whole.start()) {
            whole.as_str().to_owned()
        } else {
            replace(caps)
        }
    })
    .into_owned()
}
