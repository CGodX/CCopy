//! 通用工具函数

pub fn now_millis() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

pub fn short_text(text: &str) -> String {
    let trimmed = text.trim();
    let mut iter = trimmed.chars();
    let mut preview: String = iter.by_ref().take(300).collect();
    if iter.next().is_some() {
        preview.push_str("...");
    }
    preview
}

/// 固定实现的 SipHash-1-3 (k0=0, k1=0)，输出与当前标准库 DefaultHasher 完全兼容，
/// 同时保证未来升级 Rust 编译器版本时哈希结果永不变化，确保本地唯一索引与跨端同步主键稳定。
pub fn hash_bytes(kind: &str, bytes: &[u8]) -> String {
    let mut hasher = StableSipHasher13::new();
    // 与 core::hash::Hash for str / [u8] 保持一致的帧边界编码：
    // str::hash 写入字节流 + 0xff；[u8]::hash 写入 usize 长度 + 字节流
    hasher.write(kind.as_bytes());
    hasher.write_u8(0xff);
    hasher.write_usize(bytes.len());
    hasher.write(bytes);
    format!("{:x}", hasher.finish())
}

pub fn hash_content(kind: &str, content: &str) -> String {
    hash_bytes(kind, content.as_bytes())
}

/// 剪贴板文本清洗结果
#[derive(Debug, PartialEq, Eq)]
pub enum CleanedClipboardText {
    /// 正常文本（原样保留）
    Valid(String),
    /// 检测到外部程序把 UTF-8 (如 CF_HTML 头 `Version:0.9...`) 误写入 UTF-16LE 槽位导致的乱码，并成功从中提取出真实可读文本
    Recovered(String),
    /// 检测到乱码封装（如空 HTML 片段、无文字的 `<img>` 富文本头或二进制垃圾），无有效可见文本，应当丢弃
    Discard,
}

/// 检测并修复 Windows 上部分软件将 UTF-8 `CF_HTML` / `RTF` 字节流直接塞进 `CF_UNICODETEXT` 造成的经典双字节错位乱码
/// （典型特征：`Version:0.9\r\nStartHTML:000000...` 被按 UTF-16LE 解码为 `敖獲潩...〰〰〰`）。
pub fn sanitize_clipboard_text(text: &str) -> CleanedClipboardText {
    if text.trim().is_empty() {
        return CleanedClipboardText::Discard;
    }

    // 若文本本身已经是裸露的 CF_HTML 协议头（部分程序把 CF_HTML 当纯文本写出）
    if looks_like_cf_html_header(text) {
        return match extract_text_from_cf_html(text) {
            Some(clean) => CleanedClipboardText::Recovered(clean),
            None => CleanedClipboardText::Discard,
        };
    }

    // 尝试将 UTF-16LE 码元还原回原始字节流，检查是否为误塞入 CF_UNICODETEXT 的 UTF-8 CF_HTML / RTF
    let mut raw_bytes = Vec::with_capacity(text.len() * 2);
    for u in text.encode_utf16() {
        raw_bytes.extend_from_slice(&u.to_le_bytes());
    }
    while raw_bytes.last() == Some(&0) {
        raw_bytes.pop();
    }

    if raw_bytes.starts_with(b"Version:") || raw_bytes.starts_with(b"{\\rtf") {
        let decoded = String::from_utf8_lossy(&raw_bytes);
        if looks_like_cf_html_header(&decoded) {
            return match extract_text_from_cf_html(&decoded) {
                Some(clean) => CleanedClipboardText::Recovered(clean),
                None => CleanedClipboardText::Discard,
            };
        }
        if decoded.starts_with("{\\rtf") {
            return CleanedClipboardText::Discard;
        }
    }

    // 过滤含有大量 NUL / 控制字符的损坏二进制内容
    let bad_ctrl = text
        .chars()
        .filter(|&c| c == '\0' || (c.is_control() && !matches!(c, '\n' | '\r' | '\t')))
        .count();
    if bad_ctrl > 0 && bad_ctrl * 10 >= text.chars().count().max(1) {
        return CleanedClipboardText::Discard;
    }

    CleanedClipboardText::Valid(text.to_string())
}

fn looks_like_cf_html_header(s: &str) -> bool {
    let head: String = s.chars().take(256).collect();
    head.starts_with("Version:")
        && (head.contains("StartHTML:") || head.contains("StartFragment:"))
}

/// 从 Windows CF_HTML 协议包或 HTML 片段中提取纯文本（优先截取 StartFragment..EndFragment，剥离标签并解码常见实体）
pub fn extract_text_from_cf_html(cf_html: &str) -> Option<String> {
    let fragment = extract_cf_html_fragment(cf_html);
    let plain = strip_html_tags(fragment);
    let trimmed = plain.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn extract_cf_html_fragment(s: &str) -> &str {
    const START_MARKER: &str = "<!--StartFragment-->";
    const END_MARKER: &str = "<!--EndFragment-->";
    if let Some(start_idx) = s.find(START_MARKER) {
        let content_start = start_idx + START_MARKER.len();
        if let Some(rel_end) = s[content_start..].find(END_MARKER) {
            return &s[content_start..content_start + rel_end];
        }
        return &s[content_start..];
    }

    // 回退按字节偏移字段 StartFragment:00000123 / EndFragment:00000456 提取
    let start_off = parse_cf_html_offset(s, "StartFragment:");
    let end_off = parse_cf_html_offset(s, "EndFragment:");
    if let (Some(st), Some(ed)) = (start_off, end_off) {
        if st < ed && ed <= s.len() && s.is_char_boundary(st) && s.is_char_boundary(ed) {
            return &s[st..ed];
        }
    }

    // 去掉头部元数据行，取第一个 '<' 之后的内容
    s.find('<').map(|i| &s[i..]).unwrap_or("")
}

fn parse_cf_html_offset(s: &str, key: &str) -> Option<usize> {
    let pos = s.find(key)? + key.len();
    let digits: String = s[pos..]
        .chars()
        .skip_while(|c| *c == ' ')
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// 轻量剥离 HTML 标签并还原常见 HTML 实体，避免把 `<span style="...">` 当作列表预览展示
pub fn strip_html_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut tag_name = String::new();
    let mut skip_block: Option<&'static str> = None;

    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_tag {
            if ch == '>' {
                in_tag = false;
                let lower = tag_name.trim().to_ascii_lowercase();
                if let Some(end_tag) = skip_block {
                    if lower == format!("/{end_tag}") {
                        skip_block = None;
                    }
                } else if lower.starts_with("style") && !lower.starts_with("style=") {
                    if lower == "style" || lower.starts_with("style ") {
                        skip_block = Some("style");
                    }
                } else if lower == "script" || lower.starts_with("script ") {
                    skip_block = Some("script");
                } else if matches!(
                    lower.split_whitespace().next().unwrap_or(""),
                    "br" | "br/" | "/p" | "/div" | "/li" | "/tr" | "/h1" | "/h2" | "/h3"
                ) && !out.ends_with('\n')
                {
                    out.push('\n');
                }
                tag_name.clear();
            } else if tag_name.len() < 24 {
                tag_name.push(ch);
            }
            continue;
        }

        if ch == '<' {
            in_tag = true;
            tag_name.clear();
            continue;
        }

        if skip_block.is_none() {
            out.push(ch);
        }
    }

    decode_html_entities(&out)
}

fn decode_html_entities(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

struct StableSipHasher13 {
    v0: u64,
    v1: u64,
    v2: u64,
    v3: u64,
    ntail: usize,
    tail: u64,
    length: usize,
}

impl StableSipHasher13 {
    fn new() -> Self {
        Self {
            v0: 0x736f6d6570736575,
            v1: 0x646f72616e646f6d,
            v2: 0x6c7967656e657261,
            v3: 0x7465646279746573,
            ntail: 0,
            tail: 0,
            length: 0,
        }
    }

    #[inline]
    fn compress(&mut self, m: u64) {
        self.v3 ^= m;
        self.sip_round();
        self.v0 ^= m;
    }

    #[inline]
    fn sip_round(&mut self) {
        self.v0 = self.v0.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(13);
        self.v1 ^= self.v0;
        self.v0 = self.v0.rotate_left(32);

        self.v2 = self.v2.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(16);
        self.v3 ^= self.v2;

        self.v0 = self.v0.wrapping_add(self.v3);
        self.v3 = self.v3.rotate_left(21);
        self.v3 ^= self.v0;

        self.v2 = self.v2.wrapping_add(self.v1);
        self.v1 = self.v1.rotate_left(17);
        self.v1 ^= self.v2;
        self.v2 = self.v2.rotate_left(32);
    }

    fn write(&mut self, msg: &[u8]) {
        let length = msg.len();
        self.length += length;

        let mut needed = 0;
        if self.ntail != 0 {
            needed = 8 - self.ntail;
            let take = length.min(needed);
            for (i, &b) in msg[..take].iter().enumerate() {
                self.tail |= (b as u64) << ((self.ntail + i) * 8);
            }
            if length < needed {
                self.ntail += length;
                return;
            }
            self.compress(self.tail);
            self.ntail = 0;
            self.tail = 0;
        }

        let rest = &msg[needed..];
        let chunks = rest.chunks_exact(8);
        let rem = chunks.remainder();
        for chunk in chunks {
            let m = u64::from_le_bytes(chunk.try_into().unwrap());
            self.compress(m);
        }

        for (i, &b) in rem.iter().enumerate() {
            self.tail |= (b as u64) << (i * 8);
        }
        self.ntail = rem.len();
    }

    fn write_u8(&mut self, i: u8) {
        self.write(&[i]);
    }

    fn write_usize(&mut self, i: usize) {
        // 统一按 64 位小端写入（64 位平台与标准库 usize 一致）
        self.write(&(i as u64).to_le_bytes());
    }

    fn finish(&self) -> u64 {
        let mut v0 = self.v0;
        let mut v1 = self.v1;
        let mut v2 = self.v2;
        let mut v3 = self.v3;

        let b: u64 = (((self.length as u64) & 0xff) << 56) | self.tail;

        v3 ^= b;
        {
            v0 = v0.wrapping_add(v1);
            v1 = v1.rotate_left(13);
            v1 ^= v0;
            v0 = v0.rotate_left(32);
            v2 = v2.wrapping_add(v3);
            v3 = v3.rotate_left(16);
            v3 ^= v2;
            v0 = v0.wrapping_add(v3);
            v3 = v3.rotate_left(21);
            v3 ^= v0;
            v2 = v2.wrapping_add(v1);
            v1 = v1.rotate_left(17);
            v1 ^= v2;
            v2 = v2.rotate_left(32);
        }
        v0 ^= b;

        v2 ^= 0xff;
        for _ in 0..3 {
            v0 = v0.wrapping_add(v1);
            v1 = v1.rotate_left(13);
            v1 ^= v0;
            v0 = v0.rotate_left(32);
            v2 = v2.wrapping_add(v3);
            v3 = v3.rotate_left(16);
            v3 ^= v2;
            v0 = v0.wrapping_add(v3);
            v3 = v3.rotate_left(21);
            v3 ^= v0;
            v2 = v2.wrapping_add(v1);
            v1 = v1.rotate_left(17);
            v1 ^= v2;
            v2 = v2.rotate_left(32);
        }

        v0 ^ v1 ^ v2 ^ v3
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_text_respects_unicode_char_count() {
        // 150 个中文字符（450 字节 > 300，但字符数 <= 300），不应追加 "..."
        let cn = "中".repeat(150);
        assert_eq!(short_text(&cn), cn);

        // 301 个中文字符，应截断到 300 个字符并追加 "..."
        let cn_long = "中".repeat(301);
        let expected = format!("{}...", "中".repeat(300));
        assert_eq!(short_text(&cn_long), expected);
    }

    #[test]
    fn recovers_or_discards_utf8_cf_html_stuffed_into_utf16le() {
        // 模拟外部软件把 UTF-8 CF_HTML 字节直接塞入 CF_UNICODETEXT (UTF-16LE) 产生 `敖獲潩...〰〰` 乱码
        let cf_html = "Version:0.9\r\nStartHTML:00000097\r\nEndHTML:00000180\r\nStartFragment:00000133\r\nEndFragment:00000160\r\n<html><body><!--StartFragment--><span>真实复制的中文内容</span><!--EndFragment--></body></html>";
        let mut bytes = cf_html.as_bytes().to_vec();
        if bytes.len() % 2 != 0 {
            bytes.push(0);
        }
        let u16s: Vec<u16> = bytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let garbled = String::from_utf16_lossy(&u16s);
        assert!(garbled.starts_with("敖獲潩"));
        assert_eq!(
            sanitize_clipboard_text(&garbled),
            CleanedClipboardText::Recovered("真实复制的中文内容".to_string())
        );

        // 若 CF_HTML 内部仅为空标签或图片标签（无可见文字），应直接丢弃
        let empty_cf_html = "Version:0.9\r\nStartHTML:00000097\r\nStartFragment:00000120\r\n<html><body><!--StartFragment--><img src=\"a.png\"/><!--EndFragment--></body></html>";
        let mut ebytes = empty_cf_html.as_bytes().to_vec();
        if ebytes.len() % 2 != 0 {
            ebytes.push(0);
        }
        let eu16s: Vec<u16> = ebytes
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        let garbled_empty = String::from_utf16_lossy(&eu16s);
        assert_eq!(
            sanitize_clipboard_text(&garbled_empty),
            CleanedClipboardText::Discard
        );

        // 正常中文文本绝不能被误判
        assert_eq!(
            sanitize_clipboard_text("你好世界 192.168.3.2"),
            CleanedClipboardText::Valid("你好世界 192.168.3.2".to_string())
        );
    }

    #[test]
    #[cfg(target_pointer_width = "64")]
    fn stable_hash_matches_std_default_hasher() {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};

        for (kind, data) in [
            ("text", b"hello world".as_slice()),
            ("image", b"\x89PNG\r\n\x1a\n0123456789abcdef".as_slice()),
            ("html", "这是一段中文 HTML 测试内容".as_bytes()),
            ("files", b""),
        ] {
            let mut std_h = DefaultHasher::new();
            kind.hash(&mut std_h);
            data.hash(&mut std_h);
            let expected = format!("{:x}", std_h.finish());
            assert_eq!(hash_bytes(kind, data), expected);
        }
    }
}
