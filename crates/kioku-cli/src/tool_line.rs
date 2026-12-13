//! One line of a command, as a hint prints it, split into its words as a shell splits it, with nothing expanded. The
//! server reads the generic tool with it, and the hooks read a call to that tool the same way.

/// The cause of a line whose quote does not close.
fn open(quote: char) -> String {
    format!("the line has a {quote} quote that does not close")
}

/// The words of a line: blanks split, single quotes keep every letter up to the next single quote, double quotes group,
/// and a backslash outside single quotes keeps the next letter as it is (a backslash that ends the line is kept). No
/// variable, home folder, pattern or command inside the line is expanded. A first word `kioku` is left out.
///
/// # Errors
///
/// The cause, in one line, when a quote does not close.
pub fn split(line: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut letters = line.chars();
    while let Some(letter) = letters.next() {
        if letter.is_whitespace() {
            words.extend(word.take());
            continue;
        }
        let current = word.get_or_insert_with(String::new);
        match letter {
            '\'' => loop {
                match letters.next() {
                    Some('\'') => break,
                    Some(inside) => current.push(inside),
                    None => return Err(open('\'')),
                }
            },
            '"' => loop {
                match letters.next() {
                    Some('"') => break,
                    Some('\\') => current.push(letters.next().ok_or_else(|| open('"'))?),
                    Some(inside) => current.push(inside),
                    None => return Err(open('"')),
                }
            },
            '\\' => current.push(letters.next().unwrap_or('\\')),
            other => current.push(other),
        }
    }
    words.extend(word);
    let skip = usize::from(words.first().is_some_and(|first| first == "kioku"));
    Ok(words.into_iter().skip(skip).collect())
}
