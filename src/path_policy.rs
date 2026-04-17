//! Hybrid-Routing: Entscheidungsmatrix + dokumentierbarer `SelectionReason` (Telemetrie / PATH_SWITCH_NOTICE).

use crate::constants::{SelectedPath, WorkloadClass};
use crate::path_selector::{default_path, select_path, EffectivePaths};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SelectionReason {
    /// Default laut `workloadClass`, alle Pfade gesund.
    DefaultWorkloadHealthy,
    TbPreferredHealthy,
    TbOverloadedFallbackRemote,
    TbUnstableFallbackRemote,
    TbBlockedRemoteFallback,
    TbBlockedNoRemoteFail,
    RemotePreferredHealthy,
    RemoteDegradedTbSpareCapacity,
    RemoteBlockedTbFallback,
    RemoteBlockedNoTbFail,
}

pub fn select_path_with_reason(
    e: EffectivePaths,
    workload: WorkloadClass,
) -> (SelectedPath, SelectionReason) {
    let preferred = default_path(workload);
    match preferred {
        SelectedPath::TbLocal => {
            if e.tb_available && !e.tb_overloaded && !e.tb_unstable {
                return (SelectedPath::TbLocal, SelectionReason::TbPreferredHealthy);
            }
            if e.remote_available {
                if e.tb_unstable {
                    return (
                        SelectedPath::RemoteTcp,
                        SelectionReason::TbUnstableFallbackRemote,
                    );
                }
                if e.tb_overloaded {
                    return (
                        SelectedPath::RemoteTcp,
                        SelectionReason::TbOverloadedFallbackRemote,
                    );
                }
                return (
                    SelectedPath::RemoteTcp,
                    SelectionReason::TbBlockedRemoteFallback,
                );
            }
            (
                SelectedPath::TbLocal,
                SelectionReason::TbBlockedNoRemoteFail,
            )
        }
        SelectedPath::RemoteTcp => {
            if e.remote_available && !e.remote_degraded {
                return (
                    SelectedPath::RemoteTcp,
                    SelectionReason::RemotePreferredHealthy,
                );
            }
            if e.tb_available && e.spare_capacity_tb {
                return (
                    SelectedPath::TbLocal,
                    SelectionReason::RemoteDegradedTbSpareCapacity,
                );
            }
            if e.tb_available {
                return (
                    SelectedPath::TbLocal,
                    SelectionReason::RemoteBlockedTbFallback,
                );
            }
            (
                SelectedPath::RemoteTcp,
                SelectionReason::RemoteBlockedNoTbFail,
            )
        }
    }
}

/// Stellt sicher, dass die vereinfachte `select_path`-Funktion mit dieser Matrix übereinstimmt.
#[cfg(test)]
mod consistency {
    use super::*;
    use crate::path_selector::select_path;

    #[test]
    fn matches_core_selector() {
        let e = EffectivePaths {
            tb_available: true,
            tb_overloaded: true,
            tb_unstable: false,
            remote_available: true,
            remote_degraded: false,
            spare_capacity_tb: true,
        };
        let (p, _) = select_path_with_reason(e, WorkloadClass::Interactive);
        assert_eq!(p, select_path(e, WorkloadClass::Interactive));
    }
}
