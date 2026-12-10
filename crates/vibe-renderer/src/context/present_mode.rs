//! The choice of the present mode of a window's surface from `WindowConfig::vsync`
//! (REQ-RND-034).

use wgpu::PresentMode;

/// The present mode for a surface, and a line for the log when the wish could not be met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PresentChoice {
    /// The mode to configure the surface with.
    pub mode: PresentMode,
    /// Set when vertical sync was turned off but the surface can only wait for it.
    pub warning: Option<String>,
}

/// Chooses the present mode from `vsync` and the modes that the surface offers.
///
/// With vertical sync, `Fifo`, which every surface offers. Without it, `Immediate` if the
/// surface offers it, else `Mailbox`, else `Fifo` with a warning that names the offered modes.
pub(crate) fn choose_present_mode(vsync: bool, offered: &[PresentMode]) -> PresentChoice {
    if vsync {
        return PresentChoice {
            mode: PresentMode::Fifo,
            warning: None,
        };
    }
    let unsynced = [PresentMode::Immediate, PresentMode::Mailbox]
        .into_iter()
        .find(|mode| offered.contains(mode));
    match unsynced {
        Some(mode) => PresentChoice {
            mode,
            warning: None,
        },
        None => PresentChoice {
            mode: PresentMode::Fifo,
            warning: Some(format!(
                "Vertical sync is off, but the surface offers only the present modes \
                 {offered:?}; frames wait for the display (Fifo)"
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [PresentMode; 4] = [
        PresentMode::Fifo,
        PresentMode::FifoRelaxed,
        PresentMode::Immediate,
        PresentMode::Mailbox,
    ];

    #[test]
    fn req_rnd_034_vsync_on_uses_fifo() {
        for offered in [&ALL[..], &[PresentMode::Fifo][..]] {
            let choice = choose_present_mode(true, offered);
            assert_eq!(choice.mode, PresentMode::Fifo);
            assert_eq!(choice.warning, None);
        }
    }

    #[test]
    fn req_rnd_034_vsync_off_uses_immediate_when_offered() {
        let choice = choose_present_mode(false, &ALL);
        assert_eq!(choice.mode, PresentMode::Immediate);
        assert_eq!(choice.warning, None);
    }

    #[test]
    fn req_rnd_034_vsync_off_uses_mailbox_without_immediate() {
        let offered = [PresentMode::Fifo, PresentMode::Mailbox];
        let choice = choose_present_mode(false, &offered);
        assert_eq!(choice.mode, PresentMode::Mailbox);
        assert_eq!(choice.warning, None);
    }

    #[test]
    fn req_rnd_034_vsync_off_falls_back_to_fifo_with_a_warning() {
        let offered = [PresentMode::Fifo, PresentMode::FifoRelaxed];
        let choice = choose_present_mode(false, &offered);
        assert_eq!(choice.mode, PresentMode::Fifo);
        let warning = choice
            .warning
            .expect("a warning when no unsynced mode is offered");
        assert!(warning.contains("Fifo") && warning.contains("FifoRelaxed"));
    }
}
