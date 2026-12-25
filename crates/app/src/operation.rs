//! Serialize filament handling and resume until the printer confirms completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Load,
    Unload,
    Purge,
    Resume,
    Configure,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::Unload => "unload",
            Self::Purge => "purge",
            Self::Resume => "resume",
            Self::Configure => "configure",
        }
    }
}

/// Recognize actual filament work, including firmware prompt button commands.
/// A menu such as LOAD_MATERIAL does not move filament and is not completion.
pub fn macro_kind(script: &str) -> Option<Kind> {
    script.lines().find_map(|line| {
        match line
            .split(';')
            .next()?
            .split_whitespace()
            .next()?
            .to_ascii_uppercase()
            .as_str()
        {
            "LOAD_FILAMENT" | "CHANGE_TOOL" | "INSERT_PRUTOK_IFS" => Some(Kind::Load),
            "IN_ZCOLOR" => Some(
                if line
                    .split_whitespace()
                    .any(|p| p.eq_ignore_ascii_case("NAPR=1"))
                {
                    Kind::Unload
                } else {
                    Kind::Load
                },
            ),
            "UNLOAD_FILAMENT"
            | "TOOL_UNLOAD"
            | "LANE_UNLOAD"
            | "REMOVE_PRUTOK_IFS"
            | "IFS_REMOVE_PRUTOK"
            | "_IFS_REMOVE_PRUTOK"
            | "IFS_REMOVE_CURRENT_PRUTOK"
            | "_IFS_REMOVE_CURRENT_PRUTOK" => Some(Kind::Unload),
            "PURGE_FILAMENT" | "PURGE_PRUTOK_IFS" => Some(Kind::Purge),
            "RESUME" | "_INTERACTIVE_LOAD_END" => Some(Kind::Resume),
            _ => None,
        }
    })
}

#[derive(Default)]
pub struct Gate {
    pub active: Option<Kind>,
    pub generation: u64,
    await_live: bool,
}

impl Gate {
    pub fn begin(&mut self, kind: Kind) -> bool {
        if self.active.is_some() {
            return false;
        }
        self.active = Some(kind);
        self.generation = self.generation.wrapping_add(1);
        self.await_live = false;
        true
    }

    /// An RPC timeout/disconnect does not cancel G-code already sent to Klipper.
    /// A successful resume also waits for the live print state to change.
    pub fn finish(&mut self, success: bool, uncertain: bool) -> bool {
        if uncertain || (success && self.active == Some(Kind::Resume)) {
            self.await_live = true;
            return false;
        }
        self.active = None;
        true
    }

    pub fn observe(&mut self, print_state: &str) -> bool {
        if self.active == Some(Kind::Resume)
            && self.await_live
            && matches!(print_state, "printing" | "cancelled" | "complete" | "error")
        {
            self.active = None;
            return true;
        }
        false
    }

    pub fn stopped(&mut self) -> bool {
        self.active.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unload_blocks_loading_purge_and_resume_until_physical_completion() {
        for script in [
            "UNLOAD_FILAMENT",
            "unload_filament T=0",
            "RESPOND TYPE=command MSG=action:prompt_end\nUNLOAD_FILAMENT",
            "_IFS_REMOVE_CURRENT_PRUTOK",
            "IFS_REMOVE_CURRENT_PRUTOK TEMP=250",
            "IFS_REMOVE_PRUTOK PRUTOK=3",
        ] {
            let mut gate = Gate::default();
            assert!(gate.begin(macro_kind(script).unwrap()));
            for kind in [Kind::Load, Kind::Purge, Kind::Resume, Kind::Unload] {
                assert!(!gate.begin(kind));
            }
            assert!(!gate.finish(false, true), "timeout must retain the lock");
            assert!(!gate.begin(Kind::Load));
            assert!(gate.finish(true, false));
            assert!(gate.begin(Kind::Load));
        }
        assert_eq!(macro_kind("LOAD_MATERIAL"), None);
        assert_eq!(macro_kind("; UNLOAD_FILAMENT\nM104 S250"), None);
    }

    #[test]
    fn zmod_dialog_unload_commands_use_both_the_gate_and_ifs_status_guard() {
        for script in [
            "_IFS_REMOVE_CURRENT_PRUTOK",
            "IFS_REMOVE_CURRENT_PRUTOK TEMP=250",
            "IFS_REMOVE_PRUTOK PRUTOK=3",
            "_IFS_REMOVE_PRUTOK PRUTOK=3",
        ] {
            assert_eq!(macro_kind(script), Some(Kind::Unload));
            assert!(crate::ifs::is_motion(script));
        }
    }

    #[test]
    fn repeated_resume_is_blocked_through_timeout_and_until_live_confirmation() {
        let mut gate = Gate::default();
        assert!(gate.begin(Kind::Resume));
        assert!(!gate.begin(Kind::Resume));
        assert!(!gate.finish(false, true));
        assert!(!gate.observe("paused"));
        assert!(!gate.begin(Kind::Resume));
        assert!(gate.observe("printing"));
        assert!(gate.begin(Kind::Resume));
        assert!(!gate.finish(true, false));
        assert!(gate.observe("printing"));
        assert!(gate.begin(Kind::Resume));
        assert!(
            gate.finish(false, false),
            "a rejected request can be retried"
        );
    }
}
