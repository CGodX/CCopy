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
}

/// 缩略图最大边长上限：原图最大边超过此值才缩放，否则保留原尺寸避免放大失真
const THUMB_MAX: u32 = 300;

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

/// 构造占位 HistoryItem（缩略图留空，后台异步填入），并返回需要加载缩略图的任务
fn item_to_history_item(item: &ClipboardItem) -> (HistoryItem, Option<(i32, String)>) {
    let is_image = item.kind == ClipboardKind::Image;
    // 图片项才有缩略图加载任务：携带 id 与 blob_path 交给后台
    let load_task = if is_image {
        item.blob_path
            .as_ref()
            .map(|p| (item.id.unwrap_or(-1) as i32, p.clone()))
    } else {
        None
    };
    // 类型标签文本与对应前缀：文件/图片从 preview 剥离前缀，文本类不显示标签
    let (tag_text, display_text) = match item.kind {
        ClipboardKind::Files => {
            let prefix = "[文件] ";
            let txt = item.preview.strip_prefix(prefix).unwrap_or(&item.preview).to_string();
            ("文件".to_string(), txt)
        }
        ClipboardKind::Image => {
            let prefix = "[图片] ";
            let txt = item.preview.strip_prefix(prefix).unwrap_or(&item.preview).to_string();
            ("图片".to_string(), txt)
        }
        _ => (String::new(), item.preview.clone()),
    };
    let hi = HistoryItem {
        id: item.id.unwrap_or(-1) as i32,
        text: SharedString::from(display_text),
        note: SharedString::from(item.note.as_ref().map(|s| s.as_str()).unwrap_or("")),
        // 缩略图初始为空，has_thumbnail 按 kind 预先占位保证布局高度不跳变
        thumbnail: slint::Image::default(),
        has_thumbnail: is_image && item.blob_path.is_some(),
        blob_path: SharedString::from(item.blob_path.as_deref().unwrap_or("")),
        tag_text: SharedString::from(tag_text),
    };
    (hi, load_task)
}

/// 用查询结果替换整个 model（重置分页、切换分类/搜索时调用）
/// 返回需要异步加载缩略图的 (id, blob_path) 列表
pub fn fill_model(
    history_model: &Rc<VecModel<HistoryItem>>,
    items: &[ClipboardItem],
) -> Vec<(i32, String)> {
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
/// 返回需要异步加载缩略图的 (id, blob_path) 列表
pub fn append_model(
    history_model: &Rc<VecModel<HistoryItem>>,
    items: &[ClipboardItem],
) -> Vec<(i32, String)> {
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
