//! 国际化（i18n）核心模块：语言检测、词典加载、文案查询与 Slint 热更新。

use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{OnceLock, RwLock};

use slint::{ComponentHandle, SharedString, VecModel};

use crate::ui::{I18n, LanguageOption, MainWindow, SettingsWindow};

/// 内置支持的 9 种语言
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    ZhCn,
    En,
    ZhTw,
    Ja,
    Ko,
    Es,
    Fr,
    De,
    Ru,
}

impl Locale {
    pub const ALL: [Locale; 9] = [
        Locale::ZhCn,
        Locale::En,
        Locale::ZhTw,
        Locale::Ja,
        Locale::Ko,
        Locale::Es,
        Locale::Fr,
        Locale::De,
        Locale::Ru,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Locale::ZhCn => "zh-CN",
            Locale::En => "en",
            Locale::ZhTw => "zh-TW",
            Locale::Ja => "ja",
            Locale::Ko => "ko",
            Locale::Es => "es",
            Locale::Fr => "fr",
            Locale::De => "de",
            Locale::Ru => "ru",
        }
    }

    /// 语言原生名称（用于下拉列表，避免误选后无法切回）
    pub fn native_name(self) -> &'static str {
        match self {
            Locale::ZhCn => "简体中文",
            Locale::En => "English",
            Locale::ZhTw => "繁體中文",
            Locale::Ja => "日本語",
            Locale::Ko => "한국어",
            Locale::Es => "Español",
            Locale::Fr => "Français",
            Locale::De => "Deutsch",
            Locale::Ru => "Русский",
        }
    }

    pub fn from_code(code: &str) -> Option<Locale> {
        match code.trim() {
            "zh-CN" => Some(Locale::ZhCn),
            "en" => Some(Locale::En),
            "zh-TW" => Some(Locale::ZhTw),
            "ja" => Some(Locale::Ja),
            "ko" => Some(Locale::Ko),
            "es" => Some(Locale::Es),
            "fr" => Some(Locale::Fr),
            "de" => Some(Locale::De),
            "ru" => Some(Locale::Ru),
            _ => None,
        }
    }

    fn raw_json(self) -> &'static str {
        match self {
            Locale::ZhCn => include_str!("../locales/zh-CN.json"),
            Locale::En => include_str!("../locales/en.json"),
            Locale::ZhTw => include_str!("../locales/zh-TW.json"),
            Locale::Ja => include_str!("../locales/ja.json"),
            Locale::Ko => include_str!("../locales/ko.json"),
            Locale::Es => include_str!("../locales/es.json"),
            Locale::Fr => include_str!("../locales/fr.json"),
            Locale::De => include_str!("../locales/de.json"),
            Locale::Ru => include_str!("../locales/ru.json"),
        }
    }
}

/// 用户的语言偏好设置（持久化在 SQLite `settings.language` 中）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LanguagePreference {
    Auto,
    Fixed(Locale),
}

impl LanguagePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            LanguagePreference::Auto => "auto",
            LanguagePreference::Fixed(loc) => loc.code(),
        }
    }

    pub fn parse(raw: Option<&str>) -> Self {
        match raw.map(str::trim) {
            None | Some("") | Some("auto") => LanguagePreference::Auto,
            Some(code) => Locale::from_code(code)
                .map(LanguagePreference::Fixed)
                .unwrap_or(LanguagePreference::Auto),
        }
    }

    pub fn resolve(self) -> Locale {
        match self {
            LanguagePreference::Auto => detect_system_locale(),
            LanguagePreference::Fixed(loc) => loc,
        }
    }
}

struct I18nState {
    preference: LanguagePreference,
    active: Locale,
}

static STATE: OnceLock<RwLock<I18nState>> = OnceLock::new();
static BUNDLES: OnceLock<HashMap<Locale, HashMap<String, String>>> = OnceLock::new();

fn state() -> &'static RwLock<I18nState> {
    STATE.get_or_init(|| {
        let active = detect_system_locale();
        RwLock::new(I18nState {
            preference: LanguagePreference::Auto,
            active,
        })
    })
}

fn bundles() -> &'static HashMap<Locale, HashMap<String, String>> {
    BUNDLES.get_or_init(|| {
        let mut map = HashMap::with_capacity(Locale::ALL.len());
        for loc in Locale::ALL {
            let parsed: HashMap<String, String> =
                serde_json::from_str(loc.raw_json()).expect("embedded locale JSON must be valid");
            map.insert(loc, parsed);
        }
        map
    })
}

/// 启动时初始化语言偏好
pub fn init(pref: LanguagePreference) -> Locale {
    set_preference(pref)
}

/// 运行时切换语言偏好并立即生效
pub fn set_preference(pref: LanguagePreference) -> Locale {
    let active = pref.resolve();
    if let Ok(mut guard) = state().write() {
        guard.preference = pref;
        guard.active = active;
    }
    active
}

pub fn current_locale() -> Locale {
    state()
        .read()
        .map(|g| g.active)
        .unwrap_or(Locale::En)
}

pub fn current_preference() -> LanguagePreference {
    state()
        .read()
        .map(|g| g.preference)
        .unwrap_or(LanguagePreference::Auto)
}

/// 查询当前语言的译文；缺失时回退 En -> ZhCn -> key
pub fn t(key: &str) -> String {
    let loc = current_locale();
    t_for(loc, key)
}

/// 指定语言查询译文
pub fn t_for(loc: Locale, key: &str) -> String {
    let all = bundles();
    if let Some(val) = all.get(&loc).and_then(|m| m.get(key)) {
        return val.clone();
    }
    if loc != Locale::En {
        if let Some(val) = all.get(&Locale::En).and_then(|m| m.get(key)) {
            return val.clone();
        }
    }
    if loc != Locale::ZhCn {
        if let Some(val) = all.get(&Locale::ZhCn).and_then(|m| m.get(key)) {
            return val.clone();
        }
    }
    key.to_string()
}

/// 带命名占位符 `{name}` 的格式化译文查询
pub fn tf(key: &str, args: &[(&str, &str)]) -> String {
    let mut text = t(key);
    for (k, v) in args {
        text = text.replace(&format!("{{{k}}}"), v);
    }
    text
}

/// 将任意 BCP-47 / POSIX 语言标签归一化到内置 9 种语言，未命中回退 English
pub fn parse_locale_tag(tag: &str) -> Locale {
    let cleaned = tag
        .trim()
        .split('.')
        .next()
        .unwrap_or("")
        .split('@')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .replace('_', "-");

    if cleaned.is_empty() || cleaned == "c" || cleaned == "posix" {
        return Locale::En;
    }

    if cleaned.starts_with("zh") {
        if cleaned.contains("hant")
            || cleaned.contains("-tw")
            || cleaned.contains("-hk")
            || cleaned.contains("-mo")
        {
            return Locale::ZhTw;
        }
        return Locale::ZhCn;
    }
    if cleaned.starts_with("en") {
        return Locale::En;
    }
    if cleaned.starts_with("ja") {
        return Locale::Ja;
    }
    if cleaned.starts_with("ko") {
        return Locale::Ko;
    }
    if cleaned.starts_with("es") {
        return Locale::Es;
    }
    if cleaned.starts_with("fr") {
        return Locale::Fr;
    }
    if cleaned.starts_with("de") {
        return Locale::De;
    }
    if cleaned.starts_with("ru") {
        return Locale::Ru;
    }
    Locale::En
}

/// 检测当前操作系统首选语言
pub fn detect_system_locale() -> Locale {
    if let Some(raw) = read_os_locale_raw() {
        return parse_locale_tag(&raw);
    }
    Locale::En
}

#[cfg(target_os = "windows")]
fn read_os_locale_raw() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;

    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if len > 1 {
        let s = String::from_utf16_lossy(&buf[..(len as usize - 1)]);
        if !s.trim().is_empty() {
            return Some(s);
        }
    }
    read_env_locale()
}

#[cfg(target_os = "macos")]
fn read_os_locale_raw() -> Option<String> {
    if let Some(env_loc) = read_env_locale() {
        return Some(env_loc);
    }
    // macOS GUI App 从 Finder/Spotlight 启动时常无 LANG 环境变量，回退读取系统偏好
    let out = std::process::Command::new("defaults")
        .args(["read", "-g", "AppleLanguages"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    for line in stdout.lines() {
        let trimmed = line.trim().trim_end_matches(',').trim_matches('"');
        if !trimmed.is_empty() && trimmed != "(" && trimmed != ")" {
            return Some(trimmed.to_string());
        }
    }
    None
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
fn read_os_locale_raw() -> Option<String> {
    read_env_locale()
}

fn read_env_locale() -> Option<String> {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && !trimmed.eq_ignore_ascii_case("c") && !trimmed.eq_ignore_ascii_case("posix") {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// 构造语言下拉选项列表（首项为当前语言的“跟随系统”，其余 9 项为语言原生名）
pub fn language_options() -> Vec<LanguageOption> {
    let mut opts = Vec::with_capacity(Locale::ALL.len() + 1);
    opts.push(LanguageOption {
        code: SharedString::from("auto"),
        label: SharedString::from(t("lang.follow_system")),
    });
    for loc in Locale::ALL {
        opts.push(LanguageOption {
            code: SharedString::from(loc.code()),
            label: SharedString::from(loc.native_name()),
        });
    }
    opts
}

/// 当前偏好在语言选择按钮上的展示文案
pub fn preference_display_label(pref: LanguagePreference) -> String {
    match pref {
        LanguagePreference::Auto => t("lang.follow_system"),
        LanguagePreference::Fixed(loc) => loc.native_name().to_string(),
    }
}

fn fill_i18n_global(g: &I18n<'_>) {
    g.set_main_search_placeholder(t("main.search_placeholder").into());
    g.set_main_empty_hint(t("main.empty_hint").into());
    g.set_main_note_prefix(t("main.note_prefix").into());
    g.set_main_shortcuts_hint(t("main.shortcuts_hint").into());
    g.set_main_edit_note_title(t("main.edit_note_title").into());
    g.set_main_cancel(t("main.cancel").into());
    g.set_main_save(t("main.save").into());

    g.set_settings_window_title(t("settings.window_title").into());
    g.set_settings_title(t("settings.title").into());
    g.set_settings_tab_general(t("settings.tab.general").into());
    g.set_settings_tab_cleanup(t("settings.tab.cleanup").into());
    g.set_settings_tab_sync(t("settings.tab.sync").into());

    g.set_settings_general_hotkey(t("settings.general.hotkey").into());
    g.set_settings_general_hotkey_recording(t("settings.general.hotkey_recording").into());
    g.set_settings_general_record(t("settings.general.record").into());
    g.set_settings_general_autostart(t("settings.general.autostart").into());
    g.set_settings_general_language(t("settings.general.language").into());

    g.set_settings_stats_title(t("settings.stats.title").into());
    g.set_settings_stats_total(t("settings.stats.total").into());
    g.set_settings_stats_marked(t("settings.stats.marked").into());
    g.set_settings_stats_text(t("settings.stats.text").into());
    g.set_settings_stats_image(t("settings.stats.image").into());
    g.set_settings_stats_files(t("settings.stats.files").into());

    g.set_settings_update_title(t("settings.update.title").into());
    g.set_settings_update_check(t("settings.update.check").into());
    g.set_settings_update_install(t("settings.update.install").into());

    g.set_settings_about_tagline(t("settings.about.tagline").into());
    g.set_settings_about_website(t("settings.about.website").into());

    g.set_settings_cleanup_auto_title(t("settings.cleanup.auto_title").into());
    g.set_settings_cleanup_auto_hint(t("settings.cleanup.auto_hint").into());
    g.set_settings_cleanup_max_history(t("settings.cleanup.max_history").into());
    g.set_settings_cleanup_max_age_days(t("settings.cleanup.max_age_days").into());
    g.set_settings_cleanup_apply(t("settings.cleanup.apply").into());
    g.set_settings_cleanup_manual_title(t("settings.cleanup.manual_title").into());
    g.set_settings_cleanup_clear_unnoted(t("settings.cleanup.clear_unnoted").into());
    g.set_settings_cleanup_clear_all(t("settings.cleanup.clear_all").into());

    g.set_settings_confirm_clear_all(t("settings.confirm.clear_all").into());
    g.set_settings_confirm_clear_unnoted(t("settings.confirm.clear_unnoted").into());
    g.set_settings_confirm_cancel(t("settings.confirm.cancel").into());
    g.set_settings_confirm_ok(t("settings.confirm.ok").into());

    g.set_settings_sync_enable(t("settings.sync.enable").into());
    g.set_settings_sync_webdav_url(t("settings.sync.webdav_url").into());
    g.set_settings_sync_webdav_placeholder(t("settings.sync.webdav_placeholder").into());
    g.set_settings_sync_username(t("settings.sync.username").into());
    g.set_settings_sync_password(t("settings.sync.password").into());
    g.set_settings_sync_marked_only(t("settings.sync.marked_only").into());
    g.set_settings_sync_marked_only_hint(t("settings.sync.marked_only_hint").into());
    g.set_settings_sync_sync_images(t("settings.sync.sync_images").into());
    g.set_settings_sync_retain_months(t("settings.sync.retain_months").into());
    g.set_settings_sync_apply(t("settings.sync.apply").into());
    g.set_settings_sync_test_connection(t("settings.sync.test_connection").into());
    g.set_settings_sync_sync_now(t("settings.sync.sync_now").into());
}

/// 同步当前语言文案到主窗口
pub fn apply_to_main_window(app: &MainWindow) {
    let g = app.global::<I18n>();
    fill_i18n_global(&g);
}

/// 同步当前语言文案与语言选项到设置窗口
pub fn apply_to_settings_window(win: &SettingsWindow) {
    let g = win.global::<I18n>();
    fill_i18n_global(&g);
    let pref = current_preference();
    win.set_language_code(SharedString::from(pref.as_str()));
    win.set_language_display(SharedString::from(preference_display_label(pref)));
    let model = Rc::new(VecModel::from(language_options()));
    win.set_language_options(model.into());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn extract_placeholders(s: &str) -> BTreeSet<String> {
        let mut result = BTreeSet::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{' {
                if let Some(end) = s[i + 1..].find('}') {
                    result.insert(s[i + 1..i + 1 + end].to_string());
                    i += end + 2;
                    continue;
                }
            }
            i += 1;
        }
        result
    }

    #[test]
    fn all_locale_json_have_identical_keys_and_placeholders() {
        let all = bundles();
        let base = all.get(&Locale::ZhCn).expect("zh-CN bundle missing");
        assert!(!base.is_empty(), "zh-CN bundle must not be empty");
        let base_keys: BTreeSet<&String> = base.keys().collect();

        for loc in Locale::ALL {
            let map = all.get(&loc).expect("locale bundle missing");
            let keys: BTreeSet<&String> = map.keys().collect();
            assert_eq!(
                keys, base_keys,
                "locale {:?} keys mismatch vs zh-CN",
                loc
            );
            for (k, base_val) in base {
                let val = &map[k];
                assert!(
                    !val.trim().is_empty(),
                    "locale {:?} key `{}` is empty",
                    loc,
                    k
                );
                assert_eq!(
                    extract_placeholders(val),
                    extract_placeholders(base_val),
                    "locale {:?} key `{}` placeholder mismatch",
                    loc,
                    k
                );
            }
        }
    }

    #[test]
    fn parse_locale_tag_handles_common_variants_and_fallback() {
        assert_eq!(parse_locale_tag("zh-CN"), Locale::ZhCn);
        assert_eq!(parse_locale_tag("zh_Hans_CN.UTF-8"), Locale::ZhCn);
        assert_eq!(parse_locale_tag("zh-SG"), Locale::ZhCn);
        assert_eq!(parse_locale_tag("zh-TW"), Locale::ZhTw);
        assert_eq!(parse_locale_tag("zh-Hant-HK"), Locale::ZhTw);
        assert_eq!(parse_locale_tag("zh_MO"), Locale::ZhTw);
        assert_eq!(parse_locale_tag("en-US"), Locale::En);
        assert_eq!(parse_locale_tag("en_GB.UTF-8"), Locale::En);
        assert_eq!(parse_locale_tag("ja-JP"), Locale::Ja);
        assert_eq!(parse_locale_tag("ko_KR.UTF-8"), Locale::Ko);
        assert_eq!(parse_locale_tag("es-MX"), Locale::Es);
        assert_eq!(parse_locale_tag("fr-CA"), Locale::Fr);
        assert_eq!(parse_locale_tag("de-DE"), Locale::De);
        assert_eq!(parse_locale_tag("ru_RU.UTF-8"), Locale::Ru);
        // 未知语言回退 English
        assert_eq!(parse_locale_tag("pt-BR"), Locale::En);
        assert_eq!(parse_locale_tag("ar-SA"), Locale::En);
        assert_eq!(parse_locale_tag("C"), Locale::En);
        assert_eq!(parse_locale_tag(""), Locale::En);
    }

    #[test]
    fn tf_replaces_named_placeholders() {
        set_preference(LanguagePreference::Fixed(Locale::En));
        assert_eq!(
            tf("settings.update.available", &[("version", "0.5.0")]),
            "New version v0.5.0"
        );
        set_preference(LanguagePreference::Fixed(Locale::ZhCn));
        assert_eq!(
            tf("settings.update.available", &[("version", "0.5.0")]),
            "新版本 v0.5.0"
        );
    }
}
