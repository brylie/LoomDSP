//! The scanner behind the literal rule (visual-system.md, The literal
//! rule): it finds what a source file writes that belongs in the style
//! definition. A function of its own, so its fixtures below test each form
//! it refuses and each it allows.
//!
//! It reads code, not comments or strings: those are blanked first, with
//! the lines kept, so a finding names its line.

/// What a finding is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum What {
    /// A colour built: never allowed outside the definition.
    Colour,
    /// A number as the size argument of a call that takes one, by the call.
    SizeCall(&'static str),
    /// A float given to a struct literal's field named for a size.
    SizeField,
    /// A number constant, by name: allowed only on the behaviour list.
    Constant(String),
    /// Any number at all, in `style.rs`, which names the definition's
    /// fields and so holds no number of its own once #948 lands.
    Number,
}

/// One thing a file writes that the rule reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Finding {
    /// The 1-based line it starts on.
    pub(super) line: usize,
    /// What it is.
    pub(super) what: What,
}

/// The calls that take a size, and the 1-based places of their size
/// arguments. A call that rustfmt breaks over lines is read whole.
const SIZE_CALLS: &[(&str, &[usize])] = &[
    (".size(", &[1]),
    ("text_size(", &[1]),
    (".radius(", &[1]),
    (".border(", &[1]),
    (".padding(", &[1]),
    (".spacing(", &[1]),
    (".min_width(", &[1]),
    (".min_height(", &[1]),
    (".max_width(", &[1]),
    (".max_height(", &[1]),
    ("Length::Fixed(", &[1]),
    // The canvas's own constructors: a shape's radius and border width, an
    // arc's radius and thickness, and a segment's width.
    ("Shape::new(", &[2, 5]),
    ("ArcShape::new(", &[2, 3]),
    ("Segment::new(", &[5]),
    ("Segment::with_width(", &[5]),
    // `loom-ui`'s padding constructors and a filled box's radius.
    ("Padding::symmetric(", &[1, 2]),
    ("Padding::all(", &[1]),
    ("Quad::filled(", &[3]),
];

/// The fields a struct literal gives a size, by name.
const SIZE_FIELDS: &[&str] = &[
    "radius",
    "width",
    "height",
    "size",
    "text_size",
    "line_height",
    "border_width",
    "offset",
    "gap",
    "spacing",
    "dash",
    "blur",
    "min_width",
    "max_width",
    "padding",
    "padding_x",
    "padding_y",
    "top",
    "right",
    "bottom",
    "left",
];

/// The ways to build a colour by its channels or as a fixed colour.
const COLOUR_BUILDERS: &[&str] = &[
    "Color::rgb(",
    "Color::rgba(",
    "Color::rgb8(",
    "Color::rgba8(",
    "Color::WHITE",
    "Color::BLACK",
    "hex(",
];

/// `source` with every comment and string literal blanked to spaces, the
/// line breaks kept, so the scanner reads only code and a finding keeps its
/// line.
fn code_only(source: &str) -> Vec<char> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = chars.clone();
    let blank = |out: &mut Vec<char>, from: usize, to: usize| {
        for c in &mut out[from..to] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let rest = |n: usize| chars.get(i + n).copied();
        match chars[i] {
            '/' if rest(1) == Some('/') => {
                let end = chars[i..]
                    .iter()
                    .position(|&c| c == '\n')
                    .map_or(chars.len(), |p| i + p);
                blank(&mut out, i, end);
                i = end;
            }
            '/' if rest(1) == Some('*') => {
                let mut end = i + 2;
                while end + 1 < chars.len() && !(chars[end] == '*' && chars[end + 1] == '/') {
                    end += 1;
                }
                let end = (end + 2).min(chars.len());
                blank(&mut out, i, end);
                i = end;
            }
            'r' if (rest(1) == Some('"') || rest(1) == Some('#')) && (i == 0 || !is_ident(chars[i - 1])) => {
                let hashes = chars[i + 1..].iter().take_while(|&&c| c == '#').count();
                if chars.get(i + 1 + hashes) != Some(&'"') {
                    i += 1;
                    continue;
                }
                let close: Vec<char> = std::iter::once('"').chain(std::iter::repeat_n('#', hashes)).collect();
                let start = i + 2 + hashes;
                let end = (start..chars.len())
                    .find(|&k| chars[k..].starts_with(&close))
                    .map_or(chars.len(), |k| k + close.len());
                blank(&mut out, i, end);
                i = end;
            }
            '"' => {
                let mut end = i + 1;
                while end < chars.len() && chars[end] != '"' {
                    end += if chars[end] == '\\' { 2 } else { 1 };
                }
                let end = (end + 1).min(chars.len());
                blank(&mut out, i, end);
                i = end;
            }
            '\'' if rest(1) == Some('\\') => {
                let end = chars[i + 2..]
                    .iter()
                    .position(|&c| c == '\'')
                    .map_or(chars.len(), |p| i + 3 + p);
                blank(&mut out, i, end);
                i = end;
            }
            '\'' if rest(2) == Some('\'') => {
                blank(&mut out, i, i + 3);
                i += 3;
            }
            _ => i += 1,
        }
    }
    out
}

/// True for a character that can be part of a name.
fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The 1-based line of character `at`.
fn line_of(code: &[char], at: usize) -> usize {
    code[..at].iter().filter(|&&c| c == '\n').count() + 1
}

/// Every place `pattern` starts in `code`, where the character before it
/// cannot continue a name, so `Shape::new(` is not found inside
/// `ArcShape::new(`.
fn find_all(code: &[char], pattern: &str) -> Vec<usize> {
    let pattern: Vec<char> = pattern.chars().collect();
    let first_is_ident = pattern.first().is_some_and(|&c| is_ident(c));
    (0..code.len().saturating_sub(pattern.len() - 1))
        .filter(|&i| code[i..].starts_with(&pattern))
        .filter(|&i| !first_is_ident || i == 0 || !is_ident(code[i - 1]))
        .collect()
}

/// The arguments of the call whose `(` is at `open`, split at the commas of
/// its own level, each trimmed, and where the call closes.
fn arguments(code: &[char], open: usize) -> (Vec<String>, usize) {
    let mut depth = 0;
    let mut args = Vec::new();
    let mut current = String::new();
    let mut i = open;
    while i < code.len() {
        let c = code[i];
        match c {
            '(' | '[' | '{' => {
                depth += 1;
                if depth > 1 {
                    current.push(c);
                }
            }
            ')' | ']' | '}' => {
                depth -= 1;
                if depth == 0 {
                    args.push(current.trim().to_owned());
                    return (args, i);
                }
                current.push(c);
            }
            ',' if depth == 1 => args.push(std::mem::take(&mut current).trim().to_owned()),
            _ if depth >= 1 => current.push(c),
            _ => {}
        }
        i += 1;
    }
    (args, code.len())
}

/// The value of `text` if the whole of it is one number literal, a minus
/// sign allowed, such as `4.0`, `-2`, or `1_000.5f32`; `None` for anything
/// else, arithmetic included.
pub(super) fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let body = text.strip_prefix('-').unwrap_or(text);
    let body = ["f32", "f64", "usize", "u32", "u8", "i32", "f"]
        .iter()
        .find_map(|suffix| body.strip_suffix(suffix))
        .unwrap_or(body);
    let digits = body.replace('_', "");
    let well_formed = !digits.is_empty()
        && digits.starts_with(|c: char| c.is_ascii_digit())
        && digits.chars().all(|c| c.is_ascii_digit() || c == '.')
        && digits.matches('.').count() <= 1;
    let sign = if text.starts_with('-') { -1.0 } else { 1.0 };
    well_formed
        .then(|| digits.parse::<f64>().ok())
        .flatten()
        .map(|value| sign * value)
}

/// True when `text` is a number literal that is not zero: a zero draws no
/// corner, no border, and no size, so it is allowed wherever a size is.
fn nonzero_number(text: &str) -> bool {
    number(text).is_some_and(|value| value != 0.0)
}

/// The text before `at`, back to the start of its path, with the spaces
/// before that skipped: what a `Color` at `at` follows.
fn before_path(code: &[char], at: usize) -> String {
    let mut i = at;
    // Walk back over the path's earlier segments (`loom_ui_core::`).
    while i >= 2 && code[i - 1] == ':' && code[i - 2] == ':' {
        i -= 2;
        while i > 0 && is_ident(code[i - 1]) {
            i -= 1;
        }
    }
    while i > 0 && code[i - 1].is_whitespace() {
        i -= 1;
    }
    let start = i.saturating_sub(8);
    code[start..i].iter().collect()
}

/// The colours `code` builds: a builder call, a fixed colour, or a `Color`
/// struct literal with a number in a field or a field taken from another
/// colour. A return type (`-> Color {`) and a type's own declaration are
/// not literals.
fn colours(code: &[char], found: &mut Vec<Finding>) {
    for builder in COLOUR_BUILDERS {
        for at in find_all(code, builder) {
            let end = at + builder.chars().count();
            let continues = !builder.ends_with('(') && code.get(end).is_some_and(|&c| is_ident(c));
            if !continues {
                found.push(Finding {
                    line: line_of(code, at),
                    what: What::Colour,
                });
            }
        }
    }
    for at in find_all(code, "Color") {
        let mut open = at + "Color".len();
        if code.get(open).is_some_and(|&c| is_ident(c)) {
            continue;
        }
        while open < code.len() && code[open].is_whitespace() {
            open += 1;
        }
        if code.get(open) != Some(&'{') {
            continue;
        }
        let before = before_path(code, at);
        let words: Vec<&str> = before.split_whitespace().collect();
        let declares = before.trim_end().ends_with("->")
            || matches!(words.last(), Some(&("struct" | "impl" | "for" | "enum" | "dyn")));
        if declares {
            continue;
        }
        let (fields, _) = arguments(code, open);
        let literal = fields.iter().any(|field| {
            field.starts_with("..") || field.split_once(':').is_some_and(|(_, value)| number(value).is_some())
        });
        if literal {
            found.push(Finding {
                line: line_of(code, at),
                what: What::Colour,
            });
        }
    }
}

/// Every size call with a number, other than zero, where it takes a size.
fn size_calls(code: &[char], found: &mut Vec<Finding>) {
    for (call, places) in SIZE_CALLS {
        for at in find_all(code, call) {
            let open = at + call.chars().count() - 1;
            let (args, _) = arguments(code, open);
            let sized = places
                .iter()
                .any(|&place| args.get(place - 1).is_some_and(|arg| nonzero_number(arg)));
            if sized {
                found.push(Finding {
                    line: line_of(code, at),
                    what: What::SizeCall(call),
                });
            }
        }
    }
}

/// Every float, other than zero, given whole to a struct literal's field
/// named for a size: `radius: 4.0,`. A whole number is not read: the same
/// names hold grid units and counts.
fn size_fields(code: &[char], found: &mut Vec<Finding>) {
    for field in SIZE_FIELDS {
        for at in find_all(code, field) {
            let mut i = at + field.len();
            if code.get(i).is_some_and(|&c| is_ident(c)) || (at > 0 && code[at - 1] == '.') {
                continue;
            }
            while i < code.len() && code[i] == ' ' {
                i += 1;
            }
            if code.get(i) != Some(&':') || code.get(i + 1) == Some(&':') {
                continue;
            }
            let start = i + 1;
            let mut end = start;
            while end < code.len() && !matches!(code[end], ',' | '}' | '\n' | ';' | ')') {
                end += 1;
            }
            let value: String = code[start..end].iter().collect();
            let closes = matches!(code.get(end), Some(',' | '}' | '\n'));
            if closes && value.contains('.') && nonzero_number(&value) {
                found.push(Finding {
                    line: line_of(code, at),
                    what: What::SizeField,
                });
            }
        }
    }
}

/// Every `const` or `static` of type `f32` or `f64` whose value starts with
/// a number or a minus sign and a number, in Rust or in WGSL. A constant
/// built from another, such as `KNOB_RADIUS + 1.5`, is not one.
fn constants(code: &[char], found: &mut Vec<Finding>) {
    for keyword in ["const", "static"] {
        for at in find_all(code, keyword) {
            let mut i = at + keyword.len();
            if code.get(i) != Some(&' ') {
                continue;
            }
            let rest: String = code[i..code.len().min(i + 400)].iter().collect();
            i = 0;
            let rest: Vec<char> = rest.chars().collect();
            while i < rest.len() && rest[i].is_whitespace() {
                i += 1;
            }
            let name_start = i;
            while i < rest.len() && is_ident(rest[i]) {
                i += 1;
            }
            let name: String = rest[name_start..i].iter().collect();
            let tail: String = rest[i..].iter().collect();
            let Some(after_colon) = tail.trim_start().strip_prefix(':') else {
                continue;
            };
            let after_type = ["f32", "f64"]
                .iter()
                .find_map(|ty| after_colon.trim_start().strip_prefix(ty))
                .filter(|after| !after.starts_with(is_ident));
            let Some(after_type) = after_type else {
                continue;
            };
            let Some(value) = after_type.trim_start().strip_prefix('=') else {
                continue;
            };
            let value = value.trim_start();
            let value = value.strip_prefix('-').unwrap_or(value);
            if value.starts_with(|c: char| c.is_ascii_digit()) {
                found.push(Finding {
                    line: line_of(code, at),
                    what: What::Constant(name),
                });
            }
        }
    }
}

/// Every WGSL `const` with no type whose value starts with a number or a
/// minus sign and a number, such as `const SPACING = 24.0;`: the shader's
/// abstract numbers, which the typed rule above cannot see.
fn untyped_constants(code: &[char], found: &mut Vec<Finding>) {
    for at in find_all(code, "const") {
        let rest: String = code[at + "const".len()..code.len().min(at + 400)].iter().collect();
        let Some(rest) = rest.strip_prefix(' ') else {
            continue;
        };
        let rest = rest.trim_start();
        let name: String = rest.chars().take_while(|&c| is_ident(c)).collect();
        let Some(value) = rest[name.len()..].trim_start().strip_prefix('=') else {
            continue;
        };
        let value = value.trim_start();
        let value = value.strip_prefix('-').unwrap_or(value);
        if !name.is_empty() && value.starts_with(|c: char| c.is_ascii_digit()) {
            found.push(Finding {
                line: line_of(code, at),
                what: What::Constant(name),
            });
        }
    }
}

/// What a Rust source file writes that the literal rule reads.
pub(super) fn scan_rust(source: &str) -> Vec<Finding> {
    let code = code_only(source);
    let mut found = Vec::new();
    colours(&code, &mut found);
    size_calls(&code, &mut found);
    size_fields(&code, &mut found);
    constants(&code, &mut found);
    found.sort_by_key(|f| f.line);
    found
}

/// What a WGSL shader writes that the literal rule reads: a colour, a
/// `vec4<f32>(` of four numbers, and the number constants.
pub(super) fn scan_wgsl(source: &str) -> Vec<Finding> {
    let code = code_only(source);
    let mut found = Vec::new();
    for vector in ["vec4<f32>(", "vec4f(", "vec4("] {
        for at in find_all(&code, vector) {
            let (args, _) = arguments(&code, at + vector.len() - 1);
            if args.len() == 4 && args.iter().all(|arg| number(arg).is_some()) {
                found.push(Finding {
                    line: line_of(&code, at),
                    what: What::Colour,
                });
            }
        }
    }
    constants(&code, &mut found);
    untyped_constants(&code, &mut found);
    found.sort_by_key(|f| f.line);
    found
}

/// Every number in `style.rs`'s code, in any call, constant, or expression,
/// and the colours it builds. A tuple field such as `.0` is not a number.
pub(super) fn scan_style(source: &str) -> Vec<Finding> {
    let code = code_only(source);
    let mut found = Vec::new();
    colours(&code, &mut found);
    let mut i = 0;
    while i < code.len() {
        let starts = code[i].is_ascii_digit() && (i == 0 || !(is_ident(code[i - 1]) || code[i - 1] == '.'));
        if starts {
            found.push(Finding {
                line: line_of(&code, i),
                what: What::Number,
            });
            while i < code.len()
                && (is_ident(code[i]) || (code[i] == '.' && code.get(i + 1).is_some_and(char::is_ascii_digit)))
            {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    found.sort_by_key(|f| f.line);
    found
}

mod fixtures;
