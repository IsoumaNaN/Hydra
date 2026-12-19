use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::json;

use crate::core::provider::{ExecutionContext, SearchContext, SearchProvider, SearchQuery};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, CalculatorResult, ExecuteActionRequest, IconSource,
    SearchResultItem, SearchScope,
};
use crate::providers::clipboard::write_clipboard_text;

const EVAL_TIMEOUT: Duration = Duration::from_millis(50);

struct TimeoutInterrupt {
    deadline: Instant,
}

impl TimeoutInterrupt {
    fn new(timeout: Duration) -> Self {
        Self {
            deadline: Instant::now() + timeout,
        }
    }
}

impl fend_core::Interrupt for TimeoutInterrupt {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.deadline
    }
}

#[derive(Debug, Clone)]
struct ParsedColor {
    r: u8,
    g: u8,
    b: u8,
    alpha: Option<f64>,
    input_kind: ColorInputKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ColorInputKind {
    HexShort,
    HexFull,
    Rgb,
    Hsl,
}

impl ParsedColor {
    fn hex_rgb(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    fn hex_display(&self) -> String {
        if let Some(a) = self.alpha {
            let a_byte = (a.clamp(0.0, 1.0) * 255.0).round() as u8;
            if a_byte < 255 {
                return format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, a_byte);
            }
        }
        self.hex_rgb()
    }

    fn rgb_string(&self) -> String {
        if let Some(a) = self.alpha {
            if (a - 1.0).abs() > 1e-3 {
                return format!("rgba({}, {}, {}, {})", self.r, self.g, self.b, format_alpha(a));
            }
        }
        format!("rgb({}, {}, {})", self.r, self.g, self.b)
    }

    fn hsl_string(&self) -> String {
        let (h, s, l) = rgb_to_hsl(self.r, self.g, self.b);
        if let Some(a) = self.alpha {
            if (a - 1.0).abs() > 1e-3 {
                return format!("hsla({h}, {s}%, {l}%, {})", format_alpha(a));
            }
        }
        format!("hsl({h}, {s}%, {l}%)")
    }
}

#[derive(Debug, Clone)]
struct EvaluatedCalc {
    result: CalculatorResult,
    color_formats: Option<ColorFormats>,
}

#[derive(Debug, Clone)]
struct ColorFormats {
    hex: String,
    rgb: String,
    hsl: String,
}

pub struct CalculatorProvider {
    /// Small single-entry cache shared between `evaluate_calculator` and `search`
    /// so each search request only runs `fend-core` once.
    last_eval: Mutex<Option<(String, Option<EvaluatedCalc>)>>,
}

impl Default for CalculatorProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl CalculatorProvider {
    pub fn new() -> Self {
        Self {
            last_eval: Mutex::new(None),
        }
    }

    fn evaluate_cached(&self, raw_input: &str) -> Option<EvaluatedCalc> {
        let trimmed = raw_input.trim();
        if trimmed.is_empty() {
            return None;
        }

        {
            let cache = self.last_eval.lock();
            if let Some((ref key, ref val)) = *cache {
                if key == trimmed {
                    return val.clone();
                }
            }
        }

        let computed = evaluate_expression(trimmed);
        *self.last_eval.lock() = Some((trimmed.to_string(), computed.clone()));
        computed
    }
}

impl SearchProvider for CalculatorProvider {
    fn id(&self) -> &'static str {
        "calculator"
    }

    fn name(&self) -> &'static str {
        "Calculator"
    }

    fn evaluate_calculator(
        &self,
        query: &SearchQuery,
        _ctx: &SearchContext,
    ) -> Option<CalculatorResult> {
        if query.scope != SearchScope::Root || query.prefix.is_some() {
            return None;
        }
        self.evaluate_cached(&query.text).map(|e| e.result)
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        if query.scope != SearchScope::Root || query.prefix.is_some() || query.text.is_empty() {
            return Vec::new();
        }

        let Some(eval) = self.evaluate_cached(&query.text) else {
            return Vec::new();
        };

        let res = &eval.result;
        let full_expr = format!("{} = {}", res.expression, res.answer);

        let mut actions = vec![
            ActionDescriptor::new("copy_answer", "Copy Answer")
                .shortcut("Enter")
                .icon("copy")
                .payload(json!({
                    "answer": res.answer,
                    "expression": res.expression,
                    "full": full_expr,
                })),
            ActionDescriptor::new("copy_full", "Copy Expression & Answer")
                .shortcut("Ctrl+Enter")
                .icon("calculator")
                .payload(json!({
                    "answer": res.answer,
                    "expression": res.expression,
                    "full": full_expr,
                })),
        ];

        if let Some(ref cf) = eval.color_formats {
            actions.push(
                ActionDescriptor::new("copy_hex", format!("Copy HEX ({})", cf.hex))
                    .icon("pipette")
                    .payload(json!({ "hex": cf.hex })),
            );
            actions.push(
                ActionDescriptor::new("copy_rgb", format!("Copy RGB ({})", cf.rgb))
                    .icon("palette")
                    .payload(json!({ "rgb": cf.rgb })),
            );
            actions.push(
                ActionDescriptor::new("copy_hsl", format!("Copy HSL ({})", cf.hsl))
                    .icon("palette")
                    .payload(json!({ "hsl": cf.hsl })),
            );
        }

        let icon = if let Some(ref hex) = res.color_hex {
            IconSource::Color(hex.clone())
        } else {
            IconSource::Lucide("calculator".to_string())
        };

        let subtitle = match &res.secondary {
            Some(sec) => Some(format!("{} · {}", res.expression, sec)),
            None => Some(res.expression.clone()),
        };

        vec![SearchResultItem {
            id: format!("calc:{}", res.expression),
            provider_id: self.id().to_string(),
            title: res.answer.clone(),
            subtitle,
            category: "Calculator".to_string(),
            score: 2500.0,
            match_indices: Vec::new(),
            icon,
            accessory_text: Some(res.format_label.clone()),
            accessory_tag: Some("Copy".to_string()),
            pinned: false,
            actions,
        }]
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        _ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let payload = action.payload.as_ref();

        let text_to_copy = match action.action_id.as_str() {
            "copy_answer" | "copy" | "copy-answer" => payload
                .and_then(|p| p.get("answer").or_else(|| p.get("text")))
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            "copy_full" | "copy-expression" => payload
                .and_then(|p| p.get("full"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .or_else(|| {
                    let expr = payload?.get("expression")?.as_str()?;
                    let ans = payload?.get("answer")?.as_str()?;
                    Some(format!("{expr} = {ans}"))
                }),
            "copy_hex" => payload
                .and_then(|p| p.get("hex").or_else(|| p.get("text")))
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            "copy_rgb" => payload
                .and_then(|p| p.get("rgb").or_else(|| p.get("text")))
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            "copy_hsl" => payload
                .and_then(|p| p.get("hsl").or_else(|| p.get("text")))
                .and_then(|v| v.as_str())
                .map(ToString::to_string),
            other => {
                return Err(format!("Unknown calculator action: '{other}'"));
            }
        }
        .ok_or_else(|| "Missing calculator value in action payload".to_string())?;

        write_clipboard_text(&text_to_copy)?;
        Ok(ActionOutcome::toast(format!("Copied {text_to_copy}")))
    }
}

/// Returns true if the given string is a valid CSS color literal (`#RGB`, `#RRGGBB`,
/// `#RRGGBBAA`, `rgb(...)`, `rgba(...)`, `hsl(...)`, `hsla(...)`).
pub(crate) fn is_color_literal(input: &str) -> bool {
    parse_color(input).is_some()
}

fn evaluate_expression(input: &str) -> Option<EvaluatedCalc> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.len() > 256 || trimmed.contains('\n') || trimmed.contains('\r')
    {
        return None;
    }

    // 1. Built-in color parser takes precedence
    if let Some(color) = parse_color(trimmed) {
        return Some(build_color_result(trimmed, color));
    }

    // 2. Guard against false positives on plain app names / single words / URLs / paths
    if !looks_like_math_expression(trimmed) {
        return None;
    }

    // 3. Evaluate via fend-core with strict 50ms timeout interrupt
    let normalized_expr = normalize_fend_input(trimmed);
    let mut ctx = fend_core::Context::new();
    let interrupt = TimeoutInterrupt::new(EVAL_TIMEOUT);

    let fend_res =
        fend_core::evaluate_with_interrupt(&normalized_expr, &mut ctx, &interrupt).ok()?;

    if fend_res.output_is_empty() {
        return None;
    }

    let raw_out = fend_res.get_main_result().trim();
    if raw_out.is_empty() || raw_out.len() > 200 || raw_out.contains('\n') {
        return None;
    }

    // Filter out lambdas / internal function representations
    if raw_out.starts_with('\\') || raw_out.contains("<function") {
        return None;
    }

    let (is_approx, clean_answer) = if let Some(rest) = raw_out.strip_prefix("approx. ") {
        (true, rest.trim().to_string())
    } else {
        (false, raw_out.to_string())
    };

    if !is_meaningful_result(trimmed, &clean_answer) {
        return None;
    }

    let format_label = classify_format_label(trimmed, &clean_answer);
    let secondary = build_secondary_info(&clean_answer, is_approx);

    Some(EvaluatedCalc {
        result: CalculatorResult {
            expression: trimmed.to_string(),
            answer: clean_answer,
            secondary,
            color_hex: None,
            format_label,
        },
        color_formats: None,
    })
}

fn build_color_result(expression: &str, color: ParsedColor) -> EvaluatedCalc {
    let hex_rgb = color.hex_rgb();
    let hex_full = color.hex_display();
    let rgb = color.rgb_string();
    let hsl = color.hsl_string();

    let (answer, secondary) = match color.input_kind {
        ColorInputKind::HexShort => (hex_full.clone(), Some(format!("{rgb} · {hsl}"))),
        ColorInputKind::HexFull => (rgb.clone(), Some(format!("{hsl} · {hex_full}"))),
        ColorInputKind::Rgb => (hex_full.clone(), Some(hsl.clone())),
        ColorInputKind::Hsl => (hex_full.clone(), Some(rgb.clone())),
    };

    EvaluatedCalc {
        result: CalculatorResult {
            expression: expression.to_string(),
            answer,
            secondary,
            color_hex: Some(hex_rgb),
            format_label: "Color".to_string(),
        },
        color_formats: Some(ColorFormats {
            hex: hex_full,
            rgb,
            hsl,
        }),
    }
}

fn looks_like_math_expression(input: &str) -> bool {
    let lower = input.to_ascii_lowercase();

    // Reject URLs, file paths, emails
    if lower.contains("://")
        || lower.starts_with("www.")
        || input.contains('\\')
        || input.contains('@')
    {
        return false;
    }

    // Reject IP addresses and host:port patterns (e.g. 127.0.0.1:8080, 192.168.1.1)
    if is_ip_or_host_port(&lower) {
        return false;
    }

    // Reject Windows drive paths like C:/Users
    if input.len() >= 2 && input.as_bytes()[0].is_ascii_alphabetic() && input.as_bytes()[1] == b':'
    {
        return false;
    }

    // Hex / binary / octal literals (e.g. `0xff`, `0xff to dec`, `0b101010`, `0o755`)
    if has_radix_literal(&lower) {
        return true;
    }

    let has_digit = input.chars().any(|c| c.is_ascii_digit());
    let has_math_op = input.chars().any(|c| {
        matches!(
            c,
            '+' | '-' | '*' | '/' | '^' | '%' | '×' | '÷' | '(' | ')' | '!' | '&' | '|' | '<' | '>'
        )
    });

    // Reject pure alphabetic words without digits or math operators (e.g. "chrome", "code", "in", "bar")
    if !has_digit && !has_math_op {
        return false;
    }

    // Conversion patterns with at least one digit (e.g. "100 km to miles", "72 F in C", "25% of 400")
    if has_digit
        && (lower.contains(" to ")
            || lower.contains(" in ")
            || lower.contains(" as ")
            || lower.contains(" into ")
            || lower.contains(" of ")
            || lower.contains("->"))
    {
        return true;
    }

    // Expression with digits and an arithmetic/grouping operator
    if has_digit && has_math_op {
        // Avoid matching single words with a hyphen like "3d-print" or "v2-beta"
        // where `-` is immediately adjacent to letters on both sides or followed by letters.
        if !has_only_word_hyphens(input) {
            return true;
        }
    }

    // Pure math function calls without digits, e.g. `sin(pi/2)`, `cos(pi)`, `ln(e)`
    if has_math_op && contains_math_keyword(&lower) {
        return true;
    }

    // Natural-language bitwise / modulo keywords with digits: `10 mod 3`, `5 xor 3`
    if has_digit
        && (lower.contains(" mod ")
            || lower.contains(" xor ")
            || lower.contains(" and ")
            || lower.contains(" or ")
            || lower.contains(" plus ")
            || lower.contains(" minus ")
            || lower.contains(" times ")
            || lower.contains(" divided by "))
    {
        return true;
    }

    false
}

fn is_ip_or_host_port(lower: &str) -> bool {
    // Multiple dots with only digits and optional :port (e.g. 127.0.0.1 or 192.168.0.1:8080)
    let without_path = lower.split('/').next().unwrap_or(lower);
    let host = without_path.split(':').next().unwrap_or(without_path);
    let dot_count = host.bytes().filter(|&b| b == b'.').count();
    if dot_count >= 2 && host.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
        return true;
    }
    // Single host:port (like localhost:3000)
    if let Some((h, p)) = without_path.split_once(':') {
        if !h.is_empty()
            && !p.is_empty()
            && p.bytes().all(|b| b.is_ascii_digit())
            && h.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
        {
            return true;
        }
    }
    false
}

fn has_radix_literal(lower: &str) -> bool {
    for token in lower.split(|c: char| {
        c.is_whitespace() || matches!(c, '+' | '-' | '*' | '/' | '(' | ')' | ',' | '&' | '|' | '^')
    }) {
        if let Some(rest) = token.strip_prefix("0x") {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_hexdigit() || c == '_') {
                return true;
            }
        }
        if let Some(rest) = token.strip_prefix("0b") {
            if !rest.is_empty() && rest.chars().all(|c| matches!(c, '0' | '1' | '_')) {
                return true;
            }
        }
        if let Some(rest) = token.strip_prefix("0o") {
            if !rest.is_empty() && rest.chars().all(|c| matches!(c, '0'..='7' | '_')) {
                return true;
            }
        }
    }
    false
}

fn has_only_word_hyphens(input: &str) -> bool {
    // True if the only operator character present is `-` and every `-` is directly attached
    // to an ASCII letter on at least one side (e.g. `gpt-4`, `utf-8`, `3d-model`, `wi-fi`).
    let mut saw_hyphen = false;
    let bytes = input.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'+' | b'*' | b'/' | b'^' | b'%' | b'(' | b')' | b'!' | b'&' | b'|' | b'<' | b'>' => {
                return false;
            }
            b'-' => {
                saw_hyphen = true;
                let left_alpha = i > 0 && bytes[i - 1].is_ascii_alphabetic();
                let right_alpha = i + 1 < bytes.len() && bytes[i + 1].is_ascii_alphabetic();
                if !left_alpha && !right_alpha {
                    return false;
                }
            }
            _ => {}
        }
    }
    saw_hyphen
}

fn contains_math_keyword(lower: &str) -> bool {
    const MATH_TOKENS: &[&str] = &[
        "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "sqrt", "cbrt",
        "log", "log10", "log2", "ln", "exp", "abs", "floor", "ceil", "round", "pi", "tau", "phi",
    ];
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .any(|tok| MATH_TOKENS.contains(&tok))
}

fn normalize_fend_input(input: &str) -> String {
    // Normalize common shorthand symbols & base names that users type
    let mut s = input
        .replace('×', "*")
        .replace('÷', "/")
        .replace('−', "-");

    // Map `->` to ` to ` for quick conversions like `100 km -> miles`
    if s.contains("->") {
        s = s.replace("->", " to ");
    }

    // Normalize common base conversion shorthands at end of expression (`to dec`, `to bin`, `to oct`)
    let lower = s.to_ascii_lowercase();
    for (suffix, replacement) in [
        (" to dec", " to decimal"),
        (" in dec", " in decimal"),
        (" as dec", " as decimal"),
        (" to bin", " to binary"),
        (" in bin", " in binary"),
        (" as bin", " as binary"),
        (" to oct", " to octal"),
        (" in oct", " in octal"),
        (" as oct", " as octal"),
    ] {
        if lower.ends_with(suffix) {
            let cut = s.len() - suffix.len();
            s.truncate(cut);
            s.push_str(replacement);
            break;
        }
    }

    s
}

fn is_meaningful_result(input: &str, answer: &str) -> bool {
    let norm_in = normalize_compare(input);
    let norm_out = normalize_compare(answer);
    if norm_in.is_empty() || norm_out.is_empty() {
        return false;
    }
    norm_in != norm_out
}

fn normalize_compare(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && *c != ',' && *c != '_')
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn classify_format_label(input: &str, answer: &str) -> String {
    let lower_in = input.to_ascii_lowercase();
    let lower_out = answer.to_ascii_lowercase();

    if lower_out.starts_with("0x")
        || lower_in.ends_with(" to hex")
        || lower_in.ends_with(" in hex")
        || lower_in.ends_with(" as hex")
        || lower_in.ends_with(" to hexadecimal")
    {
        return "Hexadecimal".to_string();
    }
    if lower_out.starts_with("0b")
        || lower_in.ends_with(" to bin")
        || lower_in.ends_with(" in bin")
        || lower_in.ends_with(" to binary")
        || lower_in.ends_with(" in binary")
    {
        return "Binary".to_string();
    }
    if lower_out.starts_with("0o")
        || lower_in.ends_with(" to oct")
        || lower_in.ends_with(" in oct")
        || lower_in.ends_with(" to octal")
        || lower_in.ends_with(" in octal")
    {
        return "Octal".to_string();
    }
    if has_radix_literal(&lower_in)
        || lower_in.ends_with(" to dec")
        || lower_in.ends_with(" to decimal")
        || lower_in.ends_with(" in dec")
        || lower_in.ends_with(" in decimal")
    {
        return "Base".to_string();
    }
    if lower_in.contains(" to ")
        || lower_in.contains(" in ")
        || lower_in.contains(" as ")
        || lower_in.contains("->")
    {
        return "Unit".to_string();
    }
    if answer.chars().any(|c| c.is_ascii_alphabetic()) {
        return "Unit".to_string();
    }
    if lower_in.contains('%') {
        return "Percentage".to_string();
    }
    "Number".to_string()
}

fn build_secondary_info(answer: &str, is_approx: bool) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();

    if is_approx {
        parts.push("Approx.".to_string());
    }

    // If pure decimal integer, show formatted thousands (for >= 1000) and hex (for reasonable range)
    if let Ok(n) = answer.parse::<i128>() {
        if n.abs() >= 1_000 {
            parts.push(format_thousands(n));
        }
        if (0..=0xFFFF_FFFF_i128).contains(&n) && n >= 10 {
            parts.push(format!("0x{:X}", n));
        }
    } else if let Some((int_part, frac_part)) = answer.split_once('.') {
        if let Ok(n) = int_part.parse::<i128>() {
            if n.abs() >= 1_000 && frac_part.chars().all(|c| c.is_ascii_digit()) {
                parts.push(format!("{}.{}", format_thousands(n), frac_part));
            }
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn format_thousands(n: i128) -> String {
    let negative = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if negative {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

// -----------------------------------------------------------------------------
// Color Parser & Conversion
// -----------------------------------------------------------------------------

fn parse_color(input: &str) -> Option<ParsedColor> {
    let trimmed = input.trim();
    if let Some(hex) = trimmed.strip_prefix('#') {
        return parse_hex_color(hex);
    }

    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("rgb(") || lower.starts_with("rgba(") {
        return parse_rgb_color(&lower);
    }
    if lower.starts_with("hsl(") || lower.starts_with("hsla(") {
        return parse_hsl_color(&lower);
    }

    None
}

fn parse_hex_color(hex: &str) -> Option<ParsedColor> {
    if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            Some(ParsedColor {
                r,
                g,
                b,
                alpha: None,
                input_kind: ColorInputKind::HexShort,
            })
        }
        4 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            let a = u8::from_str_radix(&hex[3..4], 16).ok()? * 17;
            Some(ParsedColor {
                r,
                g,
                b,
                alpha: Some(a as f64 / 255.0),
                input_kind: ColorInputKind::HexShort,
            })
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(ParsedColor {
                r,
                g,
                b,
                alpha: None,
                input_kind: ColorInputKind::HexFull,
            })
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(ParsedColor {
                r,
                g,
                b,
                alpha: Some(a as f64 / 255.0),
                input_kind: ColorInputKind::HexFull,
            })
        }
        _ => None,
    }
}

fn parse_rgb_color(lower: &str) -> Option<ParsedColor> {
    let inner = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))?
        .strip_suffix(')')?;

    let parts = split_color_args(inner);
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }

    let r = parse_u8_channel(parts[0])?;
    let g = parse_u8_channel(parts[1])?;
    let b = parse_u8_channel(parts[2])?;
    let alpha = if parts.len() == 4 {
        Some(parse_alpha_channel(parts[3])?)
    } else {
        None
    };

    Some(ParsedColor {
        r,
        g,
        b,
        alpha,
        input_kind: ColorInputKind::Rgb,
    })
}

fn parse_hsl_color(lower: &str) -> Option<ParsedColor> {
    let inner = lower
        .strip_prefix("hsla(")
        .or_else(|| lower.strip_prefix("hsl("))?
        .strip_suffix(')')?;

    let parts = split_color_args(inner);
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }

    let h_str = parts[0].strip_suffix("deg").unwrap_or(parts[0]).trim();
    let h: f64 = h_str.parse().ok()?;
    if !h.is_finite() {
        return None;
    }

    let s = parse_percent(parts[1])?;
    let l = parse_percent(parts[2])?;
    let alpha = if parts.len() == 4 {
        Some(parse_alpha_channel(parts[3])?)
    } else {
        None
    };

    let (r, g, b) = hsl_to_rgb(h, s, l);
    Some(ParsedColor {
        r,
        g,
        b,
        alpha,
        input_kind: ColorInputKind::Hsl,
    })
}

fn split_color_args(inner: &str) -> Vec<&str> {
    if inner.contains(',') {
        inner
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    } else {
        inner
            .split(|c: char| c.is_whitespace() || c == '/')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect()
    }
}

fn parse_u8_channel(s: &str) -> Option<u8> {
    let v: i32 = s.trim().parse().ok()?;
    if (0..=255).contains(&v) {
        Some(v as u8)
    } else {
        None
    }
}

fn parse_percent(s: &str) -> Option<f64> {
    let raw = s.trim().strip_suffix('%')?;
    let v: f64 = raw.trim().parse().ok()?;
    if v.is_finite() && (0.0..=100.0).contains(&v) {
        Some(v)
    } else {
        None
    }
}

fn parse_alpha_channel(s: &str) -> Option<f64> {
    let trimmed = s.trim();
    if let Some(pct) = trimmed.strip_suffix('%') {
        let v: f64 = pct.trim().parse().ok()?;
        if v.is_finite() && (0.0..=100.0).contains(&v) {
            return Some(v / 100.0);
        }
        return None;
    }
    let v: f64 = trimmed.parse().ok()?;
    if v.is_finite() && (0.0..=1.0).contains(&v) {
        Some(v)
    } else {
        None
    }
}

fn format_alpha(a: f64) -> String {
    let rounded = (a.clamp(0.0, 1.0) * 100.0).round() / 100.0;
    let s = format!("{rounded:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rn = r as f64 / 255.0;
    let gn = g as f64 / 255.0;
    let bn = b as f64 / 255.0;

    let max = rn.max(gn).max(bn);
    let min = rn.min(gn).min(bn);
    let l = (max + min) / 2.0;

    let (h, s) = if (max - min).abs() < 1e-9 {
        (0.0, 0.0)
    } else {
        let d = max - min;
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if (max - rn).abs() < 1e-9 {
            (gn - bn) / d + if gn < bn { 6.0 } else { 0.0 }
        } else if (max - gn).abs() < 1e-9 {
            (bn - rn) / d + 2.0
        } else {
            (rn - gn) / d + 4.0
        };
        h *= 60.0;
        (h, s)
    };

    (
        (h.round() as i32).rem_euclid(360) as u16,
        (s * 100.0).round().clamp(0.0, 100.0) as u8,
        (l * 100.0).round().clamp(0.0, 100.0) as u8,
    )
}

fn hsl_to_rgb(h: f64, s_pct: f64, l_pct: f64) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = (s_pct / 100.0).clamp(0.0, 1.0);
    let l = (l_pct / 100.0).clamp(0.0, 1.0);

    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;

    let (r1, g1, b1) = match h {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    (
        ((r1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((g1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((b1 + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use tempfile::tempdir;

    use super::*;
    use crate::core::db::Database;
    use crate::core::icons::IconCache;
    use crate::core::types::AppSettings;

    fn make_ctx() -> (SearchContext, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let icons = Arc::new(IconCache::new(
            dir.path().join("icons"),
            dir.path().join("clipboard"),
        ));
        let ctx = SearchContext {
            db,
            settings: AppSettings::default(),
            icons,
        };
        (ctx, dir)
    }

    fn make_query(q: &str) -> SearchQuery {
        SearchQuery {
            raw: q.to_string(),
            text: q.trim().to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        }
    }

    #[test]
    fn evaluates_arithmetic_and_percentages() {
        let provider = CalculatorProvider::new();
        let (ctx, _dir) = make_ctx();

        let res = provider
            .evaluate_calculator(&make_query("(1250000 * 1.08) / 12"), &ctx)
            .expect("should evaluate arithmetic");
        assert_eq!(res.answer, "112500");
        assert_eq!(res.format_label, "Number");
        assert!(res.secondary.as_deref().unwrap_or("").contains("112,500"));

        let pct = provider
            .evaluate_calculator(&make_query("25% of 400"), &ctx)
            .expect("should evaluate percentage");
        assert_eq!(pct.answer, "100");
    }

    #[test]
    fn evaluates_unit_and_base_conversions() {
        let provider = CalculatorProvider::new();
        let (ctx, _dir) = make_ctx();

        let units = provider
            .evaluate_calculator(&make_query("100 km to miles"), &ctx)
            .expect("should evaluate km to miles");
        assert!(
            units.answer.contains("62.13"),
            "unexpected km->miles answer: {}",
            units.answer
        );
        assert_eq!(units.format_label, "Unit");

        let base = provider
            .evaluate_calculator(&make_query("0xff to dec"), &ctx)
            .expect("should evaluate hex to dec");
        assert_eq!(base.answer, "255");
        assert_eq!(base.format_label, "Base");

        let to_hex = provider
            .evaluate_calculator(&make_query("255 to hex"), &ctx)
            .expect("should evaluate dec to hex");
        assert!(
            to_hex.answer.eq_ignore_ascii_case("ff")
                || to_hex.answer.eq_ignore_ascii_case("0xff"),
            "unexpected hex answer: {}",
            to_hex.answer
        );
        assert_eq!(to_hex.format_label, "Hexadecimal");

        let sqrt_res = provider
            .evaluate_calculator(&make_query("sqrt(144)"), &ctx)
            .expect("should evaluate sqrt");
        assert_eq!(sqrt_res.answer, "12");

        let alpha_hex = provider
            .evaluate_calculator(&make_query("#ff573380"), &ctx)
            .expect("should parse 8-digit hex");
        assert_eq!(alpha_hex.color_hex.as_deref(), Some("#FF5733"));
        assert!(alpha_hex.answer.starts_with("rgba(255, 87, 51,"));
    }

    #[test]
    fn timeout_guard_aborts_pathological_exponentiation() {
        let provider = CalculatorProvider::new();
        let (ctx, _dir) = make_ctx();

        let start = Instant::now();
        let res = provider.evaluate_calculator(&make_query("10^10^10"), &ctx);
        let elapsed = start.elapsed();

        assert!(
            res.is_none(),
            "10^10^10 should be interrupted and return None"
        );
        assert!(
            elapsed < Duration::from_millis(500),
            "10^10^10 took too long: {:?}",
            elapsed
        );
    }

    #[test]
    fn parses_hex_rgb_and_hsl_colors() {
        let provider = CalculatorProvider::new();
        let (ctx, _dir) = make_ctx();

        let hex = provider
            .evaluate_calculator(&make_query("#ff5733"), &ctx)
            .expect("should parse #ff5733");
        assert_eq!(hex.color_hex.as_deref(), Some("#FF5733"));
        assert_eq!(hex.answer, "rgb(255, 87, 51)");
        assert_eq!(hex.format_label, "Color");
        assert!(hex.secondary.as_deref().unwrap_or("").contains("hsl(11, 100%, 60%)"));

        let rgb = provider
            .evaluate_calculator(&make_query("rgb(255, 87, 51)"), &ctx)
            .expect("should parse rgb(255, 87, 51)");
        assert_eq!(rgb.color_hex.as_deref(), Some("#FF5733"));
        assert_eq!(rgb.answer, "#FF5733");
        assert_eq!(rgb.format_label, "Color");

        let short = provider
            .evaluate_calculator(&make_query("#f53"), &ctx)
            .expect("should parse #f53");
        assert_eq!(short.color_hex.as_deref(), Some("#FF5533"));
        assert_eq!(short.answer, "#FF5533");

        let hsl = provider
            .evaluate_calculator(&make_query("hsl(11, 100%, 60%)"), &ctx)
            .expect("should parse hsl");
        assert_eq!(hsl.format_label, "Color");
        assert!(hsl.color_hex.is_some());

        // Search result item exposes color actions
        let items = provider.search(&make_query("#ff5733"), &ctx);
        assert_eq!(items.len(), 1);
        let action_ids: Vec<&str> = items[0].actions.iter().map(|a| a.id.as_str()).collect();
        assert!(action_ids.contains(&"copy_answer"));
        assert!(action_ids.contains(&"copy_full"));
        assert!(action_ids.contains(&"copy_rgb"));
        assert!(action_ids.contains(&"copy_hsl"));
    }

    #[test]
    fn rejects_plain_words_and_non_math_queries() {
        let provider = CalculatorProvider::new();
        let (ctx, _dir) = make_ctx();

        for non_math in [
            "chrome",
            "code",
            "edge",
            "in",
            "bar",
            "pi",
            "notepad",
            "wi-fi",
            "gpt-4",
            "42",
            "127.0.0.1:8080",
            "localhost:3000",
            "https://example.com",
            "C:\\Users\\Admin",
        ] {
            let res = provider.evaluate_calculator(&make_query(non_math), &ctx);
            assert!(
                res.is_none(),
                "expected None for non-math query '{non_math}', got {:?}",
                res
            );
        }
    }
}
