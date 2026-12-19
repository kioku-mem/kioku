//! The simple commands of a line of the terminal, as far as the installer needs them to know which programs a hook command
//! starts. It is not a shell: it splits the line at `;`, `&&`, `||`, `|`, `&`, a line break, the parentheses and the braces of a
//! group, keeps what is in single or double quotes in one word and takes the quotes away. An `&` that is part of a redirection
//! (`>&2`, `2>&1`, `&>`) does not split. A line with a quote that is not closed is not understood.

/// Whether a word gives a variable its value: `NAME=value`, with a name of letters, digits and `_` that does not start with a
/// digit.
pub(crate) fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        name.chars()
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// The simple commands found so far, and the one and the word that are being read.
#[derive(Default)]
struct Split {
    all: Vec<Vec<String>>,
    words: Vec<String>,
    word: String,
    /// Whether a word is being read, even an empty one in quotes.
    open: bool,
}

impl Split {
    fn push(&mut self, c: char) {
        self.open = true;
        self.word.push(c);
    }

    fn end_word(&mut self) {
        if self.open {
            self.words.push(std::mem::take(&mut self.word));
            self.open = false;
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        if !self.words.is_empty() {
            self.all.push(std::mem::take(&mut self.words));
        }
    }

    /// Whether a brace opens or closes a group: it comes where a command starts and is a word by itself.
    fn is_group(&self, next: Option<&char>) -> bool {
        !self.open
            && self.words.is_empty()
            && next.is_none_or(|c| c.is_whitespace() || matches!(c, ';' | '&' | '|' | ')'))
    }
}

/// Reads the text in single quotes up to the quote that closes it, or `None` when none does.
fn single(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, split: &mut Split) -> Option<()> {
    split.open = true;
    loop {
        match chars.next()? {
            '\'' => return Some(()),
            other => split.word.push(other),
        }
    }
}

/// Reads the text in double quotes up to the quote that closes it, or `None` when none does. A backslash keeps the character
/// after it when it is one that the shell lets it keep.
fn double(chars: &mut std::iter::Peekable<std::str::Chars<'_>>, split: &mut Split) -> Option<()> {
    split.open = true;
    loop {
        match chars.next()? {
            '"' => return Some(()),
            '\\' => {
                let next = chars.next()?;
                if !matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                    split.word.push('\\');
                }
                split.word.push(next);
            }
            other => split.word.push(other),
        }
    }
}

/// The words of each simple command of `line`, without their quotes, or `None` when a quote is not closed.
pub(crate) fn simple_commands(line: &str) -> Option<Vec<Vec<String>>> {
    let mut split = Split::default();
    let mut chars = line.chars().peekable();
    let mut last = ' ';
    while let Some(c) = chars.next() {
        match c {
            '\'' => single(&mut chars, &mut split)?,
            '"' => double(&mut chars, &mut split)?,
            '\\' => {
                if let Some(next) = chars.next().filter(|next| *next != '\n') {
                    split.push(next);
                }
            }
            '&' if matches!(last, '>' | '<') || chars.peek() == Some(&'>') => split.push(c),
            ';' | '\n' | '(' | ')' | '|' | '&' => split.end_command(),
            '{' | '}' if split.is_group(chars.peek()) => split.end_command(),
            c if c.is_whitespace() => split.end_word(),
            c => split.push(c),
        }
        last = c;
    }
    split.end_command();
    Some(split.all)
}

/// The name of a program in any folder (splitting on `/` and `\`).
pub(crate) fn name(word: &str) -> &str {
    word.rsplit(['/', '\\']).next().unwrap_or(word)
}

/// Whether `word` names the Kioku executable (`kioku` or `kioku.exe`).
pub(crate) fn is_kioku(word: &str) -> bool {
    let base = name(word);
    base == "kioku" || base.eq_ignore_ascii_case("kioku.exe")
}

/// Unwraps a Windows `cmd.exe` leading `call` wrapper when it invokes Kioku (`call "C:/.../kioku.exe" hook ...`).
pub(crate) fn unwrap_kioku<'a>(program: &'a str, after: &'a [String]) -> (&'a str, &'a [String]) {
    if program.eq_ignore_ascii_case("call")
        && let Some((first, rest)) = after.split_first()
        && is_kioku(first)
    {
        return (first.as_str(), rest);
    }
    (program, after)
}

/// The parts of a simple command: the variables before the program, the program and the words after it. A command of only
/// variables has no program.
pub(crate) fn parts(words: &[String]) -> Option<(&[String], &str, &[String])> {
    let at = words.iter().take_while(|word| is_assignment(word)).count();
    let program = words.get(at)?;
    Some((
        words.get(..at)?,
        program,
        words.get(at.saturating_add(1)..)?,
    ))
}
