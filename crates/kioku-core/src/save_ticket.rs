//! The ticket of a stop of the door of saving: a short code worked out from what is saved and from the memories that the stop
//! shows, so that saving anyway takes a value that only the stop prints. Nothing is kept between calls: the same draft and the
//! same memories give the same ticket, and any change of them gives another.

/// How many letters a ticket has.
pub const TICKET_LETTERS: usize = 10;

/// The start of the hash (FNV-1a, 64 bits).
const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// The prime of the hash (FNV-1a, 64 bits).
const PRIME: u64 = 0x0100_0000_01b3;
/// The bits of the hash that the ticket keeps: forty, ten letters of hexadecimal.
const KEPT: u64 = 0xff_ffff_ffff;

/// Whether a text has the shape of a ticket: ten digits or letters from `a` to `f`.
#[must_use]
pub fn ticket_shaped(text: &str) -> bool {
    text.len() == TICKET_LETTERS
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The ticket of the fields of a draft and the numbers of the memories shown: FNV-1a of 64 bits over each field and each
/// number, each one closed by a zero byte, and the last forty bits in hexadecimal.
pub(crate) fn ticket(fields: &[&str], shown: &[i64]) -> String {
    let mut hash = OFFSET;
    let mut eat = |bytes: &[u8]| {
        for byte in bytes.iter().chain(std::iter::once(&0)) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(PRIME);
        }
    };
    for field in fields {
        eat(field.as_bytes());
    }
    for number in shown {
        eat(number.to_string().as_bytes());
    }
    format!("{:010x}", hash & KEPT)
}
