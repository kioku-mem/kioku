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
/// Where the platform keeps the settings that are managed for a machine on Linux.
pub(super) const MANAGED_SETTINGS_LINUX: &str = "/etc/claude-code/managed-settings.json";
/// Where the platform keeps the settings that are managed for a machine on macOS.
pub(super) const MANAGED_SETTINGS_MACOS: &str =
    "/Library/Application Support/ClaudeCode/managed-settings.json";
/// Where the platform keeps the settings that are managed for a machine on Windows.
pub(super) const MANAGED_SETTINGS_WINDOWS: &str =
    r"C:\Program Files\ClaudeCode\managed-settings.json";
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
/// The messages of the person counted since the last write of the caller that make the watch speak with no phrase at all.
pub(super) const WATCH_EVERY: usize = 15;
/// The messages counted after a line of the watch below which the watch rests and says nothing.
pub(super) const WATCH_REST: usize = 15;
/// The event of the moment that runs when the person writes: the only one in which the watch speaks.
pub(super) const PROMPT_EVENT: &str = "UserPromptSubmit";
/// The most messages of the owner that the watch counts looking back.
pub(super) const WATCH_REACH: usize = 40;
/// The most bytes of a line of the record that the watch reads: a longer line is skipped, so that the look back stays
/// inside the deadline of the moment on a record with huge lines.
pub(super) const WATCH_LINE: usize = 2_097_152;
/// The most quotes that a line of the watch carries.
pub(super) const WATCH_QUOTES: usize = 2;
/// The most letters of a quote.
pub(super) const QUOTE_LETTERS: usize = 100;
/// The most letters that a quote begins before the phrase that matched.
pub(super) const QUOTE_BEFORE: usize = 30;
/// The letters of a message that are looked at for a phrase.
pub(super) const MESSAGE_LETTERS: usize = 1_500;
/// The most bytes of the file of phrases.
pub(super) const PHRASES_BYTES: u64 = 65_536;
/// The most letters of a phrase.
pub(super) const PHRASE_LETTERS: usize = 80;
/// The most phrases that are read.
pub(super) const PHRASES_MAX: usize = 200;
/// The folder of the files of phrases, inside the folder `.kioku` of the house.
pub(super) const PHRASES_DIR: &str = "watch";
/// The file with the phrases that sound like a correction.
pub(super) const CORRECTIONS: &str = "corrections";
/// The file with the phrases that sound like a decision, which only the watch of Antigravity reads.
pub(super) const DECISIONS: &str = "decisions";
/// The messages that count, newer than the last line of the watch of Antigravity, that make it speak again.
pub(super) const AGY_EVERY: usize = 2;
/// A message of fewer words than this does not count, unless it holds a phrase.
pub(super) const AGY_WORDS: usize = 8;
/// A message with a question mark and fewer words than this does not count either, unless it holds a phrase.
pub(super) const AGY_QUESTION: usize = 20;
/// The kinds of step of the record of Antigravity that the watch reads: a message of the owner and what a hook injected.
pub(super) const AGY_INPUT: &str = "USER_INPUT";
pub(super) const AGY_SYSTEM: &str = "SYSTEM_MESSAGE";
/// The events of the platform whose lines in the record are lines of the watch.
pub(super) const WATCH_EVENTS: [&str; 2] = ["UserPromptSubmit", "PostToolBatch"];
/// The kind of attachment that a message queued in the middle of a turn is.
pub(super) const QUEUED_KIND: &str = "queued_command";
/// The kind of attachment that a line of a hook is.
pub(super) const HOOK_KIND: &str = "hook_additional_context";
/// How the tag of a block of pasted text begins.
pub(super) const PASTED_OPEN: &str = "<pasted_content";
/// How the tag that closes a block of pasted text begins.
pub(super) const PASTED_CLOSE: &str = "</pasted_content";
