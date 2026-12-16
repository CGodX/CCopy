//! 自动更新：优先 Gitee 检查最新 Release，失败降级 GitHub，下载安装包并静默升级

use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use serde::Deserialize;

/// 新版本信息
#[derive(Clone)]
pub struct UpdateInfo {
    pub version: String,
    pub url: String,
    #[allow(dead_code)]
    pub notes: String,
}

const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
const GITEE_API_URL: &str = "https://gitee.com/api/v5/repos/ccgod/CCopy/releases/latest";
const GITHUB_API_URL: &str = "https://api.github.com/repos/CGodX/CCopy/releases/latest";

/// 检查结果
pub enum CheckResult {
    /// 已是最新
    UpToDate,
    /// 有新版本可用
    Available(UpdateInfo),
}

/// Release 接口返回结构（Gitee / GitHub 共用必要字段）
#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    body: String,
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// 优先 Gitee 检查更新，失败降级 GitHub
pub fn check() -> Result<CheckResult, String> {
    match check_from(GITEE_API_URL) {
        Ok(result) => Ok(result),
        Err(gitee_err) => {
            let github_err = match check_from(GITHUB_API_URL) {
                Ok(result) => return Ok(result),
                Err(e) => e,
            };
            Err(crate::i18n::tf(
                "err.updater_both_failed",
                &[("gitee", &gitee_err), ("github", &github_err)],
            ))
        }
    }
}

/// 从指定源拉取最新 Release 并与当前版本对比
fn check_from(api_url: &str) -> Result<CheckResult, String> {
    let body = http_get_text_with_retry(api_url, 15)?;
    let release: Release = serde_json::from_str(&body)
        .map_err(|e| crate::i18n::tf("err.updater_parse_release", &[("error", &e.to_string())]))?;

    // 版本号去掉 v 前缀
    let remote_version = release.tag_name.trim_start_matches('v').to_string();
    if !version_lt(CURRENT_VERSION, &remote_version) {
        return Ok(CheckResult::UpToDate);
    }

    // 找 Windows 安装包 asset（cargo-packager 生成 *-setup.exe）
    let url = release
        .assets
        .iter()
        .find(|a| a.name.ends_with("-setup.exe"))
        .map(|a| a.browser_download_url.clone())
        .ok_or_else(|| crate::i18n::t("err.updater_no_windows_installer"))?;

    Ok(CheckResult::Available(UpdateInfo {
        version: remote_version,
        url,
        notes: release.body,
    }))
}

/// 下载安装包到临时目录并静默安装，安装完成后程序退出由安装器重启
pub fn download_and_install(url: &str) -> Result<(), String> {
    let tmp = std::env::temp_dir().join(format!("ccopy-update-{}.exe", std::process::id()));
    http_download(url, &tmp, 300)?;
    silent_install(&tmp);
    Ok(())
}

/// 静默安装：调用 NSIS 安装器，/P 静默模式 + /R 安装后自动重启程序
fn silent_install(installer: &PathBuf) {
    use std::process::Command;
    // 安装器会先 kill 当前进程（见 installer.nsi 的 CheckIfAppIsRunning），这里直接退出事件循环
    let _ = Command::new(installer).args(["/P", "/R"]).spawn();
    let _ = slint::quit_event_loop();
}

/// 简单的语义化版本比较：返回 true 表示 a < b
fn version_lt(a: &str, b: &str) -> bool {
    let pa: Vec<u64> = a
        .trim_start_matches('v')
        .split('.')
        .filter_map(|s| s.split('-').next()?.parse().ok())
        .collect();
    let pb: Vec<u64> = b
        .trim_start_matches('v')
        .split('.')
        .filter_map(|s| s.split('-').next()?.parse().ok())
        .collect();
    for i in 0..pa.len().max(pb.len()) {
        let va = pa.get(i).copied().unwrap_or(0);
        let vb = pb.get(i).copied().unwrap_or(0);
        if va != vb {
            return va < vb;
        }
    }
    false
}

/// GET 请求返回文本，带重试（最多 3 次）
fn http_get_text_with_retry(url: &str, timeout_secs: u64) -> Result<String, String> {
    let mut last_err = String::new();
    for i in 0..3 {
        match http_get_text_once(url, timeout_secs) {
            Ok(s) => return Ok(s),
            Err(e) => {
                last_err = crate::i18n::tf(
                    "err.updater_attempt_failed",
                    &[("attempt", &(i + 1).to_string()), ("error", &e)],
                );
                std::thread::sleep(Duration::from_secs(1));
            }
        }
    }
    Err(crate::i18n::tf(
        "err.updater_network_retries",
        &[("last", &last_err)],
    ))
}

/// 单次 GET 请求返回文本
fn http_get_text_once(url: &str, timeout_secs: u64) -> Result<String, String> {
    let agent = ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .timeout_global(Some(Duration::from_secs(timeout_secs)))
            .build(),
    );
    let resp = agent
        .get(url)
        .header("User-Agent", "CCopy-Updater")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("{e}"))?;
    let mut buf = String::new();
    resp.into_body()
        .into_reader()
        .read_to_string(&mut buf)
        .map_err(|e| crate::i18n::tf("err.updater_read_response", &[("error", &e.to_string())]))?;
    Ok(buf)
}

/// 下载文件到指定路径（大文件，超时设长）
fn http_download(url: &str, dest: &PathBuf, timeout_secs: u64) -> Result<(), String> {
    let agent = ureq::Agent::new_with_config(
        ureq::config::Config::builder()
            .timeout_global(Some(Duration::from_secs(timeout_secs)))
            .build(),
    );
    let resp = agent
        .get(url)
        .header("User-Agent", "CCopy-Updater")
        .call()
        .map_err(|e| crate::i18n::tf("err.updater_download", &[("error", &e.to_string())]))?;
    let mut reader = resp.into_body().into_reader();
    let mut file = std::fs::File::create(dest)
        .map_err(|e| crate::i18n::tf("err.updater_create_file", &[("error", &e.to_string())]))?;
    std::io::copy(&mut reader, &mut file)
        .map_err(|e| crate::i18n::tf("err.updater_write_file", &[("error", &e.to_string())]))?;
    Ok(())
}
