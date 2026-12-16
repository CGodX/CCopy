use std::io::Read;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use clipboard_rs::common::{RustImage, RustImageData};
use slint::{SharedString, VecModel};

use crate::clipboard_item::{ClipboardItem, ClipboardKind};
use crate::ui::HistoryItem;

static TMP_SEQ: AtomicU64 = AtomicU64::new(0);

#[cfg(test)]
mod tests {
    #[test]
    fn png_dimensions_reads_header_without_decoding_pixels() {
        let mut header = [0u8; 24];
        header[..8].copy_from_slice(b"\x89PNG\r\n\x1a\n");
        header[8..12].copy_from_slice(&13u32.to_be_bytes());
        header[12..16].copy_from_slice(b"IHDR");
        header[16..20].copy_from_slice(&3840u32.to_be_bytes());
        header[20..24].copy_from_slice(&2160u32.to_be_bytes());
        assert_eq!(super::png_dimensions(&header), Some((3840, 2160)));
        assert_eq!(super::png_dimensions(&header[..23]), None);
        header[0] = 0;
        assert_eq!(super::png_dimensions(&header), None);
    }

    #[test]
    fn image_file_extension_detection() {
        assert!(super::is_image_file_path(r"C:\Users\Admin\Desktop\shot.PNG"));
        assert!(super::is_image_file_path("/tmp/photo.jpeg"));
        assert!(super::is_image_file_path("pic.webp"));
        assert!(!super::is_image_file_path("installer.exe"));
        assert!(!super::is_image_file_path("no_ext"));
    }

    #[test]
    fn compact_card_height_scales_with_content() {
        let single = super::compute_card_height("CCopy_0.4.9.exe", None, false, true);
        let single_with_note =
            super::compute_card_height("CCopy_0.4.9.exe", Some("安装包"), false, true);
        let thumb = super::compute_card_height("photo.png", None, true, true);
        assert!(single <= 44.0);
        assert!(single_with_note > single);
        assert_eq!(thumb, super::IMAGE_CARD_HEIGHT);
    }
}

/// 缩略图后台任务：
/// - `cache_key`: 用于定位 `.thumb.png` 缓存的相对路径（如 `blobs/image/.../hash.png` 或 `blobs/file_thumbs/hash.png`）
/// - `source_path`: 外部图片文件的绝对路径；为 `None` 时表示源图位于 `data_dir.join(cache_key)`
#[derive(Clone, Debug)]
pub struct ThumbJob {
    pub id: i32,
    pub cache_key: String,
    pub source_path: Option<String>,
}

/// 缩略图最大边长上限：原图最大边超过此值才缩放（560px 兼顾全宽 366px 卡片在 125%~150% 高分屏下的清晰度与低内存）
pub const THUMB_MAX: u32 = 560;
/// 图片卡片固定高度（px）
pub const IMAGE_CARD_HEIGHT: f32 = 132.0;
/// 列表项垂直间距（px），须与 main.slint VerticalLayout.spacing 保持一致
pub const LIST_SPACING: f32 = 6.0;

pub fn is_image_file_path(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "ico" | "tif" | "tiff"
    )
}

fn estimate_text_lines(text: &str, has_tag: bool) -> usize {
    if text.is_empty() {
        return 1;
    }
    // 卡片正文净宽 348px（372px - 左右各 12px），13px 字号下约可容纳 26 个汉字或 52 个半角字符
    const LINE_UNITS: usize = 52;
    let first_line_units = if has_tag { 44 } else { LINE_UNITS };
    let mut lines = 1usize;
    let mut col = 0usize;
    let mut limit = first_line_units;

    for ch in text.chars() {
        if ch == '\n' {
            lines += 1;
            if lines >= 3 {
                return 3;
            }
            col = 0;
            limit = LINE_UNITS;
            continue;
        }
        let w = if ch.is_ascii() { 1 } else { 2 };
        if col + w > limit {
            lines += 1;
            if lines >= 3 {
                return 3;
            }
            col = w;
            limit = LINE_UNITS;
        } else {
            col += w;
        }
    }
    lines
}

pub fn compute_card_height(
    display_text: &str,
    note: Option<&str>,
    has_thumbnail: bool,
    has_tag: bool,
) -> f32 {
    if has_thumbnail {
        return IMAGE_CARD_HEIGHT;
    }
    let lines = estimate_text_lines(display_text, has_tag);
    let text_h: f32 = match lines {
        1 => 20.0,
        2 => 37.0,
        _ => 51.0,
    };
    let has_note = note.map(|s| !s.is_empty()).unwrap_or(false);
    let note_h = if has_note { 20.0 } else { 0.0 };
    (text_h + note_h + 18.0).clamp(38.0, if has_note { 89.0 } else { 69.0 })
}

/// 清理仅用于列表展示的预览文本：去掉首尾空行并折叠连续空行，避免多行代码开头空行把卡片撑成空白框（不影响粘贴原文）
fn compact_preview_text(raw: &str) -> String {
    let mut lines_out = Vec::new();
    for line in raw.lines() {
        let trimmed_end = line.trim_end();
        if trimmed_end.trim().is_empty() {
            continue;
        }
        lines_out.push(trimmed_end);
        if lines_out.len() >= 4 {
            break;
        }
    }
    if lines_out.is_empty() {
        raw.trim().to_string()
    } else {
        lines_out.join("\n")
    }
}

fn png_dimensions(header: &[u8]) -> Option<(u32, u32)> {
    if header.len() < 24
        || &header[..8] != b"\x89PNG\r\n\x1a\n"
        || header[8..12] != 13u32.to_be_bytes()
        || &header[12..16] != b"IHDR"
    {
        return None;
    }
    let w = u32::from_be_bytes(header[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(header[20..24].try_into().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    let mut header = [0; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut header).ok()?;
    png_dimensions(&header)
}

/// 原子写入字节到目标路径：先写同目录唯一临时文件，再 rename 替换目标文件，
/// 避免 UI 线程在文件写入中途读到半截 PNG 导致缩略图解码失败或损坏。
pub fn atomic_write_bytes(dest: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let seq = TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = dest
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("blob.png");
    // 保持 .png 结尾以便任何基于扩展名的逻辑一致识别
    let tmp_path = dest.with_file_name(format!(".{file_name}.{seq}.tmp.png"));
    std::fs::write(&tmp_path, bytes)?;
    if let Err(_err) = std::fs::rename(&tmp_path, dest) {
        let _ = std::fs::remove_file(dest);
        if let Err(err2) = std::fs::rename(&tmp_path, dest) {
            let _ = std::fs::remove_file(&tmp_path);
            return Err(err2);
        }
    }
    Ok(())
}

/// 原子保存 RustImageData 为 PNG 文件
pub fn atomic_save_png(dest: &Path, img: &RustImageData) -> Result<(), String> {
    let png = img.to_png().map_err(|e| format!("PNG 编码失败: {e}"))?;
    atomic_write_bytes(dest, png.get_bytes()).map_err(|e| format!("写入 PNG 失败: {e}"))
}

/// 计算缩略图文件路径：与源文件同目录，命名为 `{stem}.thumb.png`
pub fn thumbnail_path(data_dir: &Path, blob_path: &str) -> Option<PathBuf> {
    if blob_path.is_empty() {
        return None;
    }
    let full_blob = data_dir.join(blob_path);
    let stem = full_blob.file_stem()?.to_str()?;
    Some(full_blob.with_file_name(format!("{stem}.thumb.png")))
}

/// 生成缩略图：原图最大边 > THUMB_MAX 才缩放，小图保留原尺寸，杜绝放大
pub fn make_thumbnail(img: &RustImageData) -> Option<RustImageData> {
    let (w, h) = img.get_size();
    let max_edge = w.max(h);
    if max_edge == 0 {
        return None;
    }
    if max_edge <= THUMB_MAX {
        // to_png -> from_bytes 克隆，或者直接由调用方编码；小图缩略图直接用 thumbnail(w, h)
        return img.thumbnail(w, h).ok();
    }
    img.thumbnail(THUMB_MAX, THUMB_MAX).ok()
}

/// 确保缩略图合格：缺失或尺寸不匹配（旧版放大/缩小错误）则重新生成。后台线程调用
pub fn ensure_thumbnail(data_dir: &Path, blob_path: &str) {
    let Some(thumb_path) = thumbnail_path(data_dir, blob_path) else {
        return;
    };
    let full_blob = data_dir.join(blob_path);
    // 自有图片均为 PNG。只读文件头，避免反复解码完整原图。
    if let (Some((sw, sh)), Some((tw, th))) =
        (image_dimensions(&full_blob), image_dimensions(&thumb_path))
    {
        if tw.max(th) == sw.max(sh).min(THUMB_MAX) {
            return;
        }
    }
    let Ok(src) = RustImageData::from_path(full_blob.to_string_lossy().as_ref()) else {
        return;
    };
    let (sw, sh) = src.get_size();
    let src_max = sw.max(sh);
    // 合格缩略图的最大边应为 min(原图最大边, THUMB_MAX)
    let expected = src_max.min(THUMB_MAX);
    let need_regen = match image_dimensions(&thumb_path) {
        Some((tw, th)) => tw.max(th) != expected,
        None => match RustImageData::from_path(thumb_path.to_string_lossy().as_ref()) {
            Ok(thumb) => {
                let (tw, th) = thumb.get_size();
                tw.max(th) != expected
            }
            Err(_) => true,
        },
    };
    if !need_regen {
        return;
    }
    if src_max <= THUMB_MAX {
        // 小图无需重采样失真，直接复制原 PNG 或原尺寸编码
        if let Ok(bytes) = std::fs::read(&full_blob) {
            let _ = atomic_write_bytes(&thumb_path, &bytes);
            return;
        }
    }
    let Some(thumb) = make_thumbnail(&src) else {
        return;
    };
    let _ = atomic_save_png(&thumb_path, &thumb);
}

/// 执行单条缩略图生成任务（支持剪贴板图片与磁盘图片文件），返回缩略图文件是否已就绪
pub fn ensure_thumbnail_job(data_dir: &Path, job: &ThumbJob) -> bool {
    let Some(thumb_path) = thumbnail_path(data_dir, &job.cache_key) else {
        return false;
    };
    let Some(ref src_abs) = job.source_path else {
        ensure_thumbnail(data_dir, &job.cache_key);
        return thumb_path.is_file();
    };
    if let Some((tw, th)) = image_dimensions(&thumb_path) {
        if tw.max(th) == THUMB_MAX {
            return true;
        }
    }
    let Ok(src) = RustImageData::from_path(src_abs) else {
        return thumb_path.is_file();
    };
    let (sw, sh) = src.get_size();
    let expected = sw.max(sh).min(THUMB_MAX);
    if let Some((tw, th)) = image_dimensions(&thumb_path) {
        if tw.max(th) == expected {
            return true;
        }
    }
    let Some(thumb) = make_thumbnail(&src) else {
        return thumb_path.is_file();
    };
    let _ = atomic_save_png(&thumb_path, &thumb);
    thumb_path.is_file()
}

/// 构造占位 HistoryItem（缩略图留空，后台异步填入），并返回需要加载缩略图的任务
fn item_to_history_item(item: &ClipboardItem) -> (HistoryItem, Option<ThumbJob>) {
    let item_id = item.id.unwrap_or(-1) as i32;
    let is_image = item.kind == ClipboardKind::Image;

    // 剪贴板图片或含图片文件的 Files 条目均支持缩略图预览
    let (cache_key, thumb_source_path, load_task) = if is_image {
        match item.blob_path.as_ref() {
            Some(p) if !p.is_empty() => (
                Some(p.clone()),
                None,
                Some(ThumbJob {
                    id: item_id,
                    cache_key: p.clone(),
                    source_path: None,
                }),
            ),
            _ => (None, None, None),
        }
    } else if item.kind == ClipboardKind::Files {
        let key = format!("blobs/file_thumbs/{}.png", item.hash);
        let data_dir = crate::storage::data_dir();
        let cached_exists = thumbnail_path(&data_dir, &key)
            .map(|p| p.is_file())
            .unwrap_or(false);
        if let Some(img_file) = item
            .files
            .iter()
            .find(|f| is_image_file_path(&f.path) && (Path::new(&f.path).is_file() || cached_exists))
        {
            let src_opt = Path::new(&img_file.path)
                .is_file()
                .then(|| img_file.path.clone());
            let job = src_opt.as_ref().map(|src| ThumbJob {
                id: item_id,
                cache_key: key.clone(),
                source_path: Some(src.clone()),
            });
            (Some(key), src_opt, job)
        } else {
            (None, None, None)
        }
    } else {
        (None, None, None)
    };

    let has_thumbnail = cache_key.is_some();

    // 类型标签文本与对应前缀：文件/图片从 preview 剥离前缀，文本类不显示标签
    let (tag_text, display_text) = match item.kind {
        ClipboardKind::Files => {
            let prefix = "[文件] ";
            let txt = item.preview.strip_prefix(prefix).unwrap_or(&item.preview).to_string();
            (crate::i18n::t("main.tag.file"), txt)
        }
        ClipboardKind::Image => {
            let prefix = "[图片] ";
            let txt = item.preview.strip_prefix(prefix).unwrap_or(&item.preview).to_string();
            (crate::i18n::t("main.tag.image"), txt)
        }
        _ => (String::new(), compact_preview_text(&item.preview)),
    };
    let card_height = compute_card_height(
        &display_text,
        item.note.as_deref(),
        has_thumbnail,
        !tag_text.is_empty(),
    );
    let hi = HistoryItem {
        id: item_id,
        text: SharedString::from(display_text),
        note: SharedString::from(item.note.as_ref().map(|s| s.as_str()).unwrap_or("")),
        // 缩略图初始为空，has_thumbnail 按 kind 预先占位保证布局高度不跳变
        thumbnail: slint::Image::default(),
        has_thumbnail,
        blob_path: SharedString::from(cache_key.as_deref().unwrap_or("")),
        thumb_source_path: SharedString::from(thumb_source_path.as_deref().unwrap_or("")),
        tag_text: SharedString::from(tag_text),
        card_height,
    };
    (hi, load_task)
}

/// 用查询结果替换整个 model（重置分页、切换分类/搜索时调用）
/// 返回需要异步加载缩略图的任务列表
pub fn fill_model(
    history_model: &Rc<VecModel<HistoryItem>>,
    items: &[ClipboardItem],
) -> Vec<ThumbJob> {
    let mut pending = Vec::new();
    history_model.set_vec(
        items
            .iter()
            .map(|item| {
                let (hi, task) = item_to_history_item(item);
                if let Some(t) = task {
                    pending.push(t);
                }
                hi
            })
            .collect::<Vec<_>>(),
    );
    pending
}

/// 追加查询结果到 model 末尾（分页加载更多时调用）
/// 返回需要异步加载缩略图的任务列表
pub fn append_model(
    history_model: &Rc<VecModel<HistoryItem>>,
    items: &[ClipboardItem],
) -> Vec<ThumbJob> {
    let mut pending = Vec::new();
    if items.is_empty() {
        return pending;
    }
    for item in items {
        let (hi, task) = item_to_history_item(item);
        if let Some(t) = task {
            pending.push(t);
        }
        history_model.push(hi);
    }
    pending
}
