//! The VTs' run directories, `/run/vtium/ttyN/`, which only root may
//! write. The run directory of a VT holds the control socket and the state
//! file of the vtium that runs there, and the candidate configuration that
//! `sudo vtium-config apply` stages in `trial/` for a trial.

/// The folder that holds each VT's run directory, `/run/vtium/ttyN/`.
pub const RUN_DIR: &str = "/run/vtium";

/// Whether `tty` names a VT: `tty` and a number from 1 to 63, written with
/// no leading zero.
pub fn valid_tty(tty: &str) -> bool {
    tty.strip_prefix("tty")
        .filter(|n| !n.starts_with('0'))
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=63).contains(&n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_vt_s_name_names_a_vt() {
        assert!(valid_tty("tty3"));
        assert!(valid_tty("tty63"));
        for tty in [
            "tty0", "tty64", "tty03", "pts/1", "tty", "tty3/..", "../tty3",
        ] {
            assert!(!valid_tty(tty), "{tty}");
        }
    }
}
