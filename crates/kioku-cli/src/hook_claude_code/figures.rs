//! Every figure of the contract of Claude Code that the warning of a full window uses, in one place. Where the platform
//! documentation does not confirm a figure the comment says `not confirmed by the platform documentation`.

/// The percent of the threshold at which the warning is given.
pub(super) const WARN_PERCENT: u128 = 90;
/// The whole that a percent is a part of.
pub(super) const PERCENT_WHOLE: u128 = 100;
/// The window of a model with the large window, in tokens.
pub(super) const WINDOW_LARGE: u64 = 1_000_000;
/// The window of a model with the small window, or of any model when the large window is turned off, in tokens. The
/// threshold of 167000 that it gives is not confirmed by the platform documentation.
pub(super) const WINDOW_SMALL: u64 = 200_000;
/// The least window that can be asked for, in tokens.
pub(super) const WINDOW_LEAST: u64 = 100_000;
/// The room that the platform keeps for the answer, in tokens. It is the lower of the largest output of the model and
/// this figure; the largest output is not known here. Not confirmed by the platform documentation.
pub(super) const OUTPUT_RESERVE: u64 = 20_000;
/// The margin that the platform keeps before the threshold, in tokens. Not confirmed by the platform documentation.
pub(super) const COMPACT_MARGIN: u64 = 13_000;
/// The most digits of the window that a gateway declares.
pub(super) const DECLARED_DIGITS: usize = 12;
/// The letters of an estimated text that make one token. Not confirmed by the platform documentation.
pub(super) const LETTERS_PER_TOKEN: u64 = 2;
/// The tokens added to anything estimated. Not confirmed by the platform documentation.
pub(super) const SLACK_TOKENS: u64 = 2_000;
/// The tokens that an image or a document is worth, whatever its size. Not confirmed by the platform documentation.
pub(super) const IMAGE_TOKENS: u64 = 2_000;
/// The most bytes that the input of the moments that warn may have: 32 MiB.
pub(super) const INPUT_CAP: usize = 33_554_432;
/// The seconds that the moments that warn may take when nothing says otherwise.
pub(super) const DEADLINE_SECONDS: u64 = 5;
/// The seconds that the platform waits for the hook of the moments that warn, as the hookup sets them.
pub(super) const HOOK_TIMEOUT_SECONDS: u64 = 10;
/// Where the platform keeps the settings that are managed for a machine.
pub(super) const MANAGED_SETTINGS: &str = "/etc/claude-code/managed-settings.json";
/// The kinds of attachment of a line of the record that reach the model.
pub(super) const ATTACHMENT_KINDS: [&str; 7] = [
    "hook_additional_context",
    "hook_success",
    "hook_blocking_error",
    "queued_command",
    "edited_text_file",
    "total_tokens_reminder",
    "silent_turn_reminder",
];
/// The fields of an attachment that are read.
pub(super) const ATTACHMENT_FIELDS: [&str; 5] = ["content", "text", "prompt", "snippet", "stdout"];
/// The counts of the usage of a message that add up to what the context holds.
pub(super) const USAGE_FIELDS: [&str; 4] = [
    "input_tokens",
    "cache_creation_input_tokens",
    "cache_read_input_tokens",
    "output_tokens",
];
