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
