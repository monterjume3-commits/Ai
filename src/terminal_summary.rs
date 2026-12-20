//! ตัวสรุปผลคำสั่งเทอร์มินัลในตัว (ไม่ใช้ AI) — อ่านเอาต์พุตแล้วบอกว่า "สำเร็จจริงไหม / ผลเป็นอย่างไร"
//!
//! แยกจากข้อความ `exit code 0` เพราะคำสั่งอย่าง `curl` จะจบด้วย 0 แม้เซิร์ฟเวอร์ตอบ error
//! โมดูลนี้ใช้เฉพาะ std (สแกนสตริง JSON เอง) จึงทดสอบแยกได้โดยไม่ต้องพึ่งเครต

/// สรุปผลแบบ markdown (หัวข้อ "📋 สรุปผล" + รายการ) สำหรับข้อความในแชท
pub fn summarize(
    command: &str,
    exit_code: Option<i64>,
    timed_out: bool,
    stdout: &str,
    stderr: &str,
    duration_ms: Option<u64>,
) -> String {
    let lines = summary_lines(command, exit_code, timed_out, stdout, stderr, duration_ms);
    format!("**📋 สรุปผล**\n\n- {}", lines.join("\n- "))
}

/// สรุปผลแบบข้อความล้วน (ไม่มี markdown) สำหรับกล่องเอาต์พุตของไทม์ไลน์
pub fn summarize_plain(
    command: &str,
    exit_code: Option<i64>,
    timed_out: bool,
    stdout: &str,
    stderr: &str,
    duration_ms: Option<u64>,
) -> String {
    let lines = summary_lines(command, exit_code, timed_out, stdout, stderr, duration_ms);
    format!("📋 สรุปผล\n{}", lines.iter().map(|l| format!("  • {l}")).collect::<Vec<_>>().join("\n"))
}

fn summary_lines(
    command: &str,
    exit_code: Option<i64>,
    timed_out: bool,
    stdout: &str,
    stderr: &str,
    duration_ms: Option<u64>,
) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let out = stdout.trim();
    let err = stderr.trim();
    let is_curl = command.contains("curl ") || command.trim_start().starts_with("curl");

    // ── 1) ตัดสินผลหลัก ──
    if timed_out {
        lines.push("⏱ หมดเวลา — คำสั่งใช้เวลานานเกินกำหนดและถูกหยุด (ผลที่เห็นอาจไม่ครบ)".into());
    } else if exit_code != Some(0) {
        lines.push(format!("❌ ล้มเหลว — {}", failure_reason(command, is_curl, exit_code, err)));
    } else if out.starts_with('{') || out.starts_with('[') {
        lines.extend(summarize_json(out));
    } else if out.starts_with("HTTP/") {
        lines.push(summarize_http_headers(out));
    } else if out.is_empty() && err.is_empty() {
        lines.push("✅ สำเร็จ — คำสั่งไม่พิมพ์อะไรออกมา (ปกติสำหรับคำสั่งแบบ mkdir, cd, touch ฯลฯ)".into());
    } else if out.is_empty() {
        lines.push("✅ จบปกติ (exit code 0) แต่ไม่มีเอาต์พุตหลัก — ดูข้อความ stderr ด้านล่าง".into());
    } else {
        let n = out.lines().count();
        let first = out.lines().next().unwrap_or("").trim();
        lines.push(format!("✅ สำเร็จ — เอาต์พุต {n} บรรทัด · บรรทัดแรก: {}", clip(first, 100)));
    }

    // ── 2) ข้อมูลเสริม ──
    if exit_code == Some(0) && !timed_out && !err.is_empty() {
        let n = err.lines().count();
        lines.push(format!("⚠ มีข้อความใน stderr {n} บรรทัด (อาจเป็นแค่คำเตือน/ความคืบหน้า)"));
    }
    if let Some(ms) = duration_ms {
        lines.push(format!("⏱ ใช้เวลา {}", fmt_duration(ms)));
    }

    lines
}

fn fmt_duration(ms: u64) -> String {
    if ms < 1000 {
        format!("{ms} มิลลิวินาที")
    } else {
        format!("{:.1} วินาที", ms as f64 / 1000.0)
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}…")
    }
}

fn last_line(s: &str) -> &str {
    s.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("").trim()
}

fn failure_reason(command: &str, is_curl: bool, exit_code: Option<i64>, err: &str) -> String {
    let lower = err.to_lowercase();
    if lower.contains("command not found") || lower.contains("not found") && exit_code == Some(127) {
        let name = command.split_whitespace().next().unwrap_or("");
        return format!("ไม่พบคำสั่ง `{name}` (ยังไม่ได้ติดตั้ง หรือพิมพ์ชื่อผิด)");
    }
    if lower.contains("permission denied") {
        if cfg!(target_os = "android") {
            return "ไม่มีสิทธิ์ (permission denied) — ถ้าเป็น /sdcard ให้กดปุ่ม \"ขอสิทธิ์ไฟล์\" ใต้ช่องพิมพ์ · /data ของแอปอื่นเปิดไม่ได้บน Android · ใช้โฟลเดอร์ ~ ของแอปแทนได้".into();
        }
        return "ไม่มีสิทธิ์ (permission denied)".into();
    }
    if lower.contains("no such file or directory") {
        return format!("ไม่พบไฟล์หรือโฟลเดอร์ — {}", clip(last_line(err), 120));
    }
    if is_curl {
        let why = match exit_code {
            Some(6) => "แปลงชื่อโดเมนไม่ได้ (DNS) — เช็กอินเทอร์เน็ต/ชื่อเว็บ",
            Some(7) => "เชื่อมต่อเซิร์ฟเวอร์ไม่ได้ (ปฏิเสธการเชื่อมต่อ) — เซิร์ฟเวอร์อาจยังไม่เปิดหรือพอร์ตผิด",
            Some(22) => "เซิร์ฟเวอร์ตอบ HTTP 4xx/5xx",
            Some(28) => "หมดเวลาเชื่อมต่อ/รอคำตอบ",
            Some(35) | Some(60) => "ปัญหา SSL/ใบรับรอง",
            Some(52) => "เซิร์ฟเวอร์ไม่ส่งข้อมูลกลับมาเลย",
            Some(56) => "การรับข้อมูลถูกตัดกลางคัน",
            _ => "",
        };
        if !why.is_empty() {
            return format!("curl exit {}: {why}", exit_code.unwrap_or(-1));
        }
    }
    let code = match exit_code {
        Some(c) => format!("exit code {c}"),
        None => "ไม่มี exit code (ถูกหยุดกลางคัน)".to_string(),
    };
    if err.is_empty() {
        code
    } else {
        format!("{code} · {}", clip(last_line(err), 160))
    }
}

fn summarize_http_headers(out: &str) -> String {
    let first = out.lines().next().unwrap_or("").trim();
    let code: u32 = first.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    let icon = match code {
        200..=299 => "✅",
        300..=399 => "↪",
        _ => "⚠",
    };
    format!("{icon} เซิร์ฟเวอร์ตอบ {first}")
}

// ───────────────────────── JSON ─────────────────────────

fn summarize_json(out: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();

    // รูปแบบ error ของ API: {"error": {...}} หรือ {"error":"..."} โดยไม่มี choices
    let has_choices = find_key(out, "choices").is_some();
    if !has_choices {
        if let Some(pos) = find_key(out, "error") {
            let after = out[pos..].trim_start();
            if !after.starts_with("null") {
                let msg = field_str(out, "message")
                    .or_else(|| if after.starts_with('"') { read_string(after).map(|(s, _)| s) } else { None })
                    .unwrap_or_else(|| clip(after, 120));
                let mut line = format!("⚠ คำสั่งรันได้ แต่เซิร์ฟเวอร์ตอบ error — {}", clip(&msg, 200));
                if let Some(code) = field_str(out, "code").or_else(|| field_num(out, "code")) {
                    line.push_str(&format!(" (code {code})"));
                }
                v.push(line);
                return v;
            }
        }
    }

    if has_choices {
        // รูปแบบ OpenAI chat completion
        let content = field_str(out, "content").unwrap_or_default();
        let finish = field_str(out, "finish_reason").unwrap_or_default();
        let model = field_str(out, "model");
        if content.trim().is_empty() {
            v.push("⚠ API ตอบกลับได้ แต่ข้อความตอบว่างเปล่า (โมเดลอาจใช้โทเคนหมดกับการคิด หรือถูกกรอง)".into());
        } else {
            v.push("✅ สำเร็จ — API ตอบกลับแล้ว".into());
        }
        if let Some(m) = model {
            v.push(format!("โมเดล: {m}"));
        }
        if !content.trim().is_empty() {
            let one_line = content.split_whitespace().collect::<Vec<_>>().join(" ");
            v.push(format!("คำตอบ ({} ตัวอักษร): {}", content.chars().count(), clip(&one_line, 220)));
        }
        match finish.as_str() {
            "length" => v.push("⚠ ตอบไม่จบ — ชน max_tokens (เพิ่ม max_tokens ถ้าต้องการคำตอบเต็ม)".into()),
            "" | "stop" => {}
            other => v.push(format!("จบเพราะ: {other}")),
        }
        let (p, c, t) = (
            field_num(out, "prompt_tokens"),
            field_num(out, "completion_tokens"),
            field_num(out, "total_tokens"),
        );
        if let (Some(p), Some(c)) = (&p, &c) {
            let total = t.map(|t| format!(" · รวม {t}")).unwrap_or_default();
            v.push(format!("โทเคน: ส่ง {p} · ตอบ {c}{total}"));
        }
        return v;
    }

    // JSON ทั่วไป
    let keys = top_level_keys(out);
    let kind = if out.starts_with('[') { "อาร์เรย์" } else { "ออบเจ็กต์" };
    let balanced = braces_balanced(out);
    let mut line = format!("✅ สำเร็จ — ได้ JSON ({kind}, {} ตัวอักษร)", out.chars().count());
    if !keys.is_empty() {
        let shown: Vec<&str> = keys.iter().take(8).map(|s| s.as_str()).collect();
        line.push_str(&format!(" · คีย์หลัก: {}", shown.join(", ")));
        if keys.len() > 8 {
            line.push_str(&format!(" … (+{})", keys.len() - 8));
        }
    }
    v.push(line);
    if !balanced {
        v.push("⚠ JSON ดูไม่ครบ (วงเล็บไม่ปิด) — เอาต์พุตอาจถูกตัดหรือมีตัวหนังสือปนมา".into());
    }
    v
}

fn braces_balanced(s: &str) -> bool {
    let (mut depth, mut in_str, mut esc) = (0i64, false, false);
    for ch in s.chars() {
        if in_str {
            if esc {
                esc = false;
            } else if ch == '\\' {
                esc = true;
            } else if ch == '"' {
                in_str = false;
            }
            continue;
        }
        match ch {
            '"' => in_str = true,
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            _ => {}
        }
    }
    depth == 0 && !in_str
}

/// ชื่อคีย์ระดับบนสุดของออบเจ็กต์ JSON (ข้ามค่าซ้อนใน)
fn top_level_keys(s: &str) -> Vec<String> {
    let mut keys = Vec::new();
    if !s.starts_with('{') {
        return keys;
    }
    let mut depth = 0i64;
    let mut i = 0usize;
    while i < s.len() {
        let rest = &s[i..];
        let ch = rest.chars().next().unwrap();
        match ch {
            '{' | '[' => depth += 1,
            '}' | ']' => depth -= 1,
            '"' => {
                if let Some((text, used)) = read_string(rest) {
                    if depth == 1 && rest[used..].trim_start().starts_with(':') {
                        keys.push(text);
                    }
                    i += used;
                    continue;
                } else {
                    break;
                }
            }
            _ => {}
        }
        i += ch.len_utf8();
    }
    keys
}

/// หาคีย์ `"key"` (ตามด้วย `:`) ครั้งแรก คืนตำแหน่งหลัง `:` ของค่า
fn find_key(s: &str, key: &str) -> Option<usize> {
    let needle = format!("\"{key}\"");
    let mut from = 0usize;
    while let Some(rel) = s[from..].find(&needle) {
        let after = from + rel + needle.len();
        let tail = &s[after..];
        let trimmed = tail.trim_start();
        if let Some(rest) = trimmed.strip_prefix(':') {
            let value_start = s.len() - rest.len();
            return Some(value_start);
        }
        from = after;
    }
    None
}

fn field_str(s: &str, key: &str) -> Option<String> {
    let pos = find_key(s, key)?;
    let rest = s[pos..].trim_start();
    if rest.starts_with('"') {
        read_string(rest).map(|(t, _)| t)
    } else {
        None
    }
}

fn field_num(s: &str, key: &str) -> Option<String> {
    let pos = find_key(s, key)?;
    let rest = s[pos..].trim_start();
    let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    if num.is_empty() {
        None
    } else {
        Some(num)
    }
}

/// อ่านสตริง JSON ที่ขึ้นต้นด้วย `"` คืน (ข้อความถอดรหัส escape แล้ว, จำนวนไบต์ที่ใช้ รวมเครื่องหมายคำพูด)
fn read_string(s: &str) -> Option<(String, usize)> {
    let mut chars = s.char_indices();
    if chars.next()?.1 != '"' {
        return None;
    }
    let mut out = String::new();
    let mut pending_high: Option<u32> = None;
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => return Some((out, idx + 1)),
            '\\' => {
                let (_, e) = chars.next()?;
                match e {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => {}
                    'b' | 'f' => {}
                    'u' => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            code = code * 16 + chars.next()?.1.to_digit(16)?;
                        }
                        if (0xD800..0xDC00).contains(&code) {
                            pending_high = Some(code);
                        } else if (0xDC00..0xE000).contains(&code) {
                            if let Some(h) = pending_high.take() {
                                let full = 0x10000 + ((h - 0xD800) << 10) + (code - 0xDC00);
                                if let Some(c) = char::from_u32(full) {
                                    out.push(c);
                                }
                            }
                        } else if let Some(c) = char::from_u32(code) {
                            out.push(c);
                        }
                    }
                    other => out.push(other), // \" \\ \/
                }
            }
            c => out.push(c),
        }
    }
    None // สตริงไม่ปิด (เอาต์พุตถูกตัด)
}

#[cfg(test)]
mod tests {
    use super::*;

    const OK_JSON: &str = r#"{"id":"chatcmpl-f01c04f2","object":"chat.completion","model":"llama-3.3-70b","choices":[{"index":0,"message":{"role":"assistant","content":"Fast AI inference matters because\nit cuts latency."},"finish_reason":"stop"}],"usage":{"prompt_tokens":17,"completion_tokens":42,"total_tokens":59}}"#;

    #[test]
    fn chat_completion_success() {
        let s = summarize("curl -s https://x/v1/chat/completions", Some(0), false, OK_JSON, "", Some(850));
        assert!(s.contains("API ตอบกลับแล้ว"), "{s}");
        assert!(s.contains("llama-3.3-70b"), "{s}");
        assert!(s.contains("Fast AI inference matters because it cuts latency."), "{s}");
        assert!(s.contains("ส่ง 17 · ตอบ 42 · รวม 59"), "{s}");
        assert!(s.contains("850 มิลลิวินาที"), "{s}");
    }

    #[test]
    fn api_error_with_exit_zero_is_flagged() {
        let j = r#"{"error":{"message":"Invalid API key provided","type":"auth","code":"invalid_api_key"}}"#;
        let s = summarize("curl -s https://x", Some(0), false, j, "", None);
        assert!(s.contains("เซิร์ฟเวอร์ตอบ error"), "{s}");
        assert!(s.contains("Invalid API key provided"), "{s}");
        assert!(s.contains("invalid_api_key"), "{s}");
        assert!(!s.contains("✅"), "{s}");
    }

    #[test]
    fn truncated_by_max_tokens() {
        let j = OK_JSON.replace("\"stop\"", "\"length\"");
        let s = summarize("curl x", Some(0), false, &j, "", None);
        assert!(s.contains("ชน max_tokens"), "{s}");
    }

    #[test]
    fn empty_content_warns() {
        let j = r#"{"choices":[{"message":{"role":"assistant","content":""},"finish_reason":"stop"}]}"#;
        let s = summarize("curl x", Some(0), false, j, "", None);
        assert!(s.contains("ว่างเปล่า"), "{s}");
    }

    #[test]
    fn curl_connection_refused() {
        let s = summarize("curl -s http://localhost:8080", Some(7), false, "", "curl: (7) Failed to connect", None);
        assert!(s.contains("❌") && s.contains("ปฏิเสธการเชื่อมต่อ"), "{s}");
    }

    #[test]
    fn command_not_found() {
        let s = summarize("foo --bar", Some(127), false, "", "bash: foo: command not found", None);
        assert!(s.contains("ไม่พบคำสั่ง `foo`"), "{s}");
    }

    #[test]
    fn timeout_and_empty_and_plain() {
        assert!(summarize("sleep 999", None, true, "", "", None).contains("หมดเวลา"));
        assert!(summarize("mkdir a", Some(0), false, "", "", None).contains("ไม่พิมพ์อะไร"));
        let s = summarize("git status", Some(0), false, "On branch main\nnothing to commit", "", None);
        assert!(s.contains("2 บรรทัด") && s.contains("On branch main"), "{s}");
    }

    #[test]
    fn generic_json_and_truncated_json() {
        let s = summarize("curl x", Some(0), false, r#"{"a":1,"b":{"c":2},"d":[1,2]}"#, "", None);
        assert!(s.contains("คีย์หลัก: a, b, d"), "{s}");
        let s = summarize("curl x", Some(0), false, r#"{"a":"abc"#, "", None);
        assert!(s.contains("ไม่ครบ"), "{s}");
    }

    #[test]
    fn stderr_warning_on_success_and_http_headers() {
        let s = summarize("npm i", Some(0), false, "added 3 packages", "npm warn deprecated x", None);
        assert!(s.contains("stderr"), "{s}");
        let s = summarize("curl -I x", Some(0), false, "HTTP/2 404\nserver: x", "", None);
        assert!(s.contains("⚠") && s.contains("HTTP/2 404"), "{s}");
    }

    #[test]
    fn plain_variant_has_no_markdown() {
        let s = summarize_plain("curl x", Some(0), false, OK_JSON, "", None);
        assert!(s.starts_with("📋 สรุปผล\n  • ") && !s.contains("**"), "{s}");
    }

    #[test]
    fn unicode_escapes() {
        let j = r#"{"choices":[{"message":{"content":"\u0e2a\u0e27\u0e31\u0e2a\u0e14\u0e35 \ud83d\ude00"},"finish_reason":"stop"}]}"#;
        let s = summarize("curl x", Some(0), false, j, "", None);
        assert!(s.contains("สวัสดี 😀"), "{s}");
    }
}
