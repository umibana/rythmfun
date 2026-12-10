#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Choice { #[default] Cancel, Retry, Open, Force }
impl Choice {
    pub fn step(self, forward: bool, checking: bool, compatible: bool, recovery_pending: bool) -> Self {
        if checking { return Self::Cancel; }
        let options: &[Self] = if !compatible { &[Self::Cancel, Self::Retry] }
            else if recovery_pending { &[Self::Cancel, Self::Retry, Self::Force] }
            else { &[Self::Cancel, Self::Retry, Self::Open] };
        let index = options.iter().position(|c| *c == self).unwrap_or(0);
        options[if forward { (index + 1) % options.len() } else { (index + options.len() - 1) % options.len() }]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_starts_on_cancel_and_controller_can_reach_retry_then_open() {
        let choice = Choice::default();
        assert_eq!(choice, Choice::Cancel);
        assert_eq!(choice.step(true, false, true, false), Choice::Retry);
        assert_eq!(Choice::Retry.step(true, false, true, false), Choice::Open);
        assert_eq!(Choice::Open.step(false, false, true, false), Choice::Retry);
    }
    #[test]
    fn unsupported_mode_allows_retry_but_never_open_and_busy_keeps_cancel() {
        assert_eq!(Choice::Retry.step(true, false, false, false), Choice::Cancel);
        assert_eq!(Choice::Cancel.step(true, true, true, false), Choice::Cancel);
        assert_eq!(Choice::Cancel.step(false, false, false, false), Choice::Retry);
    }
    #[test]
    fn pending_recovery_offers_force_and_open_with_controller_and_keyboard() {
        assert_eq!(Choice::Retry.step(true, false, true, true), Choice::Force);
        assert_eq!(Choice::Force.step(true, false, true, true), Choice::Cancel);
        assert_eq!(Choice::Cancel.step(false, false, true, true), Choice::Force);
        assert_eq!(Choice::Force.step(false, false, true, true), Choice::Retry);
    }
    #[test]
    fn force_cannot_bypass_an_unsupported_mode_or_pending_check() {
        assert_eq!(Choice::Retry.step(true, false, false, true), Choice::Cancel);
        assert_eq!(Choice::Cancel.step(false, true, true, true), Choice::Cancel);
    }
}
