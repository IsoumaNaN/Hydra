use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum SearchScope {
    #[default]
    Root,
    Files,
    Clipboard,
    Windows,
    Processes,
    Settings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRequest {
    pub query: String,
    #[serde(default)]
    pub scope: SearchScope,
    #[serde(default)]
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum IconSource {
    CachedIcon(String),
    Lucide(String),
    Emoji(String),
    Color(String),
    ImageFile(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionDescriptor {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shortcut: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub destructive: bool,
    #[serde(default)]
    pub requires_confirm: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payload: Option<serde_json::Value>,
}

impl ActionDescriptor {
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            shortcut: None,
            icon: None,
            destructive: false,
            requires_confirm: false,
            payload: None,
        }
    }

    pub fn shortcut(mut self, shortcut: impl Into<String>) -> Self {
        self.shortcut = Some(shortcut.into());
        self
    }

    pub fn icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn destructive(mut self) -> Self {
        self.destructive = true;
        self
    }

    pub fn requires_confirm(mut self) -> Self {
        self.requires_confirm = true;
        self
    }

    pub fn payload(mut self, payload: serde_json::Value) -> Self {
        self.payload = Some(payload);
        self
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResultItem {
    pub id: String,
    pub provider_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    pub category: String,
    pub score: f64,
    pub match_indices: Vec<u32>,
    pub icon: IconSource,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessory_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub accessory_tag: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    pub actions: Vec<ActionDescriptor>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculatorResult {
    pub expression: String,
    pub answer: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secondary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_hex: Option<String>,
    pub format_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse {
    pub query: String,
    pub scope: SearchScope,
    pub items: Vec<SearchResultItem>,
    pub calculator: Option<CalculatorResult>,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecuteActionRequest {
    pub provider_id: String,
    pub item_id: String,
    pub action_id: String,
    #[serde(default)]
    pub payload: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionOutcome {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<SearchScope>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confirm_action: Option<Box<ExecuteActionRequest>>,
}

impl ActionOutcome {
    pub fn hide() -> Self {
        Self {
            kind: "hide".to_string(),
            message: None,
            scope: None,
            confirm_title: None,
            confirm_message: None,
            confirm_action: None,
        }
    }

    pub fn hide_with_message(msg: impl Into<String>) -> Self {
        Self {
            kind: "hide".to_string(),
            message: Some(msg.into()),
            scope: None,
            confirm_title: None,
            confirm_message: None,
            confirm_action: None,
        }
    }

    pub fn toast(msg: impl Into<String>) -> Self {
        Self {
            kind: "toast".to_string(),
            message: Some(msg.into()),
            scope: None,
            confirm_title: None,
            confirm_message: None,
            confirm_action: None,
        }
    }

    pub fn navigate(scope: SearchScope) -> Self {
        Self {
            kind: "navigate".to_string(),
            message: None,
            scope: Some(scope),
            confirm_title: None,
            confirm_message: None,
            confirm_action: None,
        }
    }

    pub fn refresh(msg: Option<String>) -> Self {
        Self {
            kind: "refresh".to_string(),
            message: msg,
            scope: None,
            confirm_title: None,
            confirm_message: None,
            confirm_action: None,
        }
    }

    pub fn confirm(
        title: impl Into<String>,
        message: impl Into<String>,
        action: ExecuteActionRequest,
    ) -> Self {
        Self {
            kind: "confirm".to_string(),
            message: None,
            scope: None,
            confirm_title: Some(title.into()),
            confirm_message: Some(message.into()),
            confirm_action: Some(Box::new(action)),
        }
    }

    pub fn noop() -> Self {
        Self {
            kind: "noop".to_string(),
            message: None,
            scope: None,
            confirm_title: None,
            confirm_message: None,
            confirm_action: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClipboardEntry {
    pub id: i64,
    pub content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_app: Option<String>,
    pub pinned: bool,
    pub created_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub char_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilePreview {
    pub path: String,
    pub name: String,
    pub is_dir: bool,
    pub size_bytes: u64,
    pub modified_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    pub preview_kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_snippet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub child_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Quicklink {
    pub id: String,
    pub name: String,
    pub keyword: String,
    pub url_template: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(default)]
    pub built_in: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct IndexStats {
    pub app_count: usize,
    pub file_count: usize,
    pub is_indexing: bool,
    pub last_indexed_at: Option<i64>,
}

fn default_theme_preset() -> String {
    "default".to_string()
}

fn default_theme_effects() -> bool {
    true
}

fn default_custom_accent() -> String {
    "#d88aa4".to_string()
}

fn default_custom_bg_opacity() -> f32 {
    0.42
}

fn default_custom_bg_blur() -> u32 {
    2
}

fn default_custom_bg_position() -> String {
    "right".to_string()
}

fn default_custom_effect() -> String {
    "sakura".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub hotkey: String,
    pub clipboard_hotkey: String,
    pub theme: String,
    pub backdrop: String,
    pub launch_at_startup: bool,
    pub indexed_folders: Vec<String>,
    pub ignore_patterns: Vec<String>,
    pub clipboard_enabled: bool,
    pub clipboard_max_items: usize,
    pub clipboard_excluded_apps: Vec<String>,
    #[serde(default = "default_theme_preset")]
    pub theme_preset: String,
    #[serde(default = "default_theme_effects")]
    pub theme_effects: bool,
    #[serde(default = "default_custom_accent")]
    pub custom_accent: String,
    #[serde(default)]
    pub custom_bg_image: Option<String>,
    #[serde(default = "default_custom_bg_opacity")]
    pub custom_bg_opacity: f32,
    #[serde(default = "default_custom_bg_blur")]
    pub custom_bg_blur: u32,
    #[serde(default = "default_custom_bg_position")]
    pub custom_bg_position: String,
    #[serde(default = "default_custom_effect")]
    pub custom_effect: String,
}

impl AppSettings {
    pub fn has_custom_bg_image(&self) -> bool {
        self.custom_bg_image
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }

    pub fn sanitize(&mut self) {
        self.custom_bg_opacity = if self.custom_bg_opacity.is_finite() {
            self.custom_bg_opacity.clamp(0.0, 1.0)
        } else {
            default_custom_bg_opacity()
        };
        self.custom_bg_blur = self.custom_bg_blur.clamp(0, 24);

        let trimmed_accent = self.custom_accent.trim();
        let valid_hex = trimmed_accent.len() == 7
            && trimmed_accent.starts_with('#')
            && trimmed_accent[1..].bytes().all(|b| b.is_ascii_hexdigit());
        if valid_hex {
            self.custom_accent = trimmed_accent.to_ascii_lowercase();
        } else {
            self.custom_accent = default_custom_accent();
        }

        if self
            .custom_bg_image
            .as_deref()
            .is_some_and(|bg| bg.trim().is_empty())
        {
            self.custom_bg_image = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipc_types_serialize_to_expected_camel_case_contract() {
        let icon = IconSource::CachedIcon("http://hydra-icon.localhost/abc.png".to_string());
        let icon_json = serde_json::to_value(&icon).unwrap();
        assert_eq!(icon_json["kind"], "cachedIcon");
        assert_eq!(icon_json["value"], "http://hydra-icon.localhost/abc.png");

        let req: SearchRequest =
            serde_json::from_str(r#"{"query":"code","scope":"files","limit":25}"#).unwrap();
        assert_eq!(req.scope, SearchScope::Files);
        assert_eq!(req.limit, Some(25));

        let resp = SearchResponse {
            query: "2+2".to_string(),
            scope: SearchScope::Root,
            items: vec![],
            calculator: Some(CalculatorResult {
                expression: "2+2".to_string(),
                answer: "4".to_string(),
                secondary: None,
                color_hex: None,
                format_label: "Number".to_string(),
            }),
            elapsed_ms: 2,
        };
        let v = serde_json::to_value(&resp).unwrap();
        assert_eq!(v["scope"], "root");
        assert_eq!(v["elapsedMs"], 2);
        assert_eq!(v["calculator"]["formatLabel"], "Number");
    }

    #[test]
    fn legacy_app_settings_json_deserializes_with_theme_defaults() {
        let legacy_json = r#"{
            "hotkey": "Alt+Space",
            "clipboardHotkey": "Alt+Shift+V",
            "theme": "system",
            "backdrop": "acrylic",
            "launchAtStartup": false,
            "indexedFolders": [],
            "ignorePatterns": ["node_modules"],
            "clipboardEnabled": true,
            "clipboardMaxItems": 500,
            "clipboardExcludedApps": ["1Password"]
        }"#;
        let parsed: AppSettings = serde_json::from_str(legacy_json).unwrap();
        assert_eq!(parsed.theme_preset, "default");
        assert!(parsed.theme_effects);
        assert_eq!(parsed.custom_accent, "#d88aa4");
        assert_eq!(parsed.custom_bg_image, None);
        assert!((parsed.custom_bg_opacity - 0.42).abs() < 1e-6);
        assert_eq!(parsed.custom_bg_blur, 2);
        assert_eq!(parsed.custom_bg_position, "right");
        assert_eq!(parsed.custom_effect, "sakura");
    }

    #[test]
    fn app_settings_sanitize_clamps_and_validates_accent() {
        let mut s = AppSettings {
            custom_bg_opacity: f32::NAN,
            custom_bg_blur: 99,
            custom_accent: "not-a-color".to_string(),
            custom_bg_image: Some("   ".to_string()),
            ..AppSettings::default()
        };
        s.sanitize();
        assert!((s.custom_bg_opacity - 0.42).abs() < 1e-6);
        assert_eq!(s.custom_bg_blur, 24);
        assert_eq!(s.custom_accent, "#d88aa4");
        assert_eq!(s.custom_bg_image, None);
        assert!(!s.has_custom_bg_image());

        s.custom_accent = " #22D3EE ".to_string();
        s.custom_bg_opacity = 1.8;
        s.custom_bg_image = Some("C:\\wall.gif".to_string());
        s.sanitize();
        assert_eq!(s.custom_accent, "#22d3ee");
        assert!((s.custom_bg_opacity - 1.0).abs() < 1e-6);
        assert!(s.has_custom_bg_image());
    }
}
