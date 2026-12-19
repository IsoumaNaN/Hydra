use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, UdpSocket};

use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
use base64::Engine as _;
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, SecondsFormat, TimeZone, Utc};
use md5::{Digest as _, Md5};
use parking_lot::Mutex;
use serde_json::json;
use sha2::Sha256;
use sysinfo::{CpuRefreshKind, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use uuid::Uuid;

use crate::core::provider::{
    fuzzy_match, ExecutionContext, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, ExecuteActionRequest, IconSource, SearchResultItem,
    SearchScope,
};

const LOREM_PARAGRAPH: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat. Duis aute irure dolor in reprehenderit in voluptate velit esse cillum dolore eu fugiat nulla pariatur.";
const LOREM_SHORT: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua.";

#[derive(Debug, Clone)]
struct ProcessSnapshot {
    pid: u32,
    name: String,
    exe_path: Option<String>,
    memory_bytes: u64,
    cpu_pct: f32,
}

#[derive(Debug, Clone)]
struct ListeningPort {
    port: u16,
    pid: u32,
    local_addr: String,
    is_ipv6: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimestampConversion {
    pub epoch_secs: i64,
    pub epoch_millis: i64,
    pub iso_utc: String,
    pub local_formatted: String,
    pub source_label: &'static str,
}

struct CopyItemSpec<'a> {
    id: &'a str,
    title: String,
    subtitle: String,
    icon: &'a str,
    tag: &'a str,
    copy_value: String,
    toast_label: &'a str,
    score: f64,
    include_upper_action: bool,
}

pub struct DevToolsProvider {
    sys: Mutex<System>,
    logical_cpus: f32,
}

impl Default for DevToolsProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl DevToolsProvider {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_list(CpuRefreshKind::nothing());
        let logical_cpus = sys.cpus().len().max(1) as f32;
        Self {
            sys: Mutex::new(sys),
            logical_cpus,
        }
    }

    fn snapshot_processes(&self) -> Vec<ProcessSnapshot> {
        let mut sys = self.sys.lock();
        let refresh_kind = ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory()
            .with_exe(UpdateKind::OnlyIfNotSet);
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, refresh_kind);

        let cpus = self.logical_cpus;
        let mut list: Vec<ProcessSnapshot> = sys
            .processes()
            .iter()
            .map(|(pid, proc_info)| {
                let exe_path = proc_info
                    .exe()
                    .map(|p| p.to_string_lossy().to_string())
                    .filter(|s| !s.is_empty());
                ProcessSnapshot {
                    pid: pid.as_u32(),
                    name: proc_info.name().to_string_lossy().to_string(),
                    exe_path,
                    memory_bytes: proc_info.memory(),
                    cpu_pct: (proc_info.cpu_usage() / cpus).clamp(0.0, 100.0),
                }
            })
            .filter(|p| p.pid != 0)
            .collect();

        list.sort_by(|a, b| {
            b.memory_bytes
                .cmp(&a.memory_bytes)
                .then_with(|| {
                    b.cpu_pct
                        .partial_cmp(&a.cpu_pct)
                        .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        list
    }

    fn search_processes(&self, needle: &str, limit: usize) -> Vec<SearchResultItem> {
        let procs = self.snapshot_processes();
        let trimmed = needle.trim();
        let mut results = Vec::new();

        for (rank, proc_item) in procs.iter().enumerate() {
            let pid_str = proc_item.pid.to_string();
            let (score, indices) = if trimmed.is_empty() {
                (1000.0 - (rank as f64 * 0.5), Vec::new())
            } else if pid_str == trimmed {
                (1500.0, Vec::new())
            } else if let Some((s, idx)) = fuzzy_match(trimmed, &proc_item.name) {
                (s as f64 + 120.0 + (proc_item.memory_bytes as f64 / 100_000_000.0), idx)
            } else if pid_str.contains(trimmed) {
                (140.0, Vec::new())
            } else if let Some(ref exe) = proc_item.exe_path {
                if let Some((s, _)) = fuzzy_match(trimmed, exe) {
                    (s as f64 * 0.8 + 40.0, Vec::new())
                } else {
                    continue;
                }
            } else {
                continue;
            };

            let mem_str = format_memory(proc_item.memory_bytes);
            let accessory_text = format!("{mem_str} · {:.1}% CPU", proc_item.cpu_pct);
            let subtitle = proc_item
                .exe_path
                .clone()
                .unwrap_or_else(|| format!("PID {}", proc_item.pid));

            let kill_payload = json!({
                "pid": proc_item.pid,
                "name": proc_item.name,
            });

            let mut actions = vec![
                ActionDescriptor::new("kill_process", "Kill Process")
                    .shortcut("Enter")
                    .icon("x-circle")
                    .destructive()
                    .payload(kill_payload.clone()),
                ActionDescriptor::new("kill_tree", "Kill Process Tree")
                    .shortcut("Ctrl+Shift+K")
                    .icon("flame")
                    .destructive()
                    .payload(kill_payload),
            ];

            if let Some(ref path) = proc_item.exe_path {
                actions.push(
                    ActionDescriptor::new("open_location", "Open File Location")
                        .shortcut("Ctrl+Enter")
                        .icon("folder-open")
                        .payload(json!({ "pid": proc_item.pid, "path": path })),
                );
            }

            actions.push(
                ActionDescriptor::new("copy_pid", "Copy PID")
                    .shortcut("Ctrl+C")
                    .icon("copy")
                    .payload(json!({ "pid": proc_item.pid })),
            );

            results.push(SearchResultItem {
                id: format!("proc:{}", proc_item.pid),
                provider_id: self.id().to_string(),
                title: proc_item.name.clone(),
                subtitle: Some(subtitle),
                category: "Processes".to_string(),
                score,
                match_indices: indices,
                icon: IconSource::Lucide("cpu".to_string()),
                accessory_text: Some(accessory_text),
                accessory_tag: Some(format!("PID {}", proc_item.pid)),
                pinned: false,
                actions,
            });
        }

        if trimmed.is_empty() && results.len() > limit {
            results.truncate(limit);
        }
        results
    }

    fn search_ports(&self, needle: &str) -> Vec<SearchResultItem> {
        let ports = enumerate_listening_tcp_ports();
        let procs = self.snapshot_processes();
        let proc_map: HashMap<u32, &ProcessSnapshot> =
            procs.iter().map(|p| (p.pid, p)).collect();

        let filter = needle.trim().trim_start_matches(':');
        let mut results = Vec::new();

        for (idx, lp) in ports.iter().enumerate() {
            let proc_info = proc_map.get(&lp.pid);
            let proc_name = proc_info
                .map(|p| p.name.clone())
                .unwrap_or_else(|| format!("PID {}", lp.pid));
            let exe_path = proc_info.and_then(|p| p.exe_path.clone());

            let title = format!(":{} — {} (PID {})", lp.port, proc_name, lp.pid);
            let port_str = lp.port.to_string();
            let pid_str = lp.pid.to_string();

            let (score, indices) = if filter.is_empty() {
                (900.0 - idx as f64, Vec::new())
            } else if port_str == filter {
                let match_indices: Vec<u32> = (1..=port_str.len() as u32).collect();
                (1600.0, match_indices)
            } else if port_str.starts_with(filter) {
                let match_indices: Vec<u32> = (1..=filter.len() as u32).collect();
                (1200.0 - idx as f64 * 0.5, match_indices)
            } else if let Some((s, match_idx)) = fuzzy_match(filter, &title) {
                (s as f64 + 120.0, match_idx)
            } else if pid_str.contains(filter) {
                (150.0, Vec::new())
            } else {
                continue;
            };

            let addr_display = if lp.is_ipv6 {
                format!("[{}]:{}", lp.local_addr, lp.port)
            } else {
                format!("{}:{}", lp.local_addr, lp.port)
            };
            let subtitle = match &exe_path {
                Some(path) => format!("TCP {addr_display} · {path}"),
                None => format!("Listening on TCP {addr_display}"),
            };

            let kill_payload = json!({
                "pid": lp.pid,
                "name": proc_name,
                "port": lp.port,
            });

            let mut actions = vec![
                ActionDescriptor::new("kill_process", format!("Kill Process on :{}", lp.port))
                    .shortcut("Enter")
                    .icon("x-circle")
                    .destructive()
                    .payload(kill_payload.clone()),
                ActionDescriptor::new("kill_tree", "Kill Process Tree")
                    .icon("flame")
                    .destructive()
                    .payload(kill_payload),
                ActionDescriptor::new("copy_port", "Copy Port")
                    .shortcut("Ctrl+C")
                    .icon("copy")
                    .payload(json!({ "port": lp.port })),
                ActionDescriptor::new("copy_pid", "Copy PID")
                    .icon("hash")
                    .payload(json!({ "pid": lp.pid })),
            ];

            if let Some(ref path) = exe_path {
                actions.push(
                    ActionDescriptor::new("open_location", "Open File Location")
                        .icon("folder-open")
                        .payload(json!({ "pid": lp.pid, "path": path })),
                );
            }

            results.push(SearchResultItem {
                id: format!("port:{}:{}", lp.port, lp.pid),
                provider_id: self.id().to_string(),
                title,
                subtitle: Some(subtitle),
                category: "Listening Ports".to_string(),
                score,
                match_indices: indices,
                icon: IconSource::Lucide("network".to_string()),
                accessory_text: Some(format!("PID {}", lp.pid)),
                accessory_tag: Some(format!(":{} TCP", lp.port)),
                pinned: false,
                actions,
            });
        }

        results
    }

    fn build_copy_item(&self, spec: CopyItemSpec<'_>) -> SearchResultItem {
        let mut actions = vec![ActionDescriptor::new("copy_text", "Copy to Clipboard")
            .shortcut("Enter")
            .icon("copy")
            .payload(json!({
                "text": spec.copy_value,
                "toast": spec.toast_label,
            }))];

        if spec.include_upper_action {
            actions.push(
                ActionDescriptor::new("copy_text", "Copy Uppercase")
                    .shortcut("Ctrl+Enter")
                    .icon("clipboard")
                    .payload(json!({
                        "text": spec.copy_value.to_uppercase(),
                        "toast": format!("{} (uppercase)", spec.toast_label),
                    })),
            );
        }

        SearchResultItem {
            id: spec.id.to_string(),
            provider_id: self.id().to_string(),
            title: spec.title,
            subtitle: Some(spec.subtitle),
            category: "Developer Tools".to_string(),
            score: spec.score,
            match_indices: Vec::new(),
            icon: IconSource::Lucide(spec.icon.to_string()),
            accessory_text: None,
            accessory_tag: Some(spec.tag.to_string()),
            pinned: false,
            actions,
        }
    }

    fn build_error_item(&self, id: &str, title: &str, err: String, tag: &str) -> SearchResultItem {
        SearchResultItem {
            id: id.to_string(),
            provider_id: self.id().to_string(),
            title: title.to_string(),
            subtitle: Some(err),
            category: "Developer Tools".to_string(),
            score: 900.0,
            match_indices: Vec::new(),
            icon: IconSource::Lucide("alert-circle".to_string()),
            accessory_text: None,
            accessory_tag: Some(tag.to_string()),
            pinned: false,
            actions: vec![],
        }
    }

    fn search_uuid(&self) -> Vec<SearchResultItem> {
        let v4 = generate_uuid_v4();
        let v7 = generate_uuid_v7();
        vec![
            self.build_copy_item(CopyItemSpec {
                id: "dev:uuid:v4",
                title: v4.clone(),
                subtitle: "UUID v4 (Random) — Press Enter to copy".to_string(),
                icon: "key",
                tag: "UUID v4",
                copy_value: v4,
                toast_label: "Copied UUID v4 to clipboard",
                score: 1200.0,
                include_upper_action: true,
            }),
            self.build_copy_item(CopyItemSpec {
                id: "dev:uuid:v7",
                title: v7.clone(),
                subtitle: "UUID v7 (Time-ordered) — Press Enter to copy".to_string(),
                icon: "key",
                tag: "UUID v7",
                copy_value: v7,
                toast_label: "Copied UUID v7 to clipboard",
                score: 1190.0,
                include_upper_action: true,
            }),
        ]
    }

    fn search_timestamp(&self, input: &str) -> Vec<SearchResultItem> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            let now_utc = Utc::now();
            let now_local = now_utc.with_timezone(&Local);
            let secs = now_utc.timestamp().to_string();
            let millis = now_utc.timestamp_millis().to_string();
            let iso = now_utc.to_rfc3339_opts(SecondsFormat::Secs, true);
            let local_fmt = now_local.format("%Y-%m-%d %H:%M:%S %:z").to_string();

            return vec![
                self.build_copy_item(CopyItemSpec {
                    id: "dev:ts:secs",
                    title: secs.clone(),
                    subtitle: format!("Current Unix Epoch (seconds) · {iso}"),
                    icon: "clock",
                    tag: "EPOCH s",
                    copy_value: secs,
                    toast_label: "Copied Unix timestamp (seconds)",
                    score: 1200.0,
                    include_upper_action: false,
                }),
                self.build_copy_item(CopyItemSpec {
                    id: "dev:ts:millis",
                    title: millis.clone(),
                    subtitle: "Current Unix Epoch (milliseconds) — Press Enter to copy".to_string(),
                    icon: "clock",
                    tag: "EPOCH ms",
                    copy_value: millis,
                    toast_label: "Copied Unix timestamp (milliseconds)",
                    score: 1190.0,
                    include_upper_action: false,
                }),
                self.build_copy_item(CopyItemSpec {
                    id: "dev:ts:iso",
                    title: iso.clone(),
                    subtitle: format!("ISO-8601 UTC · Local: {local_fmt}"),
                    icon: "clock",
                    tag: "ISO UTC",
                    copy_value: iso,
                    toast_label: "Copied ISO-8601 UTC timestamp",
                    score: 1180.0,
                    include_upper_action: false,
                }),
                self.build_copy_item(CopyItemSpec {
                    id: "dev:ts:local",
                    title: local_fmt.clone(),
                    subtitle: "Current Local Time — Press Enter to copy".to_string(),
                    icon: "clock",
                    tag: "LOCAL",
                    copy_value: local_fmt,
                    toast_label: "Copied local timestamp",
                    score: 1170.0,
                    include_upper_action: false,
                }),
            ];
        }

        match convert_timestamp(trimmed) {
            Ok(conv) => {
                let secs = conv.epoch_secs.to_string();
                let millis = conv.epoch_millis.to_string();
                if conv.source_label == "ISO" {
                    vec![
                        self.build_copy_item(CopyItemSpec {
                            id: "dev:ts:conv:secs",
                            title: secs.clone(),
                            subtitle: format!(
                                "Unix Epoch (seconds) from {} · Local: {}",
                                conv.iso_utc, conv.local_formatted
                            ),
                            icon: "clock",
                            tag: "EPOCH s",
                            copy_value: secs,
                            toast_label: "Copied Unix epoch (seconds)",
                            score: 1200.0,
                            include_upper_action: false,
                        }),
                        self.build_copy_item(CopyItemSpec {
                            id: "dev:ts:conv:millis",
                            title: millis.clone(),
                            subtitle: format!("Unix Epoch (milliseconds) from {}", conv.iso_utc),
                            icon: "clock",
                            tag: "EPOCH ms",
                            copy_value: millis,
                            toast_label: "Copied Unix epoch (milliseconds)",
                            score: 1190.0,
                            include_upper_action: false,
                        }),
                        self.build_copy_item(CopyItemSpec {
                            id: "dev:ts:conv:iso",
                            title: conv.iso_utc.clone(),
                            subtitle: format!(
                                "Normalized ISO-8601 UTC · Local: {}",
                                conv.local_formatted
                            ),
                            icon: "clock",
                            tag: "ISO UTC",
                            copy_value: conv.iso_utc,
                            toast_label: "Copied ISO-8601 UTC",
                            score: 1180.0,
                            include_upper_action: false,
                        }),
                    ]
                } else {
                    vec![
                        self.build_copy_item(CopyItemSpec {
                            id: "dev:ts:conv:iso",
                            title: conv.iso_utc.clone(),
                            subtitle: format!(
                                "ISO-8601 UTC ({}) · Local: {}",
                                conv.source_label, conv.local_formatted
                            ),
                            icon: "clock",
                            tag: "ISO UTC",
                            copy_value: conv.iso_utc,
                            toast_label: "Copied ISO-8601 UTC",
                            score: 1200.0,
                            include_upper_action: false,
                        }),
                        self.build_copy_item(CopyItemSpec {
                            id: "dev:ts:conv:local",
                            title: conv.local_formatted.clone(),
                            subtitle: format!("Local Time (epoch {} s / {} ms)", secs, millis),
                            icon: "clock",
                            tag: "LOCAL",
                            copy_value: conv.local_formatted,
                            toast_label: "Copied local date/time",
                            score: 1190.0,
                            include_upper_action: false,
                        }),
                        self.build_copy_item(CopyItemSpec {
                            id: "dev:ts:conv:secs",
                            title: secs.clone(),
                            subtitle: format!("Unix Epoch Seconds (ms: {millis})"),
                            icon: "clock",
                            tag: "EPOCH s",
                            copy_value: secs,
                            toast_label: "Copied Unix epoch (seconds)",
                            score: 1180.0,
                            include_upper_action: false,
                        }),
                    ]
                }
            }
            Err(err) => vec![self.build_error_item(
                "dev:ts:error",
                "Invalid timestamp input",
                err,
                "TS",
            )],
        }
    }

    fn search_ip(&self) -> Vec<SearchResultItem> {
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .unwrap_or_else(|_| "Local Machine".to_string());

        match detect_local_ipv4() {
            Some(ip) => vec![self.build_copy_item(CopyItemSpec {
                id: "dev:ip:local",
                title: ip.clone(),
                subtitle: format!("Local IPv4 Address ({host}) — Press Enter to copy"),
                icon: "network",
                tag: "IPv4",
                copy_value: ip,
                toast_label: "Copied local IP address",
                score: 1200.0,
                include_upper_action: false,
            })],
            None => vec![self.build_error_item(
                "dev:ip:none",
                "No active network interface detected",
                format!("Could not determine non-loopback IPv4 address for {host}"),
                "IPv4",
            )],
        }
    }

    fn search_lorem(&self) -> Vec<SearchResultItem> {
        vec![
            self.build_copy_item(CopyItemSpec {
                id: "dev:lorem:paragraph",
                title: "Lorem Ipsum Paragraph".to_string(),
                subtitle: LOREM_PARAGRAPH.to_string(),
                icon: "file-text",
                tag: "LOREM",
                copy_value: LOREM_PARAGRAPH.to_string(),
                toast_label: "Copied Lorem Ipsum paragraph",
                score: 1200.0,
                include_upper_action: false,
            }),
            self.build_copy_item(CopyItemSpec {
                id: "dev:lorem:short",
                title: "Lorem Ipsum Sentence".to_string(),
                subtitle: LOREM_SHORT.to_string(),
                icon: "file-text",
                tag: "SHORT",
                copy_value: LOREM_SHORT.to_string(),
                toast_label: "Copied Lorem Ipsum sentence",
                score: 1190.0,
                include_upper_action: false,
            }),
        ]
    }
}

pub fn format_memory(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        let mb = b / MB;
        if mb >= 100.0 {
            format!("{} MB", mb.round() as u64)
        } else {
            format!("{mb:.1} MB")
        }
    } else if b >= KB {
        format!("{} KB", (b / KB).round() as u64)
    } else {
        format!("{bytes} B")
    }
}

pub fn generate_uuid_v4() -> String {
    Uuid::new_v4().to_string()
}

pub fn generate_uuid_v7() -> String {
    Uuid::now_v7().to_string()
}

pub fn base64_encode(input: &str) -> String {
    STANDARD.encode(input.as_bytes())
}

pub fn base64_decode(input: &str) -> Result<String, String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() {
        return Err("Base64 input is empty".to_string());
    }

    let bytes = STANDARD
        .decode(&cleaned)
        .or_else(|_| STANDARD_NO_PAD.decode(&cleaned))
        .or_else(|_| URL_SAFE.decode(&cleaned))
        .or_else(|_| URL_SAFE_NO_PAD.decode(&cleaned))
        .map_err(|e| format!("Invalid Base64: {e}"))?;

    match String::from_utf8(bytes) {
        Ok(text) => Ok(text),
        Err(err) => {
            let raw = err.into_bytes();
            Ok(format!("0x{}", hex::encode(raw)))
        }
    }
}

pub fn url_encode(input: &str) -> String {
    urlencoding::encode(input).into_owned()
}

pub fn url_decode(input: &str) -> Result<String, String> {
    urlencoding::decode(input)
        .map(|s| s.into_owned())
        .map_err(|e| format!("Invalid URL-encoded UTF-8: {e}"))
}

pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn md5_hex(input: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn convert_timestamp(input: &str) -> Result<TimestampConversion, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Empty timestamp".to_string());
    }

    if let Ok(num) = trimmed.parse::<i64>() {
        let (dt, source_label) = if num.abs() >= 1_000_000_000_000_000 {
            let secs = num.div_euclid(1_000_000);
            let micros = num.rem_euclid(1_000_000) as u32;
            (
                DateTime::<Utc>::from_timestamp(secs, micros * 1000)
                    .ok_or_else(|| "Timestamp out of valid range".to_string())?,
                "Epoch µs",
            )
        } else if num.abs() >= 1_000_000_000_000 {
            (
                DateTime::<Utc>::from_timestamp_millis(num)
                    .ok_or_else(|| "Timestamp out of valid range".to_string())?,
                "Epoch ms",
            )
        } else {
            (
                DateTime::<Utc>::from_timestamp(num, 0)
                    .ok_or_else(|| "Timestamp out of valid range".to_string())?,
                "Epoch s",
            )
        };

        let local = dt.with_timezone(&Local);
        return Ok(TimestampConversion {
            epoch_secs: dt.timestamp(),
            epoch_millis: dt.timestamp_millis(),
            iso_utc: dt.to_rfc3339_opts(SecondsFormat::Secs, true),
            local_formatted: local.format("%Y-%m-%d %H:%M:%S %:z").to_string(),
            source_label,
        });
    }

    if let Ok(dt_fixed) = DateTime::parse_from_rfc3339(trimmed) {
        let dt_utc = dt_fixed.with_timezone(&Utc);
        let local = dt_utc.with_timezone(&Local);
        return Ok(TimestampConversion {
            epoch_secs: dt_utc.timestamp(),
            epoch_millis: dt_utc.timestamp_millis(),
            iso_utc: dt_utc.to_rfc3339_opts(SecondsFormat::Secs, true),
            local_formatted: local.format("%Y-%m-%d %H:%M:%S %:z").to_string(),
            source_label: "ISO",
        });
    }

    for fmt in [
        "%Y-%m-%d %H:%M:%S",
        "%Y-%m-%dT%H:%M:%S",
        "%Y-%m-%d %H:%M",
        "%Y-%m-%dT%H:%M",
    ] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            let dt_utc = Utc.from_utc_datetime(&naive);
            let local = dt_utc.with_timezone(&Local);
            return Ok(TimestampConversion {
                epoch_secs: dt_utc.timestamp(),
                epoch_millis: dt_utc.timestamp_millis(),
                iso_utc: dt_utc.to_rfc3339_opts(SecondsFormat::Secs, true),
                local_formatted: local.format("%Y-%m-%d %H:%M:%S %:z").to_string(),
                source_label: "ISO",
            });
        }
    }

    if let Ok(date) = NaiveDate::parse_from_str(trimmed, "%Y-%m-%d") {
        if let Some(naive) = date.and_hms_opt(0, 0, 0) {
            let dt_utc = Utc.from_utc_datetime(&naive);
            let local = dt_utc.with_timezone(&Local);
            return Ok(TimestampConversion {
                epoch_secs: dt_utc.timestamp(),
                epoch_millis: dt_utc.timestamp_millis(),
                iso_utc: dt_utc.to_rfc3339_opts(SecondsFormat::Secs, true),
                local_formatted: local.format("%Y-%m-%d %H:%M:%S %:z").to_string(),
                source_label: "ISO",
            });
        }
    }

    Err("Enter a Unix epoch (e.g. 1700000000) or ISO-8601 date (e.g. 2024-01-01T00:00:00Z)"
        .to_string())
}

/// Detects the primary local non-loopback IPv4 address using a zero-packet UDP route lookup.
pub fn detect_local_ipv4() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified() => Some(v4.to_string()),
        _ => None,
    }
}

impl SearchProvider for DevToolsProvider {
    fn id(&self) -> &'static str {
        "dev_tools"
    }

    fn name(&self) -> &'static str {
        "Developer Tools"
    }

    fn prefixes(&self) -> &'static [&'static str] {
        &[
            "kill",
            "proc",
            "port",
            "b64",
            "b64d",
            "url",
            "urld",
            "sha256",
            "md5",
            "ts",
            "timestamp",
        ]
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        if query.scope == SearchScope::Processes {
            let trimmed = query.text.trim();
            let lower = trimmed.to_ascii_lowercase();
            if lower == "port" || lower.starts_with("port ") {
                let port_arg = trimmed
                    .get(4..)
                    .map(str::trim)
                    .unwrap_or("");
                return self.search_ports(port_arg);
            }
            return self.search_processes(trimmed, query.limit);
        }

        if query.scope != SearchScope::Root {
            return Vec::new();
        }

        if let Some(ref prefix) = query.prefix {
            return match prefix.as_str() {
                "kill" | "proc" => self.search_processes(&query.text, query.limit),
                "port" => self.search_ports(&query.text),
                "ts" | "timestamp" => self.search_timestamp(&query.text),
                "b64" => {
                    if query.text.is_empty() {
                        return Vec::new();
                    }
                    let encoded = base64_encode(&query.text);
                    vec![self.build_copy_item(CopyItemSpec {
                        id: "dev:b64:encode",
                        title: encoded.clone(),
                        subtitle: format!(
                            "Base64 Encode of \"{}\" — Press Enter to copy",
                            query.text
                        ),
                        icon: "code-2",
                        tag: "B64 ENC",
                        copy_value: encoded,
                        toast_label: "Copied Base64 to clipboard",
                        score: 1200.0,
                        include_upper_action: false,
                    })]
                }
                "b64d" => {
                    if query.text.is_empty() {
                        return Vec::new();
                    }
                    match base64_decode(&query.text) {
                        Ok(decoded) => vec![self.build_copy_item(CopyItemSpec {
                            id: "dev:b64:decode",
                            title: decoded.clone(),
                            subtitle: "Base64 Decoded — Press Enter to copy".to_string(),
                            icon: "code-2",
                            tag: "B64 DEC",
                            copy_value: decoded,
                            toast_label: "Copied decoded text to clipboard",
                            score: 1200.0,
                            include_upper_action: false,
                        })],
                        Err(err) => vec![self.build_error_item(
                            "dev:b64:error",
                            "Base64 Decode Error",
                            err,
                            "B64 DEC",
                        )],
                    }
                }
                "url" => {
                    if query.text.is_empty() {
                        return Vec::new();
                    }
                    let encoded = url_encode(&query.text);
                    vec![self.build_copy_item(CopyItemSpec {
                        id: "dev:url:encode",
                        title: encoded.clone(),
                        subtitle: "URL Encoded — Press Enter to copy".to_string(),
                        icon: "link-2",
                        tag: "URL ENC",
                        copy_value: encoded,
                        toast_label: "Copied URL-encoded text",
                        score: 1200.0,
                        include_upper_action: false,
                    })]
                }
                "urld" => {
                    if query.text.is_empty() {
                        return Vec::new();
                    }
                    match url_decode(&query.text) {
                        Ok(decoded) => vec![self.build_copy_item(CopyItemSpec {
                            id: "dev:url:decode",
                            title: decoded.clone(),
                            subtitle: "URL Decoded — Press Enter to copy".to_string(),
                            icon: "link-2",
                            tag: "URL DEC",
                            copy_value: decoded,
                            toast_label: "Copied URL-decoded text",
                            score: 1200.0,
                            include_upper_action: false,
                        })],
                        Err(err) => vec![self.build_error_item(
                            "dev:url:error",
                            "URL Decode Error",
                            err,
                            "URL DEC",
                        )],
                    }
                }
                "sha256" => {
                    if query.text.is_empty() {
                        return Vec::new();
                    }
                    let digest = sha256_hex(&query.text);
                    vec![self.build_copy_item(CopyItemSpec {
                        id: "dev:hash:sha256",
                        title: digest.clone(),
                        subtitle: format!("SHA-256 of \"{}\" — Press Enter to copy", query.text),
                        icon: "hash",
                        tag: "SHA-256",
                        copy_value: digest,
                        toast_label: "Copied SHA-256 hash",
                        score: 1200.0,
                        include_upper_action: true,
                    })]
                }
                "md5" => {
                    if query.text.is_empty() {
                        return Vec::new();
                    }
                    let digest = md5_hex(&query.text);
                    vec![self.build_copy_item(CopyItemSpec {
                        id: "dev:hash:md5",
                        title: digest.clone(),
                        subtitle: format!("MD5 of \"{}\" — Press Enter to copy", query.text),
                        icon: "hash",
                        tag: "MD5",
                        copy_value: digest,
                        toast_label: "Copied MD5 hash",
                        score: 1200.0,
                        include_upper_action: true,
                    })]
                }
                _ => Vec::new(),
            };
        }

        // Unprefixed inline dev utilities directly on Root Search
        let lower = query.text.trim().to_ascii_lowercase();
        match lower.as_str() {
            "uuid" | "guid" => self.search_uuid(),
            "now" | "timestamp" | "ts" | "epoch" => self.search_timestamp(""),
            "ip" | "myip" | "localip" => self.search_ip(),
            "lorem" | "lorem ipsum" => self.search_lorem(),
            _ => Vec::new(),
        }
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        _ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let payload = action.payload.as_ref();

        match action.action_id.as_str() {
            "copy_text" => {
                let text = payload
                    .and_then(|p| p.get("text"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| "Missing text payload to copy".to_string())?;
                let toast = payload
                    .and_then(|p| p.get("toast"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("Copied to clipboard");
                copy_text_to_clipboard(text)?;
                Ok(ActionOutcome::toast(toast))
            }
            "copy_pid" => {
                let pid = extract_u32(payload, "pid")
                    .ok_or_else(|| "Missing PID in payload".to_string())?;
                copy_text_to_clipboard(&pid.to_string())?;
                Ok(ActionOutcome::toast(format!("Copied PID {pid}")))
            }
            "copy_port" => {
                let port = extract_u32(payload, "port")
                    .ok_or_else(|| "Missing port in payload".to_string())?;
                copy_text_to_clipboard(&port.to_string())?;
                Ok(ActionOutcome::toast(format!("Copied port {port}")))
            }
            "kill_process" => {
                let pid = extract_u32(payload, "pid")
                    .ok_or_else(|| "Missing PID in payload".to_string())?;
                if pid == std::process::id() {
                    return Err("Refusing to terminate Hydra itself".to_string());
                }
                let name = payload
                    .and_then(|p| p.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("process");
                let port = extract_u32(payload, "port");

                terminate_process_by_pid(pid)?;

                let msg = if let Some(p) = port {
                    format!("Killed {name} on port {p}")
                } else {
                    format!("Killed {name} (PID {pid})")
                };
                Ok(ActionOutcome::refresh(Some(msg)))
            }
            "kill_tree" => {
                let pid = extract_u32(payload, "pid")
                    .ok_or_else(|| "Missing PID in payload".to_string())?;
                if pid == std::process::id() {
                    return Err("Refusing to terminate Hydra itself".to_string());
                }
                let name = payload
                    .and_then(|p| p.get("name"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("process");
                let port = extract_u32(payload, "port");

                kill_process_tree(pid)?;

                let msg = if let Some(p) = port {
                    format!("Killed {name} tree on port {p}")
                } else {
                    format!("Killed {name} process tree (PID {pid})")
                };
                Ok(ActionOutcome::refresh(Some(msg)))
            }
            "open_location" => {
                let path = payload
                    .and_then(|p| p.get("path"))
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "Executable path is unavailable for this process".to_string())?;
                open_file_location(path)?;
                Ok(ActionOutcome::hide())
            }
            other => Err(format!("Unknown DevToolsProvider action: {other}")),
        }
    }
}

fn extract_u32(payload: Option<&serde_json::Value>, key: &str) -> Option<u32> {
    payload
        .and_then(|p| p.get(key))
        .and_then(|v| {
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .or_else(|| v.as_str().and_then(|s| s.parse::<u32>().ok()))
        })
}

#[cfg(windows)]
fn enumerate_listening_tcp_ports() -> Vec<ListeningPort> {
    win32::enumerate_listening_tcp_ports()
}

#[cfg(not(windows))]
fn enumerate_listening_tcp_ports() -> Vec<ListeningPort> {
    Vec::new()
}

#[cfg(windows)]
fn terminate_process_by_pid(pid: u32) -> Result<(), String> {
    win32::terminate_process_by_pid(pid)
}

#[cfg(not(windows))]
fn terminate_process_by_pid(_pid: u32) -> Result<(), String> {
    Err("Process termination is only supported on Windows".to_string())
}

#[cfg(windows)]
fn kill_process_tree(pid: u32) -> Result<(), String> {
    win32::kill_process_tree(pid)
}

#[cfg(not(windows))]
fn kill_process_tree(_pid: u32) -> Result<(), String> {
    Err("Process tree termination is only supported on Windows".to_string())
}

#[cfg(windows)]
fn open_file_location(path: &str) -> Result<(), String> {
    win32::open_file_location(path)
}

#[cfg(not(windows))]
fn open_file_location(_path: &str) -> Result<(), String> {
    Err("Open file location is only supported on Windows".to_string())
}

#[cfg(windows)]
fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
    win32::copy_text_to_clipboard(text)
}

#[cfg(not(windows))]
fn copy_text_to_clipboard(_text: &str) -> Result<(), String> {
    Err("Clipboard copy is only supported on Windows".to_string())
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::net::{Ipv4Addr, Ipv6Addr};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Foundation::{
        CloseHandle, GlobalFree, ERROR_INSUFFICIENT_BUFFER, HANDLE, HWND, NO_ERROR,
    };
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
        MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE,
    };
    use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};

    use super::{HashSet, ListeningPort};

    const CF_UNICODETEXT: u32 = 13;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn fetch_aligned_tcp_table(address_family: u32, min_bytes: usize) -> Option<Vec<u32>> {
        unsafe {
            let mut size: u32 = 0;
            let first = GetExtendedTcpTable(
                None,
                &mut size,
                true,
                address_family,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            );
            if first != ERROR_INSUFFICIENT_BUFFER.0 && first != NO_ERROR.0 {
                return None;
            }
            if (size as usize) < min_bytes {
                return None;
            }

            // Allocate 4-byte-aligned u32 buffer and retry on ERROR_INSUFFICIENT_BUFFER
            for _ in 0..3 {
                let words = (size as usize).div_ceil(std::mem::size_of::<u32>());
                let mut buf = vec![0u32; words];
                let mut cap_bytes = (buf.len() * std::mem::size_of::<u32>()) as u32;
                let res = GetExtendedTcpTable(
                    Some(buf.as_mut_ptr() as *mut c_void),
                    &mut cap_bytes,
                    true,
                    address_family,
                    TCP_TABLE_OWNER_PID_LISTENER,
                    0,
                );
                if res == NO_ERROR.0 {
                    return Some(buf);
                }
                if res == ERROR_INSUFFICIENT_BUFFER.0 && cap_bytes > size {
                    size = cap_bytes;
                    continue;
                }
                return None;
            }
            None
        }
    }

    fn collect_ipv4_listeners(out: &mut Vec<ListeningPort>, seen: &mut HashSet<(u16, u32)>) {
        let Some(buf) = fetch_aligned_tcp_table(
            AF_INET.0 as u32,
            std::mem::size_of::<MIB_TCPTABLE_OWNER_PID>(),
        ) else {
            return;
        };

        unsafe {
            let byte_len = buf.len() * std::mem::size_of::<u32>();
            let table_ptr = buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID;
            let num_entries = (*table_ptr).dwNumEntries as usize;
            let rows_ptr = std::ptr::addr_of!((*table_ptr).table) as *const MIB_TCPROW_OWNER_PID;
            let max_rows = (byte_len.saturating_sub(std::mem::size_of::<u32>()))
                / std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
            let count = num_entries.min(max_rows);

            for i in 0..count {
                let row = &*rows_ptr.add(i);
                let port = u16::from_be(row.dwLocalPort as u16);
                let pid = row.dwOwningPid;
                if port == 0 || pid == 0 {
                    continue;
                }
                if seen.insert((port, pid)) {
                    let ip = Ipv4Addr::from(row.dwLocalAddr.to_ne_bytes());
                    out.push(ListeningPort {
                        port,
                        pid,
                        local_addr: ip.to_string(),
                        is_ipv6: false,
                    });
                }
            }
        }
    }

    fn collect_ipv6_listeners(out: &mut Vec<ListeningPort>, seen: &mut HashSet<(u16, u32)>) {
        let Some(buf) = fetch_aligned_tcp_table(
            AF_INET6.0 as u32,
            std::mem::size_of::<MIB_TCP6TABLE_OWNER_PID>(),
        ) else {
            return;
        };

        unsafe {
            let byte_len = buf.len() * std::mem::size_of::<u32>();
            let table_ptr = buf.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID;
            let num_entries = (*table_ptr).dwNumEntries as usize;
            let rows_ptr = std::ptr::addr_of!((*table_ptr).table) as *const MIB_TCP6ROW_OWNER_PID;
            let max_rows = (byte_len.saturating_sub(std::mem::size_of::<u32>()))
                / std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>();
            let count = num_entries.min(max_rows);

            for i in 0..count {
                let row = &*rows_ptr.add(i);
                let port = u16::from_be(row.dwLocalPort as u16);
                let pid = row.dwOwningPid;
                if port == 0 || pid == 0 {
                    continue;
                }
                if seen.insert((port, pid)) {
                    let ip = Ipv6Addr::from(row.ucLocalAddr);
                    out.push(ListeningPort {
                        port,
                        pid,
                        local_addr: ip.to_string(),
                        is_ipv6: true,
                    });
                }
            }
        }
    }

    pub fn enumerate_listening_tcp_ports() -> Vec<ListeningPort> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        collect_ipv4_listeners(&mut out, &mut seen);
        collect_ipv6_listeners(&mut out, &mut seen);
        out.sort_by_key(|p| (p.port, p.pid));
        out
    }

    pub fn terminate_process_by_pid(pid: u32) -> Result<(), String> {
        unsafe {
            let handle = OpenProcess(PROCESS_TERMINATE, false, pid)
                .map_err(|e| format!("Failed to open PID {pid} (try running as Administrator): {e}"))?;
            let res = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
            res.map_err(|e| format!("Failed to terminate PID {pid}: {e}"))
        }
    }

    pub fn kill_process_tree(pid: u32) -> Result<(), String> {
        let output = Command::new("taskkill.exe")
            .args(["/F", "/T", "/PID", &pid.to_string()])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to invoke taskkill: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
            let detail = if !stderr.is_empty() { stderr } else { stdout };
            return Err(if detail.is_empty() {
                format!("taskkill failed for PID {pid}")
            } else {
                detail
            });
        }
        Ok(())
    }

    pub fn open_file_location(path: &str) -> Result<(), String> {
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{}\"", path.replace('"', "")))
            .spawn()
            .map_err(|e| format!("Failed to launch Explorer: {e}"))?;
        Ok(())
    }

    pub fn copy_text_to_clipboard(text: &str) -> Result<(), String> {
        let wide: Vec<u16> = std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let byte_len = wide.len() * std::mem::size_of::<u16>();

        unsafe {
            let mut opened = false;
            for _ in 0..8 {
                if OpenClipboard(HWND::default()).is_ok() {
                    opened = true;
                    break;
                }
                thread::sleep(Duration::from_millis(12));
            }
            if !opened {
                return Err("Clipboard is currently busy".to_string());
            }

            if let Err(e) = EmptyClipboard() {
                let _ = CloseClipboard();
                return Err(format!("EmptyClipboard failed: {e}"));
            }

            let hmem = match GlobalAlloc(GMEM_MOVEABLE, byte_len) {
                Ok(h) => h,
                Err(e) => {
                    let _ = CloseClipboard();
                    return Err(format!("GlobalAlloc failed: {e}"));
                }
            };

            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return Err("GlobalLock returned null".to_string());
            }

            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hmem);

            if let Err(e) = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)) {
                let _ = GlobalFree(hmem);
                let _ = CloseClipboard();
                return Err(format!("SetClipboardData failed: {e}"));
            }

            let _ = CloseClipboard();
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tempfile::tempdir;

    use super::*;
    use crate::core::db::Database;
    use crate::core::icons::IconCache;
    use crate::core::types::AppSettings;

    fn test_search_ctx() -> (SearchContext, tempfile::TempDir) {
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

    #[test]
    fn base64_encode_and_decode_roundtrip() {
        assert_eq!(base64_encode("hello hydra"), "aGVsbG8gaHlkcmE=");
        assert_eq!(base64_decode("aGVsbG8gaHlkcmE=").unwrap(), "hello hydra");
        // Accepts unpadded input gracefully
        assert_eq!(base64_decode("aGVsbG8gaHlkcmE").unwrap(), "hello hydra");
        // Unicode roundtrip
        let vn = "Xin chào Hydra";
        assert_eq!(base64_decode(&base64_encode(vn)).unwrap(), vn);
        // Invalid input returns error
        assert!(base64_decode("!!!not_base64!!!").is_err());
    }

    #[test]
    fn url_encode_and_decode_roundtrip() {
        assert_eq!(url_encode("hello world & more=1"), "hello%20world%20%26%20more%3D1");
        assert_eq!(
            url_decode("hello%20world%20%26%20more%3D1").unwrap(),
            "hello world & more=1"
        );
        let vn = "Tiếng Việt?q=1&b=2";
        assert_eq!(url_decode(&url_encode(vn)).unwrap(), vn);
    }

    #[test]
    fn sha256_and_md5_exact_hashes() {
        assert_eq!(
            sha256_hex(""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex("hello"),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(md5_hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex("hello"), "5d41402abc4b2a76b9719d911017c592");
        assert_eq!(
            md5_hex("The quick brown fox jumps over the lazy dog"),
            "9e107d9d372bb6826bd81d3542a419d6"
        );
    }

    #[test]
    fn uuid_v4_and_v7_are_valid_and_unique() {
        let v4_a = generate_uuid_v4();
        let v4_b = generate_uuid_v4();
        let v7_a = generate_uuid_v7();
        let v7_b = generate_uuid_v7();

        assert_ne!(v4_a, v4_b);
        assert_ne!(v7_a, v7_b);

        let parsed_v4 = Uuid::parse_str(&v4_a).unwrap();
        assert_eq!(parsed_v4.get_version_num(), 4);

        let parsed_v7 = Uuid::parse_str(&v7_a).unwrap();
        assert_eq!(parsed_v7.get_version_num(), 7);
    }

    #[test]
    fn timestamp_parsing_and_conversion() {
        // Epoch seconds -> ISO UTC
        let from_sec = convert_timestamp("1700000000").unwrap();
        assert_eq!(from_sec.epoch_secs, 1_700_000_000);
        assert_eq!(from_sec.epoch_millis, 1_700_000_000_000);
        assert_eq!(from_sec.iso_utc, "2023-11-14T22:13:20Z");
        assert_eq!(from_sec.source_label, "Epoch s");

        // Epoch milliseconds -> ISO UTC
        let from_ms = convert_timestamp("1700000000000").unwrap();
        assert_eq!(from_ms.epoch_secs, 1_700_000_000);
        assert_eq!(from_ms.iso_utc, "2023-11-14T22:13:20Z");
        assert_eq!(from_ms.source_label, "Epoch ms");

        // ISO RFC3339 -> Epoch
        let from_iso = convert_timestamp("2023-11-14T22:13:20Z").unwrap();
        assert_eq!(from_iso.epoch_secs, 1_700_000_000);
        assert_eq!(from_iso.epoch_millis, 1_700_000_000_000);
        assert_eq!(from_iso.source_label, "ISO");

        // Date-only ISO -> midnight UTC
        let from_date = convert_timestamp("2024-01-01").unwrap();
        assert_eq!(from_date.epoch_secs, 1_704_067_200);
        assert_eq!(from_date.iso_utc, "2024-01-01T00:00:00Z");

        // Invalid input returns error
        assert!(convert_timestamp("not-a-timestamp").is_err());
    }

    #[test]
    fn root_inline_dev_utilities_return_expected_results() {
        let (ctx, _dir) = test_search_ctx();
        let provider = DevToolsProvider::new();

        // uuid returns both v4 and v7
        let uuid_items = provider.search(
            &SearchQuery {
                raw: "uuid".to_string(),
                text: "uuid".to_string(),
                prefix: None,
                scope: SearchScope::Root,
                limit: 20,
            },
            &ctx,
        );
        assert_eq!(uuid_items.len(), 2);
        assert_eq!(uuid_items[0].id, "dev:uuid:v4");
        assert_eq!(uuid_items[1].id, "dev:uuid:v7");

        // b64 encode via prefix
        let b64_items = provider.search(
            &SearchQuery {
                raw: "b64 hello".to_string(),
                text: "hello".to_string(),
                prefix: Some("b64".to_string()),
                scope: SearchScope::Root,
                limit: 20,
            },
            &ctx,
        );
        assert_eq!(b64_items.len(), 1);
        assert_eq!(b64_items[0].title, "aGVsbG8=");

        // b64d invalid returns error item without panic
        let b64_err = provider.search(
            &SearchQuery {
                raw: "b64d ***".to_string(),
                text: "***".to_string(),
                prefix: Some("b64d".to_string()),
                scope: SearchScope::Root,
                limit: 20,
            },
            &ctx,
        );
        assert_eq!(b64_err.len(), 1);
        assert_eq!(b64_err[0].id, "dev:b64:error");

        // sha256 via prefix
        let sha_items = provider.search(
            &SearchQuery {
                raw: "sha256 hello".to_string(),
                text: "hello".to_string(),
                prefix: Some("sha256".to_string()),
                scope: SearchScope::Root,
                limit: 20,
            },
            &ctx,
        );
        assert_eq!(
            sha_items[0].title,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );

        // now returns epoch s, ms, ISO UTC, local
        let now_items = provider.search(
            &SearchQuery {
                raw: "now".to_string(),
                text: "now".to_string(),
                prefix: None,
                scope: SearchScope::Root,
                limit: 20,
            },
            &ctx,
        );
        assert_eq!(now_items.len(), 4);

        // ts 1700000000 converts cleanly
        let ts_items = provider.search(
            &SearchQuery {
                raw: "ts 1700000000".to_string(),
                text: "1700000000".to_string(),
                prefix: Some("ts".to_string()),
                scope: SearchScope::Root,
                limit: 20,
            },
            &ctx,
        );
        assert_eq!(ts_items[0].title, "2023-11-14T22:13:20Z");
    }
}
