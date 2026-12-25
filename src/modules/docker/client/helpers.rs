use super::*;

pub fn tar_first_file(bytes: &[u8]) -> Option<(String, &[u8])> {
    let mut offset = 0usize;
    while offset + 512 <= bytes.len() {
        let header = &bytes[offset..offset + 512];
        if header.iter().all(|b| *b == 0) {
            break;
        }
        let field = |range: std::ops::Range<usize>| -> String {
            let slice = &header[range];
            let end = slice.iter().position(|b| *b == 0).unwrap_or(slice.len());
            String::from_utf8_lossy(&slice[..end]).to_string()
        };
        let name = field(0..100);
        let prefix = field(345..500);
        let full_name = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let size_field = field(124..136);
        let size = usize::from_str_radix(size_field.trim(), 8).unwrap_or(0);
        let typeflag = header[156];
        let data_start = offset + 512;
        let data_end = data_start.checked_add(size)?;
        if data_end > bytes.len() {
            break;
        }
        if typeflag == b'0' || typeflag == 0 {
            return Some((full_name, &bytes[data_start..data_end]));
        }
        let padded = size.div_ceil(512) * 512;
        offset = data_start + padded;
    }
    None
}

pub fn compute_cpu_percent(stats: &Stats) -> f64 {
    let cpu_delta = stats
        .cpu_stats
        .cpu_usage
        .total_usage
        .saturating_sub(stats.precpu_stats.cpu_usage.total_usage) as f64;
    let system_delta = stats
        .cpu_stats
        .system_cpu_usage
        .unwrap_or(0)
        .saturating_sub(stats.precpu_stats.system_cpu_usage.unwrap_or(0))
        as f64;
    let cpus = stats
        .cpu_stats
        .online_cpus
        .unwrap_or_else(|| {
            stats
                .cpu_stats
                .cpu_usage
                .percpu_usage
                .as_ref()
                .map(|v| v.len() as u64)
                .unwrap_or(1)
        })
        .max(1) as f64;

    if system_delta > 0.0 && cpu_delta > 0.0 {
        (cpu_delta / system_delta) * cpus * 100.0
    } else {
        0.0
    }
}

pub fn format_bytes_adaptive(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

pub(crate) fn format_bytes(bytes: i64) -> String {
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes.max(0) as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else {
        format!("{:.1} MB", b / MB)
    }
}
