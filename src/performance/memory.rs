//! Native Linux `/proc/<pid>/smaps_rollup` PSS & RSS reader.
//!
//! Aggregates the main `lightning-browser` process AND all descendant helper
//! processes (`WebKitWebProcess`, `WebKitNetworkProcess`, etc.) so memory
//! figures honestly represent real browser resource consumption.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// Snapshot of memory usage in KiB.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MemorySample {
    pub main_rss_kib: u64,
    pub main_pss_kib: u64,
    pub children_rss_kib: u64,
    pub children_pss_kib: u64,
    pub process_count: usize,
}

impl MemorySample {
    pub fn total_rss_kib(self) -> u64 {
        self.main_rss_kib + self.children_rss_kib
    }

    pub fn total_pss_kib(self) -> u64 {
        self.main_pss_kib + self.children_pss_kib
    }

    pub fn total_pss_mib(self) -> f64 {
        self.total_pss_kib() as f64 / 1024.0
    }

    pub fn main_pss_mib(self) -> f64 {
        self.main_pss_kib as f64 / 1024.0
    }

    pub fn total_rss_mib(self) -> f64 {
        self.total_rss_kib() as f64 / 1024.0
    }
}

/// System RAM snapshot parsed from `/proc/meminfo`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SystemMemory {
    pub total_kib: u64,
    pub available_kib: u64,
}

impl SystemMemory {
    pub fn read() -> Option<Self> {
        let content = fs::read_to_string("/proc/meminfo").ok()?;
        parse_meminfo(&content)
    }

    pub fn available_mib(self) -> u64 {
        self.available_kib / 1024
    }

    pub fn pressure_ratio(self) -> f64 {
        if self.total_kib == 0 {
            return 0.0;
        }
        1.0 - (self.available_kib as f64 / self.total_kib as f64)
    }
}

/// Measures PSS and RSS for `root_pid` and all its descendant PIDs.
pub fn sample_process_tree(root_pid: u32) -> MemorySample {
    let descendants = find_descendants(root_pid);
    let (main_rss, main_pss) = read_pid_mem(root_pid);
    let mut sample = MemorySample {
        main_rss_kib: main_rss,
        main_pss_kib: main_pss,
        children_rss_kib: 0,
        children_pss_kib: 0,
        process_count: 1,
    };

    for pid in descendants {
        let (rss, pss) = read_pid_mem(pid);
        if rss > 0 || pss > 0 {
            sample.children_rss_kib += rss;
            sample.children_pss_kib += pss;
            sample.process_count += 1;
        }
    }
    sample
}

/// Samples the current process tree (`std::process::id()`).
pub fn sample_self_tree() -> MemorySample {
    sample_process_tree(std::process::id())
}

fn read_pid_mem(pid: u32) -> (u64, u64) {
    let rollup_path = format!("/proc/{pid}/smaps_rollup");
    if let Ok(content) = fs::read_to_string(&rollup_path) {
        if let Some(pair) = parse_smaps_rollup(&content) {
            return pair;
        }
    }
    let status_path = format!("/proc/{pid}/status");
    if let Ok(content) = fs::read_to_string(&status_path) {
        if let Some(rss) = parse_vm_rss(&content) {
            return (rss, rss);
        }
    }
    (0, 0)
}

/// Parses `Rss:` and `Pss:` lines (in KiB) from `/proc/<pid>/smaps_rollup`.
pub fn parse_smaps_rollup(content: &str) -> Option<(u64, u64)> {
    let mut rss = None;
    let mut pss = None;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("Rss:") {
            rss = parse_kib_field(rest);
        } else if let Some(rest) = line.strip_prefix("Pss:") {
            pss = parse_kib_field(rest);
        }
    }
    Some((rss?, pss.unwrap_or(rss?)))
}

/// Parses `VmRSS:` (in KiB) from `/proc/<pid>/status`.
pub fn parse_vm_rss(content: &str) -> Option<u64> {
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return parse_kib_field(rest);
        }
    }
    None
}

/// Parses `MemTotal:` and `MemAvailable:` from `/proc/meminfo`.
pub fn parse_meminfo(content: &str) -> Option<SystemMemory> {
    let mut total = None;
    let mut available = None;
    for line in content.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total = parse_kib_field(rest);
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            available = parse_kib_field(rest);
        }
    }
    Some(SystemMemory {
        total_kib: total?,
        available_kib: available?,
    })
}

fn parse_kib_field(rest: &str) -> Option<u64> {
    rest.split_whitespace().next()?.parse::<u64>().ok()
}

fn find_descendants(root_pid: u32) -> Vec<u32> {
    let Ok(entries) = fs::read_dir(Path::new("/proc")) else {
        return Vec::new();
    };
    let mut children_map: HashMap<u32, Vec<u32>> = HashMap::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid_str) = name.to_str() else {
            continue;
        };
        let Ok(pid) = pid_str.parse::<u32>() else {
            continue;
        };
        let stat_path = entry.path().join("stat");
        if let Ok(stat) = fs::read_to_string(stat_path) {
            if let Some(ppid) = parse_ppid_from_stat(&stat) {
                children_map.entry(ppid).or_default().push(pid);
            }
        }
    }

    let mut result = Vec::new();
    let mut stack = vec![root_pid];
    while let Some(current) = stack.pop() {
        if let Some(kids) = children_map.get(&current) {
            for &kid in kids {
                result.push(kid);
                stack.push(kid);
            }
        }
    }
    result
}

fn parse_ppid_from_stat(stat: &str) -> Option<u32> {
    // comm field can contain spaces and parentheses; take after the last ')'.
    let after_comm = stat.rsplit_once(')')?.1;
    let mut fields = after_comm.split_whitespace();
    let _state = fields.next()?;
    let ppid = fields.next()?;
    ppid.parse::<u32>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_smaps_rollup_fixture() {
        let fixture = "\
555555554000-7ffffffff000 ---p 00000000 00:00 0 [rollup]
Rss:               81920 kB
Pss:               45056 kB
";
        let (rss, pss) = parse_smaps_rollup(fixture).expect("parsed");
        assert_eq!(rss, 81920);
        assert_eq!(pss, 45056);
    }

    #[test]
    fn parses_meminfo_fixture() {
        let fixture = "\
MemTotal:        8000000 kB
MemFree:         1000000 kB
MemAvailable:    5000000 kB
";
        let sys = parse_meminfo(fixture).expect("parsed");
        assert_eq!(sys.total_kib, 8_000_000);
        assert_eq!(sys.available_kib, 5_000_000);
    }

    #[test]
    fn parses_ppid_with_spaces_in_comm() {
        let stat = "1234 (WebKit Web Process) S 1000 1000 1000 0 -1 0";
        assert_eq!(parse_ppid_from_stat(stat), Some(1000));
    }
}
