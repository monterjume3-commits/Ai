//! Small, dependency-free helpers about the device the backend runs on.
//!
//! Everything here reads `/proc` and `/sys` on a best-effort basis (Linux, Android and
//! Termux). On other platforms, or when the files cannot be read, the functions return
//! `None` / an empty list and callers fall back to conservative defaults.

use std::fs;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ram {
    pub total_mb: u64,
    pub available_mb: u64,
}

/// Value (in kB) of a `/proc/meminfo`-style line such as `MemTotal:  16318412 kB`.
pub fn parse_meminfo_kb(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let rest = line.strip_prefix(key)?.strip_prefix(':')?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

pub fn device_ram() -> Option<Ram> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let total = parse_meminfo_kb(&text, "MemTotal")?;
    let available = parse_meminfo_kb(&text, "MemAvailable").unwrap_or(0);
    Some(Ram {
        total_mb: total / 1024,
        available_mb: available / 1024,
    })
}

/// Resident memory (kB) from the contents of `/proc/<pid>/status`.
pub fn parse_vmrss_kb(status: &str) -> Option<u64> {
    parse_meminfo_kb(status, "VmRSS")
}

pub fn process_rss_mb(pid: u32) -> Option<u64> {
    let text = fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    parse_vmrss_kb(&text).map(|kb| kb / 1024)
}

/// Number of "big" cores given each core's maximum frequency (kHz).
///
/// Phones mix fast and slow cores. Running inference threads on the slow ones drags the
/// whole run down, so we only count cores that reach at least 75% of the fastest core's
/// frequency. Returns `None` when the cores are (nearly) identical (desktop CPUs) or no
/// frequencies are known, so the caller can use its generic default instead.
pub fn pick_big_cores(freqs_khz: &[u64]) -> Option<usize> {
    let max = *freqs_khz.iter().max()?;
    let min = *freqs_khz.iter().min()?;
    if max == 0 || min * 100 >= max * 85 {
        return None;
    }
    Some(freqs_khz.iter().filter(|&&f| f * 100 >= max * 75).count())
}

fn read_core_freqs_khz() -> Vec<u64> {
    let Ok(rd) = fs::read_dir("/sys/devices/system/cpu") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_cpu = name
            .strip_prefix("cpu")
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
        if !is_cpu {
            continue;
        }
        let path = entry.path().join("cpufreq/cpuinfo_max_freq");
        if let Some(f) = fs::read_to_string(path)
            .ok()
            .and_then(|s| s.trim().parse::<u64>().ok())
        {
            out.push(f);
        }
    }
    out
}

/// Cached: the core layout never changes while the app runs.
pub fn big_core_count() -> Option<usize> {
    static BIG: OnceLock<Option<usize>> = OnceLock::new();
    *BIG.get_or_init(|| pick_big_cores(&read_core_freqs_khz()))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Temp {
    pub celsius: f32,
    /// `true` = battery/body temperature (phones), `false` = a SoC thermal zone.
    pub battery: bool,
}

fn plausible(c: f32) -> bool {
    (10.0..=120.0).contains(&c)
}

/// Best-effort device temperature. Prefers the battery sensor (what the user feels and
/// what makes phones throttle) and falls back to the hottest readable thermal zone.
pub fn device_temp() -> Option<Temp> {
    if let Some(c) = fs::read_to_string("/sys/class/power_supply/battery/temp")
        .ok()
        .and_then(|s| s.trim().parse::<f32>().ok())
        .map(|v| v / 10.0)
        .filter(|c| plausible(*c))
    {
        return Some(Temp {
            celsius: c,
            battery: true,
        });
    }
    let mut best: Option<f32> = None;
    for entry in fs::read_dir("/sys/class/thermal").ok()?.flatten() {
        if !entry
            .file_name()
            .to_string_lossy()
            .starts_with("thermal_zone")
        {
            continue;
        }
        let Some(raw) = fs::read_to_string(entry.path().join("temp"))
            .ok()
            .and_then(|s| s.trim().parse::<f32>().ok())
        else {
            continue;
        };
        let c = if raw.abs() >= 1000.0 {
            raw / 1000.0
        } else {
            raw
        };
        if plausible(c) && best.is_none_or(|b| c > b) {
            best = Some(c);
        }
    }
    best.map(|celsius| Temp {
        celsius,
        battery: false,
    })
}

/// Value of an unlabelled Prometheus sample such as `llamacpp:predicted_tokens_seconds 12.3`.
pub fn parse_prom_metric(text: &str, name: &str) -> Option<f64> {
    text.lines().find_map(|line| {
        let rest = line.strip_prefix(name)?;
        if !rest.starts_with(' ') {
            return None;
        }
        rest.trim().parse::<f64>().ok().filter(|v| v.is_finite())
    })
}

/// Default context length for a device with this much RAM. Small contexts save memory
/// and speed up prompt processing; big devices can afford more.
pub fn default_ctx_for_ram(total_mb: Option<u64>) -> u32 {
    match total_mb {
        None => 4096,
        Some(m) if m < 4096 => 2048,
        Some(m) if m < 10240 => 4096,
        Some(_) => 8192,
    }
}

/// Index of the largest model that comfortably fits: its runtime need (weights + KV
/// cache + overhead, in MB) must stay within 55% of total RAM, leaving the rest for the
/// OS and other apps. Returns `None` when nothing fits.
pub fn recommend_index(needed_mb: &[u32], total_ram_mb: u64) -> Option<usize> {
    let budget = total_ram_mb * 55 / 100;
    needed_mb
        .iter()
        .enumerate()
        .filter(|(_, &n)| u64::from(n) <= budget)
        .max_by_key(|(_, &n)| n)
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meminfo_parsing() {
        let t = "MemTotal:       16318412 kB\nMemFree:  100 kB\nMemAvailable:    8000000 kB\n";
        assert_eq!(parse_meminfo_kb(t, "MemTotal"), Some(16318412));
        assert_eq!(parse_meminfo_kb(t, "MemAvailable"), Some(8000000));
        assert_eq!(parse_meminfo_kb(t, "Mem"), None);
        assert_eq!(parse_meminfo_kb(t, "SwapTotal"), None);
        assert_eq!(parse_vmrss_kb("Name:\tx\nVmRSS:\t  2048 kB\n"), Some(2048));
    }

    #[test]
    fn big_core_selection() {
        // 1 prime + 3 gold + 4 silver
        let f = [3300, 3000, 3000, 3000, 2000, 2000, 2000, 2000];
        assert_eq!(pick_big_cores(&f), Some(4));
        // 4 + 4
        let f = [2800, 2800, 2800, 2800, 2000, 2000, 2000, 2000];
        assert_eq!(pick_big_cores(&f), Some(4));
        // 1 + 3 + 2 + 2
        let f = [3300, 3150, 3150, 3150, 2960, 2960, 2270, 2270];
        assert_eq!(pick_big_cores(&f), Some(6));
        // identical cores (desktop) and unknown layouts fall back to the caller's default
        assert_eq!(pick_big_cores(&[4500; 8]), None);
        assert_eq!(pick_big_cores(&[]), None);
        assert_eq!(pick_big_cores(&[0, 0]), None);
    }

    #[test]
    fn prometheus_parsing() {
        let t = "# HELP llamacpp:predicted_tokens_seconds x\n\
                 llamacpp:predicted_tokens_seconds_total 5\n\
                 llamacpp:predicted_tokens_seconds 12.5\n\
                 llamacpp:prompt_tokens_seconds nan\n";
        assert_eq!(
            parse_prom_metric(t, "llamacpp:predicted_tokens_seconds"),
            Some(12.5)
        );
        assert_eq!(parse_prom_metric(t, "llamacpp:prompt_tokens_seconds"), None);
        assert_eq!(parse_prom_metric(t, "llamacpp:missing"), None);
    }

    #[test]
    fn ctx_by_ram() {
        assert_eq!(default_ctx_for_ram(None), 4096);
        assert_eq!(default_ctx_for_ram(Some(3000)), 2048);
        assert_eq!(default_ctx_for_ram(Some(7400)), 4096);
        assert_eq!(default_ctx_for_ram(Some(11000)), 8192);
    }

    #[test]
    fn model_recommendation() {
        // 0.5B, 1.5B, 4B, 8B (runtime MB)
        let need = [900, 2000, 3600, 6500];
        assert_eq!(recommend_index(&need, 3000), Some(0)); // budget 1650
        assert_eq!(recommend_index(&need, 4000), Some(1)); // budget 2200
        assert_eq!(recommend_index(&need, 6000), Some(1)); // budget 3300
        assert_eq!(recommend_index(&need, 7400), Some(2)); // budget 4070
        assert_eq!(recommend_index(&need, 11500), Some(2)); // budget 6325: 8B just misses
        assert_eq!(recommend_index(&need, 12000), Some(3)); // budget 6600
        assert_eq!(recommend_index(&need, 1000), None);
    }
}
