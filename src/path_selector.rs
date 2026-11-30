//! PathSelector v1 und Hysterese (Schwellwerte aus Plan 10.6).

use crate::constants::{SelectedPath, WorkloadClass};

/// Rohmetriken eines Messfensters (z. B. 1 s).
#[derive(Debug, Clone, Default)]
pub struct TbWindowMetrics {
    pub p95_queue_delay_ms: f32,
    pub loss_pct: f32,
    pub link_flap_count: u32,
}

#[derive(Debug, Clone, Default)]
pub struct RemoteWindowMetrics {
    pub p99_rtt_ms: f32,
    pub retransmit_pct: f32,
}

/// Konfiguration der Hysterese (Startwerte Plan 10.6).
#[derive(Debug, Clone)]
pub struct HysteresisConfig {
    pub tb_overload_threshold_ms: f32,
    pub tb_overload_consecutive_windows: u32,
    pub tb_loss_unstable_pct: f32,
    pub tb_link_flap_unstable: u32,
    pub remote_degraded_p99_ms: f32,
    pub remote_degraded_retransmit_pct: f32,
    pub tb_cooldown_ticks_after_unstable: u32,
}

impl Default for HysteresisConfig {
    fn default() -> Self {
        Self {
            tb_overload_threshold_ms: 2.0,
            tb_overload_consecutive_windows: 3,
            tb_loss_unstable_pct: 0.5,
            tb_link_flap_unstable: 2,
            remote_degraded_p99_ms: 40.0,
            remote_degraded_retransmit_pct: 2.0,
            tb_cooldown_ticks_after_unstable: 15,
        }
    }
}

/// Interner Zustand für aufeinanderfolgende Messfenster.
#[derive(Debug, Clone, Default)]
pub struct HysteresisState {
    tb_overload_streak: u32,
    tb_unstable: bool,
    remote_degraded: bool,
    /// Aufeinanderfolgende „stabile“ TB-Fenster nach Instabilität (Plan: Rückwechsel erst nach 15s stabil).
    tb_stable_streak: u32,
}

impl HysteresisState {
    pub fn tick(
        &mut self,
        cfg: &HysteresisConfig,
        tb: &TbWindowMetrics,
        remote: &RemoteWindowMetrics,
    ) {
        if tb.p95_queue_delay_ms > cfg.tb_overload_threshold_ms {
            self.tb_overload_streak = self.tb_overload_streak.saturating_add(1);
        } else {
            self.tb_overload_streak = 0;
        }

        let unstable_now = tb.loss_pct > cfg.tb_loss_unstable_pct
            || tb.link_flap_count >= cfg.tb_link_flap_unstable;
        if unstable_now {
            self.tb_unstable = true;
            self.tb_stable_streak = 0;
        } else if self.tb_unstable {
            self.tb_stable_streak = self.tb_stable_streak.saturating_add(1);
            if self.tb_stable_streak >= cfg.tb_cooldown_ticks_after_unstable {
                self.tb_unstable = false;
                self.tb_stable_streak = 0;
            }
        }

        self.remote_degraded = remote.p99_rtt_ms > cfg.remote_degraded_p99_ms
            || remote.retransmit_pct > cfg.remote_degraded_retransmit_pct;
    }

    pub fn tb_overloaded(&self, cfg: &HysteresisConfig) -> bool {
        self.tb_overload_streak >= cfg.tb_overload_consecutive_windows
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PathInputs {
    pub workload: WorkloadClass,
    pub tb_available: bool,
    pub remote_available: bool,
    /// Freie TB-Kapazität für Umleitung von Batch/Replication.
    pub spare_capacity_tb: bool,
}

/// Effektive TB/Remote-Zustände nach Hysterese.
#[derive(Debug, Clone, Copy)]
pub struct EffectivePaths {
    pub tb_available: bool,
    pub tb_overloaded: bool,
    pub tb_unstable: bool,
    pub remote_available: bool,
    pub remote_degraded: bool,
    pub spare_capacity_tb: bool,
}

impl EffectivePaths {
    pub fn from_inputs(
        hysteresis: &HysteresisState,
        cfg: &HysteresisConfig,
        base: PathInputs,
    ) -> Self {
        Self {
            tb_available: base.tb_available,
            tb_overloaded: hysteresis.tb_overloaded(cfg),
            tb_unstable: hysteresis.tb_unstable,
            remote_available: base.remote_available,
            remote_degraded: hysteresis.remote_degraded,
            spare_capacity_tb: base.spare_capacity_tb,
        }
    }
}

pub fn default_path(workload: WorkloadClass) -> SelectedPath {
    match workload {
        WorkloadClass::Interactive | WorkloadClass::Streaming => SelectedPath::TbLocal,
        WorkloadClass::Batch | WorkloadClass::Replication => SelectedPath::RemoteTcp,
    }
}

/// Kernlogik Plan 10.5 (Pseudocode).
pub fn select_path(e: EffectivePaths, workload: WorkloadClass) -> SelectedPath {
    let preferred = default_path(workload);

    match preferred {
        SelectedPath::TbLocal => {
            if e.tb_available && !e.tb_overloaded && !e.tb_unstable {
                return SelectedPath::TbLocal;
            }
            if e.remote_available {
                return SelectedPath::RemoteTcp;
            }
            SelectedPath::TbLocal
        }
        SelectedPath::RemoteTcp => {
            if e.remote_available && !e.remote_degraded {
                return SelectedPath::RemoteTcp;
            }
            if e.tb_available && e.spare_capacity_tb {
                return SelectedPath::TbLocal;
            }
            SelectedPath::RemoteTcp
        }
    }
}

/// Pro Stream: höchstens ein Pfadwechsel je `min_interval_ticks` (Plan: 20 s bei 1 s/Fenster).
#[derive(Debug, Clone, Default)]
pub struct StreamPathSwitchLimiter {
    last_switch_tick: Option<u64>,
}

impl StreamPathSwitchLimiter {
    /// `true`, wenn ein Wechsel erlaubt ist und vermerkt wurde.
    pub fn try_record_switch(&mut self, now_tick: u64, min_interval_ticks: u64) -> bool {
        if let Some(last) = self.last_switch_tick {
            if now_tick.saturating_sub(last) < min_interval_ticks {
                return false;
            }
        }
        self.last_switch_tick = Some(now_tick);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_uses_tb_when_healthy() {
        let e = EffectivePaths {
            tb_available: true,
            tb_overloaded: false,
            tb_unstable: false,
            remote_available: true,
            remote_degraded: false,
            spare_capacity_tb: true,
        };
        assert_eq!(
            select_path(e, WorkloadClass::Interactive),
            SelectedPath::TbLocal
        );
    }

    #[test]
    fn interactive_fails_over_to_remote_when_tb_unstable() {
        let e = EffectivePaths {
            tb_available: true,
            tb_overloaded: false,
            tb_unstable: true,
            remote_available: true,
            remote_degraded: false,
            spare_capacity_tb: true,
        };
        assert_eq!(
            select_path(e, WorkloadClass::Interactive),
            SelectedPath::RemoteTcp
        );
    }

    #[test]
    fn batch_prefers_remote() {
        let e = EffectivePaths {
            tb_available: true,
            tb_overloaded: false,
            tb_unstable: false,
            remote_available: true,
            remote_degraded: false,
            spare_capacity_tb: true,
        };
        assert_eq!(
            select_path(e, WorkloadClass::Batch),
            SelectedPath::RemoteTcp
        );
    }

    #[test]
    fn stream_switch_limiter_enforces_interval() {
        let mut lim = StreamPathSwitchLimiter::default();
        assert!(lim.try_record_switch(100, 20));
        assert!(!lim.try_record_switch(105, 20));
        assert!(lim.try_record_switch(120, 20));
    }

    #[test]
    fn hysteresis_marks_tb_overloaded_after_streak() {
        let cfg = HysteresisConfig::default();
        let mut h = HysteresisState::default();
        for _ in 0..2 {
            h.tick(
                &cfg,
                &TbWindowMetrics {
                    p95_queue_delay_ms: 3.0,
                    ..Default::default()
                },
                &RemoteWindowMetrics::default(),
            );
        }
        assert!(!h.tb_overloaded(&cfg));
        h.tick(
            &cfg,
            &TbWindowMetrics {
                p95_queue_delay_ms: 3.0,
                ..Default::default()
            },
            &RemoteWindowMetrics::default(),
        );
        assert!(h.tb_overloaded(&cfg));
    }
}
