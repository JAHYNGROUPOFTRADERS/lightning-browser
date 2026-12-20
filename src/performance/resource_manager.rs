//! Adaptive resource budget manager.

use crate::config::OperatingMode;
use crate::performance::memory::{MemorySample, SystemMemory};

/// Recommended action produced by a low-frequency resource check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResourceAction {
    None,
    SleepIdleTabs,
    AggressiveTrim,
}

/// Evaluates current browser PSS + system RAM pressure against the budget.
#[derive(Debug, Clone)]
pub struct ResourceManager {
    pub mode: OperatingMode,
    pub memory_budget_mib: u64,
}

impl ResourceManager {
    pub fn new(mode: OperatingMode, memory_budget_mib: u64) -> Self {
        Self {
            mode,
            memory_budget_mib: memory_budget_mib.max(128),
        }
    }

    pub fn evaluate(&self, sample: MemorySample, system: Option<SystemMemory>) -> ResourceAction {
        let browser_pss_mib = sample.total_pss_mib();
        let sys_pressure = system.map(SystemMemory::pressure_ratio).unwrap_or(0.0);

        if sys_pressure >= 0.90 || browser_pss_mib >= (self.memory_budget_mib as f64 * 1.25) {
            return ResourceAction::AggressiveTrim;
        }
        if sys_pressure >= 0.80 || browser_pss_mib >= self.memory_budget_mib as f64 {
            return ResourceAction::SleepIdleTabs;
        }
        ResourceAction::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triggers_trim_when_over_budget() {
        let mgr = ResourceManager::new(OperatingMode::UltraLight, 300);
        let sample = MemorySample {
            main_pss_kib: 100 * 1024,
            children_pss_kib: 300 * 1024,
            ..Default::default()
        };
        assert_eq!(mgr.evaluate(sample, None), ResourceAction::AggressiveTrim);
    }
}
