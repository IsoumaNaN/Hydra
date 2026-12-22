use std::sync::Arc;

use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher, Utf32Str};
use parking_lot::RwLock;

use crate::core::db::Database;
use crate::core::events::EventBus;
use crate::core::icons::IconCache;
use crate::core::types::{
    ActionOutcome, AppSettings, CalculatorResult, ExecuteActionRequest, SearchResultItem,
    SearchScope,
};
use crate::core::window_mgr::WindowManager;

#[derive(Debug, Clone)]
pub struct SearchQuery {
    /// Raw unmodified user input.
    pub raw: String,
    /// Query text with any matched prefix stripped and trimmed.
    pub text: String,
    /// Lowercased prefix token if a prefix route was matched (e.g. `"f"`, `"cb"`, `"port"`).
    pub prefix: Option<String>,
    /// Active UI scope.
    pub scope: SearchScope,
    /// Maximum desired results.
    pub limit: usize,
}

#[derive(Clone)]
pub struct SearchContext {
    pub db: Arc<Database>,
    pub settings: AppSettings,
    pub icons: Arc<IconCache>,
}

#[derive(Clone)]
pub struct ExecutionContext {
    pub db: Arc<Database>,
    pub settings: AppSettings,
    pub shared_settings: Option<Arc<RwLock<AppSettings>>>,
    pub icons: Arc<IconCache>,
    pub window_mgr: Arc<WindowManager>,
    pub events: Arc<EventBus>,
}

pub trait SearchProvider: Send + Sync {
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;

    /// Prefix keywords routed exclusively to this provider in Root Search when followed by whitespace
    /// (for example `&["f"]`, `&["cb"]`, `&["kill", "proc", "port"]`).
    fn prefixes(&self) -> &'static [&'static str] {
        &[]
    }

    /// Returns true if this provider claims the whitespace-delimited prefix token (e.g. dynamic quicklinks).
    fn matches_prefix(&self, token: &str, _ctx: &SearchContext) -> bool {
        self.prefixes()
            .iter()
            .any(|p| p.eq_ignore_ascii_case(token))
    }

    /// Optional hook to return an inline CalculatorCard result in Root Search.
    fn evaluate_calculator(
        &self,
        _query: &SearchQuery,
        _ctx: &SearchContext,
    ) -> Option<CalculatorResult> {
        None
    }

    fn search(&self, query: &SearchQuery, ctx: &SearchContext) -> Vec<SearchResultItem>;

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String>;
}

/// Reusable nucleo-matcher wrapper for tight search loops (e.g. 50k+ indexed files).
pub struct FuzzyMatcher {
    matcher: Matcher,
    utf32_buf: Vec<char>,
    indices_buf: Vec<u32>,
}

impl FuzzyMatcher {
    pub fn new(match_paths: bool) -> Self {
        let mut config = Config::DEFAULT;
        config.normalize = true;
        config.ignore_case = true;
        if match_paths {
            config = config.match_paths();
            config.normalize = true;
            config.ignore_case = true;
        }
        Self {
            matcher: Matcher::new(config),
            utf32_buf: Vec::with_capacity(128),
            indices_buf: Vec::with_capacity(32),
        }
    }

    pub fn compile_pattern(needle: &str) -> Pattern {
        let folded: String = needle.chars().map(fold_vietnamese_char).collect();
        Pattern::parse(&folded, CaseMatching::Ignore, Normalization::Smart)
    }

    fn fill_folded_buf(&mut self, haystack: &str) {
        self.utf32_buf.clear();
        self.utf32_buf
            .extend(haystack.chars().map(fold_vietnamese_char));
    }

    pub fn score_only(&mut self, pattern: &Pattern, haystack: &str) -> Option<u32> {
        self.fill_folded_buf(haystack);
        let u32_str = Utf32Str::Unicode(&self.utf32_buf);
        pattern.score(u32_str, &mut self.matcher)
    }

    pub fn match_with_indices(
        &mut self,
        pattern: &Pattern,
        haystack: &str,
    ) -> Option<(u32, Vec<u32>)> {
        self.fill_folded_buf(haystack);
        self.indices_buf.clear();
        let u32_str = Utf32Str::Unicode(&self.utf32_buf);
        let score = pattern.indices(u32_str, &mut self.matcher, &mut self.indices_buf)?;
        self.indices_buf.sort_unstable();
        self.indices_buf.dedup();
        Some((score, self.indices_buf.clone()))
    }
}

/// 1-to-1 character folding for Vietnamese precomposed letters (preserving exact char indices).
#[inline]
pub fn fold_vietnamese_char(c: char) -> char {
    match c {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ'
        | 'ẩ' | 'ẫ' | 'ậ' => 'a',
        'À' | 'Á' | 'Ả' | 'Ã' | 'Ạ' | 'Ă' | 'Ằ' | 'Ắ' | 'Ẳ' | 'Ẵ' | 'Ặ' | 'Â' | 'Ầ' | 'Ấ'
        | 'Ẩ' | 'Ẫ' | 'Ậ' => 'A',
        'đ' => 'd',
        'Đ' => 'D',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' => 'e',
        'È' | 'É' | 'Ẻ' | 'Ẽ' | 'Ẹ' | 'Ê' | 'Ề' | 'Ế' | 'Ể' | 'Ễ' | 'Ệ' => 'E',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' => 'i',
        'Ì' | 'Í' | 'Ỉ' | 'Ĩ' | 'Ị' => 'I',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ'
        | 'ở' | 'ỡ' | 'ợ' => 'o',
        'Ò' | 'Ó' | 'Ỏ' | 'Õ' | 'Ọ' | 'Ô' | 'Ồ' | 'Ố' | 'Ổ' | 'Ỗ' | 'Ộ' | 'Ơ' | 'Ờ' | 'Ớ'
        | 'Ở' | 'Ỡ' | 'Ợ' => 'O',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' => 'u',
        'Ù' | 'Ú' | 'Ủ' | 'Ũ' | 'Ụ' | 'Ư' | 'Ừ' | 'Ứ' | 'Ử' | 'Ữ' | 'Ự' => 'U',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' => 'y',
        'Ỳ' | 'Ý' | 'Ỷ' | 'Ỹ' | 'Ỵ' => 'Y',
        other => other,
    }
}

/// Convenience one-shot fuzzy match (UTF-32 normalized, case-insensitive) returning `(score, char_indices)`.
pub fn fuzzy_match(needle: &str, haystack: &str) -> Option<(u32, Vec<u32>)> {
    let trimmed = needle.trim();
    if trimmed.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut fm = FuzzyMatcher::new(false);
    let pat = FuzzyMatcher::compile_pattern(trimmed);
    fm.match_with_indices(&pat, haystack)
}

/// Path-optimized fuzzy match using nucleo's `match_paths()` scoring bonuses.
pub fn fuzzy_match_path(needle: &str, haystack: &str) -> Option<(u32, Vec<u32>)> {
    let trimmed = needle.trim();
    if trimmed.is_empty() {
        return Some((0, Vec::new()));
    }
    let mut fm = FuzzyMatcher::new(true);
    let pat = FuzzyMatcher::compile_pattern(trimmed);
    fm.match_with_indices(&pat, haystack)
}
