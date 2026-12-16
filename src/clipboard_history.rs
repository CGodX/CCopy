use std::error::Error;
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::{Datelike, TimeZone, Utc};
use clipboard_rs::{
    common::{RustImage, RustImageData},
    Clipboard, ClipboardContext, ClipboardHandler, ClipboardWatcher, ClipboardWatcherContext,
    ContentFormat,
};

use crate::clipboard_item::{ClipboardFile, ClipboardItem, ClipboardKind};
use crate::common::*;
use crate::filter::{atomic_save_png, atomic_write_bytes, make_thumbnail};
use crate::storage::data_dir;

/// CCopy 自身回写剪贴板的防回环守卫：
/// 结合「写入中状态 + 系统剪贴板序号 + 预期内容哈希 + 超时窗口」多层判定，
/// 彻底避免单布尔值 ignore_next 误吞用户截图或放过二次 WM_CLIPBOARDUPDATE 造成循环复制。
#[derive(Clone, Default)]
pub struct ClipboardSelfGuard {
    inner: Arc<Mutex<SelfWriteState>>,
}

#[derive(Default)]
struct SelfWriteState {
    writing_depth: usize,
    ignored_seq: Option<u32>,
    ignored_hashes: Vec<String>,
    expires_at: Option<Instant>,
}

const SELF_IGNORE_WINDOW: Duration = Duration::from_millis(1500);
const DUPLICATE_SPAM_WINDOW: Duration = Duration::from_millis(1500);

impl ClipboardSelfGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// 回写剪贴板前调用：登记预期产生的哈希集合（含降级格式哈希）
    pub fn begin_write(&self, expected_hashes: Vec<String>) {
        if let Ok(mut st) = self.inner.lock() {
            st.writing_depth += 1;
            st.ignored_hashes = expected_hashes;
            st.expires_at = Some(Instant::now() + SELF_IGNORE_WINDOW);
        }
    }

    /// 回写剪贴板成功后调用：记录当前系统剪贴板序号并刷新防回环窗口
    pub fn finish_write(&self) {
        let seq = current_clipboard_seq();
        if let Ok(mut st) = self.inner.lock() {
            st.writing_depth = st.writing_depth.saturating_sub(1);
            if seq != 0 {
                st.ignored_seq = Some(seq);
            }
            st.expires_at = Some(Instant::now() + SELF_IGNORE_WINDOW);
        }
    }

    /// 回写未发生或失败时调用：立即撤销守卫，绝不残留吞掉用户下一次复制/截图
    pub fn cancel_write(&self) {
        if let Ok(mut st) = self.inner.lock() {
            st.writing_depth = st.writing_depth.saturating_sub(1);
            if st.writing_depth == 0 {
                st.ignored_seq = None;
                st.ignored_hashes.clear();
                st.expires_at = None;
            }
        }
    }

    fn should_ignore_seq(&self, seq: u32) -> bool {
        let Ok(mut st) = self.inner.lock() else {
            return false;
        };
        if st.writing_depth > 0 {
            return true;
        }
        if let Some(exp) = st.expires_at {
            if Instant::now() > exp {
                st.ignored_seq = None;
                st.ignored_hashes.clear();
                st.expires_at = None;
                return false;
            }
            if seq != 0 && st.ignored_seq == Some(seq) {
                return true;
            }
        }
        false
    }

    fn should_ignore_hash(&self, hash: &str) -> bool {
        let Ok(mut st) = self.inner.lock() else {
            return false;
        };
        if st.writing_depth > 0 {
            return true;
        }
        if let Some(exp) = st.expires_at {
            if Instant::now() > exp {
                st.ignored_seq = None;
                st.ignored_hashes.clear();
                st.expires_at = None;
                return false;
            }
            return st.ignored_hashes.iter().any(|h| h == hash);
        }
        false
    }

    /// 当监听到确实属于外部的新剪贴板内容时调用，提前清空上一次粘贴的哈希白名单，
    /// 避免用户在 1.5s 内「粘贴 A -> 手动复制 B -> 再手动复制 A」时第二次 A 被误忽略。
    fn clear_on_external_copy(&self) {
        if let Ok(mut st) = self.inner.lock() {
            if st.writing_depth == 0 {
                st.ignored_seq = None;
                st.ignored_hashes.clear();
                st.expires_at = None;
            }
        }
    }
}

/// 提取图片 RGB 抽样指纹（微秒级，忽略 Alpha 通道差异，避免主线程重编码全图 PNG 及 CF_DIB 通道变化导致哈希失配）
pub fn image_rgb_fingerprint(img: &RustImageData) -> Option<String> {
    let (w, h) = img.get_size();
    if w == 0 || h == 0 {
        return None;
    }
    let rgba = img.to_rgba8().ok()?;
    let raw = rgba.as_raw();
    let pixel_count = raw.len() / 4;
    if pixel_count == 0 {
        return None;
    }
    let samples = 256usize.min(pixel_count);
    let step = (pixel_count / samples).max(1);
    let mut buf = Vec::with_capacity(8 + samples * 3);
    buf.extend_from_slice(&w.to_le_bytes());
    buf.extend_from_slice(&h.to_le_bytes());
    for idx in (0..pixel_count).step_by(step).take(samples) {
        let base = idx * 4;
        buf.push(raw[base]);
        buf.push(raw[base + 1]);
        buf.push(raw[base + 2]);
    }
    Some(format!("imgfp:{}", hash_bytes("imgfp", &buf)))
}

#[cfg(target_os = "windows")]
pub fn current_clipboard_seq() -> u32 {
    unsafe { windows_sys::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(target_os = "windows"))]
pub fn current_clipboard_seq() -> u32 {
    0
}

/// 监听线程快速抓取的内存原始载荷（不做 PNG 压缩、缩略图缩放与磁盘 IO，避免阻塞 Win32 消息循环）
enum RawCapture {
    Files {
        files: Vec<String>,
        now: i64,
    },
    Image {
        image: RustImageData,
        now: i64,
    },
    Html {
        html: String,
        plain_text: Option<String>,
        now: i64,
    },
    Rtf {
        rtf: String,
        plain_text: Option<String>,
        now: i64,
    },
    Text {
        text: String,
        now: i64,
    },
}

enum CaptureOutcome {
    Captured(RawCapture),
    /// 剪贴板当前没有任何受支持的格式（或内容为空白），无需重试
    EmptyOrUnsupported,
    /// 剪贴板宣告了受支持格式但暂时读取失败（如截图工具/cbdhsvc 正在占用 OpenClipboard），应当重试
    TransientLock,
}

struct ClipboardChangeHandler {
    ctx: ClipboardContext,
    raw_tx: mpsc::Sender<RawCapture>,
    self_guard: ClipboardSelfGuard,
    last_seq: u32,
}

impl ClipboardChangeHandler {
    fn new(
        raw_tx: mpsc::Sender<RawCapture>,
        self_guard: ClipboardSelfGuard,
    ) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            ctx: ClipboardContext::new()?,
            raw_tx,
            self_guard,
            last_seq: 0,
        })
    }
}

impl ClipboardHandler for ClipboardChangeHandler {
    fn on_clipboard_change(&mut self) {
        let mut seq = current_clipboard_seq();
        if seq != 0 && seq == self.last_seq {
            return;
        }
        self.last_seq = seq;

        if self.self_guard.should_ignore_seq(seq) {
            return;
        }

        // OpenClipboard 在系统截图 (Win+Shift+S)、cbdhsvc、输入法同时争抢时可能短暂失败；
        // 进行轻量退避重试，若重试途中发现剪贴板序号已更新则直接切换到最新快照。
        const RETRY_DELAYS_MS: [u64; 8] = [0, 10, 15, 25, 35, 50, 65, 80];
        for delay_ms in RETRY_DELAYS_MS {
            if delay_ms > 0 {
                thread::sleep(Duration::from_millis(delay_ms));
                let new_seq = current_clipboard_seq();
                if new_seq != 0 && new_seq != seq {
                    seq = new_seq;
                    self.last_seq = seq;
                    if self.self_guard.should_ignore_seq(seq) {
                        return;
                    }
                }
            }

            match capture_raw_clipboard(&self.ctx) {
                CaptureOutcome::Captured(raw) => {
                    let _ = self.raw_tx.send(raw);
                    return;
                }
                CaptureOutcome::EmptyOrUnsupported => return,
                CaptureOutcome::TransientLock => continue,
            }
        }
    }
}

pub fn start_clipboard_watcher(
    sender: mpsc::Sender<ClipboardItem>,
    self_guard: ClipboardSelfGuard,
) {
    let (raw_tx, raw_rx) = mpsc::channel::<RawCapture>();

    // 阶段二后台工作线程：负责耗时的大图 PNG 编码、缩略图缩放、原子落盘与二次哈希去重
    let guard_for_worker = self_guard.clone();
    thread::spawn(move || {
        let mut last_emitted: Option<(ClipboardKind, String, Instant)> = None;
        while let Ok(raw) = raw_rx.recv() {
            // 图片在重编码 PNG 前先做微秒级像素指纹防回环判断，命中自身粘贴回声直接跳过整图压缩
            let pre_img_fp = match &raw {
                RawCapture::Image { image, .. } => image_rgb_fingerprint(image),
                _ => None,
            };
            if let Some(ref fp) = pre_img_fp {
                if guard_for_worker.should_ignore_hash(fp) {
                    continue;
                }
            }
            let Some(item) = materialize_clipboard_item(raw) else {
                continue;
            };
            if guard_for_worker.should_ignore_hash(&item.hash) {
                continue;
            }
            // 已确认为外部真实复制，立即解除上一次粘贴残留的哈希保护窗口
            guard_for_worker.clear_on_external_copy();

            if let Some((ref prev_kind, ref prev_hash, prev_at)) = last_emitted {
                if *prev_kind == item.kind
                    && *prev_hash == item.hash
                    && prev_at.elapsed() < DUPLICATE_SPAM_WINDOW
                {
                    continue;
                }
            }
            last_emitted = Some((item.kind.clone(), item.hash.clone(), Instant::now()));
            if sender.send(item).is_err() {
                return;
            }
        }
    });

    // 阶段一剪贴板事件监听线程：仅做毫秒级内存抓取，绝不阻塞消息泵
    thread::spawn(move || {
        let Ok(handler) = ClipboardChangeHandler::new(raw_tx, self_guard) else {
            return;
        };
        let Ok(mut watcher) = ClipboardWatcherContext::new() else {
            return;
        };
        watcher.add_handler(handler);
        watcher.start_watch();
    });
}

/// 快速检查剪贴板可用格式并抓取内存数据：
/// 1. 先通过 ctx.has(...)（底层 IsClipboardFormatAvailable，不调 OpenClipboard）探测格式，避免无谓触发延迟渲染 WM_RENDERFORMAT。
/// 2. 位图 (Image) 优先于单临时文件 (Files)：解决聊天/截图工具同时写 CF_DIB + 固定路径临时文件导致多次截图哈希冲突只剩一条的问题；
///    资源管理器复制图片文件时剪贴板不含 CF_DIB，仍正常走 Files 分支。
/// 3. get_files() 返回空列表时继续向下回退，修复原先提前 return None 的缺陷。
/// 4. 保留文本原始缩进与首尾空白，仅用 trim().is_empty() 判断纯空白。
fn capture_raw_clipboard(ctx: &ClipboardContext) -> CaptureOutcome {
    let has_image = ctx.has(ContentFormat::Image);
    let has_files = ctx.has(ContentFormat::Files);
    let has_html = ctx.has(ContentFormat::Html);
    let has_rtf = ctx.has(ContentFormat::Rtf);
    let has_text = ctx.has(ContentFormat::Text);

    if !has_image && !has_files && !has_html && !has_rtf && !has_text {
        return CaptureOutcome::EmptyOrUnsupported;
    }

    let mut had_lock_error = false;
    let now = now_millis();

    if has_image {
        match ctx.get_image() {
            Ok(image) => {
                if !image.is_empty() {
                    return CaptureOutcome::Captured(RawCapture::Image { image, now });
                }
            }
            Err(_) => had_lock_error = true,
        }
    }

    if has_files {
        match ctx.get_files() {
            Ok(files) => {
                if !files.is_empty() {
                    return CaptureOutcome::Captured(RawCapture::Files { files, now });
                }
            }
            Err(_) => had_lock_error = true,
        }
    }

    if has_html {
        match ctx.get_html() {
            Ok(html) => {
                if !html.trim().is_empty() {
                    let plain_text = if has_text {
                        ctx.get_text().ok().filter(|t| !t.trim().is_empty())
                    } else {
                        None
                    };
                    return CaptureOutcome::Captured(RawCapture::Html {
                        html,
                        plain_text,
                        now,
                    });
                }
            }
            Err(_) => had_lock_error = true,
        }
    }

    if has_rtf {
        match ctx.get_rich_text() {
            Ok(rtf) => {
                if !rtf.trim().is_empty() {
                    let plain_text = if has_text {
                        ctx.get_text().ok().filter(|t| !t.trim().is_empty())
                    } else {
                        None
                    };
                    return CaptureOutcome::Captured(RawCapture::Rtf {
                        rtf,
                        plain_text,
                        now,
                    });
                }
            }
            Err(_) => had_lock_error = true,
        }
    }

    if has_text {
        match ctx.get_text() {
            Ok(text) => {
                if !text.trim().is_empty() {
                    return CaptureOutcome::Captured(RawCapture::Text { text, now });
                }
            }
            Err(_) => had_lock_error = true,
        }
    }

    if had_lock_error {
        CaptureOutcome::TransientLock
    } else {
        CaptureOutcome::EmptyOrUnsupported
    }
}

fn materialize_clipboard_item(raw: RawCapture) -> Option<ClipboardItem> {
    match raw {
        RawCapture::Files { files, now } => {
            if files.is_empty() {
                return None;
            }
            let preview = match files.len() {
                1 => {
                    let path = std::path::Path::new(files[0].as_str());
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy())
                        .unwrap_or_else(|| files[0].clone().into());
                    format!("[文件] {}", name)
                }
                n => format!(
            "[文件] {}",
            crate::i18n::tf("main.preview.files_count", &[("count", &n.to_string())])
        ),
            };
            let hash = hash_content("files", &files.join("\n"));
            Some(ClipboardItem {
                id: None,
                kind: ClipboardKind::Files,
                preview,
                text_content: None,
                plain_text: None,
                blob_path: None,
                format_name: None,
                mime_type: None,
                width: None,
                height: None,
                size_bytes: None,
                hash,
                note: None,
                created_at: now,
                updated_at: now,
                last_used_at: None,
                files: files
                    .into_iter()
                    .enumerate()
                    .map(|(i, path)| ClipboardFile {
                        path,
                        position: i as i64,
                    })
                    .collect(),
                tags: Vec::new(),
            })
        }
        RawCapture::Image { image, now } => {
            if image.is_empty() {
                return None;
            }
            let (width, height) = image.get_size();
            let secs = (now / 1000) as i64;
            let datetime = Utc.timestamp_opt(secs, 0).single()?;
            let year = datetime.year();
            let month = datetime.month();

            let png = image.to_png().ok()?;
            let png_bytes = png.get_bytes();
            let hash = hash_bytes("image", png_bytes);
            let blob_path = format!("blobs/image/{}/{}/{}.png", year, month, hash);
            let preview = format!("[图片] {}×{}", width, height);

            let data_dir = data_dir();
            let full_path = data_dir.join(&blob_path);
            atomic_write_bytes(&full_path, png_bytes).ok()?;

            let thumb_path = full_path.with_file_name(format!("{}.thumb.png", hash));
            if !thumb_path.exists() {
                let max_edge = width.max(height);
                if max_edge <= crate::filter::THUMB_MAX {
                    let _ = atomic_write_bytes(&thumb_path, png_bytes);
                } else if let Some(thumbnail) = make_thumbnail(&image) {
                    let _ = atomic_save_png(&thumb_path, &thumbnail);
                }
            }

            let size_bytes = Some(png_bytes.len() as i64);
            Some(ClipboardItem {
                id: None,
                kind: ClipboardKind::Image,
                preview,
                text_content: None,
                plain_text: None,
                blob_path: Some(blob_path),
                format_name: None,
                mime_type: Some("image/png".to_string()),
                width: Some(width as i64),
                height: Some(height as i64),
                size_bytes,
                hash,
                note: None,
                created_at: now,
                updated_at: now,
                last_used_at: None,
                files: Vec::new(),
                tags: Vec::new(),
            })
        }
        RawCapture::Html {
            html,
            plain_text,
            now,
        } => {
            let clean_plain = plain_text
                .and_then(|t| match sanitize_clipboard_text(&t) {
                    CleanedClipboardText::Valid(v) | CleanedClipboardText::Recovered(v) => Some(v),
                    CleanedClipboardText::Discard => None,
                })
                .or_else(|| {
                    let stripped = strip_html_tags(&html);
                    let trimmed = stripped.trim();
                    (!trimmed.is_empty()).then(|| trimmed.to_string())
                })?;
            let preview = short_text(&clean_plain);
            let hash = hash_content("html", &html);
            Some(ClipboardItem::html(
                html,
                Some(clean_plain),
                now,
                hash,
                preview,
            ))
        }
        RawCapture::Rtf {
            rtf,
            plain_text,
            now,
        } => {
            let clean_plain = plain_text.and_then(|t| match sanitize_clipboard_text(&t) {
                CleanedClipboardText::Valid(v) | CleanedClipboardText::Recovered(v) => Some(v),
                CleanedClipboardText::Discard => None,
            })?;
            let preview = short_text(&clean_plain);
            let hash = hash_content("rtf", &rtf);
            Some(ClipboardItem::rtf(
                rtf,
                Some(clean_plain),
                now,
                hash,
                preview,
            ))
        }
        RawCapture::Text { text, now } => {
            let clean_text = match sanitize_clipboard_text(&text) {
                CleanedClipboardText::Valid(v) | CleanedClipboardText::Recovered(v) => v,
                CleanedClipboardText::Discard => return None,
            };
            let preview = short_text(&clean_text);
            let hash = hash_content("text", &clean_text);
            Some(ClipboardItem::text(clean_text, now, hash, preview))
        }
    }
}