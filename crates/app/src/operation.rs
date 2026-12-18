//! Serialize filament handling and resume until the printer confirms completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Load,
    Unload,
    Purge,
    Resume,
}

impl Kind {
    pub fn tag(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::Unload => "unload",
            Self::Purge => "purge",
            Self::Resume => "resume",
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
            "LOAD_FILAMENT" => Some(Kind::Load),
            "UNLOAD_FILAMENT" => Some(Kind::Unload),
            "PURGE_FILAMENT" => Some(Kind::Purge),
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
