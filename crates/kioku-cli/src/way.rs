//! The way forward at the end of the line of a house that does not answer. The text is fixed: nothing the caller typed
//! is repeated in it.

/// The last part of the line of a house that does not answer: where to look and whom to tell.
pub(crate) const UNREACHABLE: &str = "look at KIOKU_HOME, which has to name the folder of the house; if it does and this stays, tell the owner of the house";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_way_of_a_house_that_does_not_answer_says_where_to_look_and_whom_to_tell() {
        assert!(!UNREACHABLE.contains(" | "));
        assert!(!UNREACHABLE.contains('\n'));
        assert!(UNREACHABLE.contains("KIOKU_HOME"));
        assert!(UNREACHABLE.contains("owner"));
        assert!(UNREACHABLE.is_ascii());
    }
}
