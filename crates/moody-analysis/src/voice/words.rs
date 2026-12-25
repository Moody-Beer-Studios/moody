//! What a row of words asks for: the fixed list of commands, and the numbers in them.

/// A command that can be said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    Stop,
    Pause,
    /// "Again" and "redo": this try once more.
    Again,
    AnotherTake,
    Record,
    Play,
    NextTrack,
    PreviousTrack,
    /// "From 9 to 17": the bars from the first up to the second.
    Range(u32, u32),
    NoRange,
    GoBack,
    TakeItBack,
    /// Those that answer a result that waits.
    Listen,
    NextOne,
    KeepIt,
    DropIt,
}

const FIXED: &[(&[&str], Command)] = &[
    (&["stop"], Command::Stop),
    (&["pause"], Command::Pause),
    (&["again"], Command::Again),
    (&["redo"], Command::Again),
    (&["another", "take"], Command::AnotherTake),
    (&["record"], Command::Record),
    (&["play"], Command::Play),
    (&["next", "track"], Command::NextTrack),
    (&["previous", "track"], Command::PreviousTrack),
    (&["no", "range"], Command::NoRange),
    (&["go", "back"], Command::GoBack),
    (&["take", "it", "back"], Command::TakeItBack),
    (&["undo"], Command::TakeItBack),
    (&["listen"], Command::Listen),
    (&["next", "one"], Command::NextOne),
    (&["keep", "it"], Command::KeepIt),
    (&["drop", "it"], Command::DropIt),
];

impl Command {
    /// The command as it is said.
    pub fn said(self) -> String {
        if let Command::Range(from, to) = self {
            return format!("from {from} to {to}");
        }
        FIXED.iter().find(|(_, c)| *c == self).map(|(words, _)| words.join(" ")).unwrap_or_default()
    }

    /// What `words` ask for, when they are a command and nothing more. "Moody" before one
    /// is taken off by whoever asks.
    pub fn of(words: &[&str]) -> Option<Command> {
        FIXED.iter().find(|(said, _)| *said == words).map(|(_, c)| *c).or_else(|| range(words))
    }

    /// Whether `words` could still become a longer command than they are: "take" waits for
    /// "it back", "from nine to twenty" for "three".
    pub fn may_go_on(words: &[&str]) -> bool {
        FIXED.iter().any(|(said, _)| said.len() > words.len() && said.starts_with(words)) || words.iter().all(|w| in_range(w))
    }
}

const OPENS: [&str; 4] = ["from", "range", "bar", "bars"];
const ONES: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

fn in_range(word: &str) -> bool {
    OPENS.contains(&word) || ["to", "hundred", "and"].contains(&word) || ONES.contains(&word) || TENS.contains(&word)
}

/// "From nine to seventeen", "range nine to seventeen", "from bar nine to bar seventeen"; also
/// where the short words were not heard: "nine to seventeen", "from nine, bar seventeen".
fn range(words: &[&str]) -> Option<Command> {
    let opened = words.iter().take_while(|w| OPENS.contains(w)).count();
    let stray = usize::from(opened > 0 && words.get(opened) == Some(&"to"));
    let words = &words[opened + stray..];
    let parting: &[&str] = if opened > 0 { &["to", "two", "bar", "bars"] } else { &["to", "two"] };
    // "To" and "two" sound the same: whichever was heard, one of them parts the numbers.
    let parts = (1..words.len()).filter(|n| parting.contains(&words[*n]));
    let mut found = parts.filter_map(|n| {
        let after = &words[n + 1..];
        let bar = after.iter().take_while(|w| ["bar", "bars"].contains(w)).count();
        let (from, to) = (number(&words[..n])?, number(&after[bar..])?);
        (from >= 1 && to > from).then_some(Command::Range(from, to))
    });
    found.next()
}

/// "Seventeen", "forty two", "one hundred and twenty three".
fn number(words: &[&str]) -> Option<u32> {
    let ones = |w: &str| ONES.iter().position(|o| *o == w).map(|n| n as u32);
    if let Some(at) = words.iter().position(|w| *w == "hundred") {
        let hundreds = match &words[..at] {
            [] => 1,
            [w] => ones(w).filter(|n| (1..10).contains(n))?,
            _ => return None,
        };
        let rest = &words[at + 1..];
        let rest = if rest.first() == Some(&"and") { &rest[1..] } else { rest };
        return if rest.is_empty() {
            (words.last() == Some(&"hundred")).then_some(hundreds * 100)
        } else {
            number(rest).filter(|n| *n < 100).map(|n| hundreds * 100 + n)
        };
    }
    let tens = |w: &str| TENS.iter().position(|t| *t == w).map(|n| 20 + 10 * n as u32);
    match words {
        [w] => ones(w).or_else(|| tens(w)),
        [t, o] => Some(tens(t)? + ones(o).filter(|n| (1..10).contains(n))?),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn of(said: &str) -> Option<Command> {
        Command::of(&said.split(' ').collect::<Vec<_>>())
    }

    #[test]
    fn bars_are_heard_as_they_are_said_whether_to_or_two() {
        for (said, from, to) in [
            ("from nine to seventeen", 9, 17),
            ("range nine to seventeen", 9, 17),
            ("from bar two to four", 2, 4),
            ("from two two four", 2, 4),
            ("range from bar thirty two to bar forty", 32, 40),
            ("bars one hundred and twenty three to two hundred", 123, 200),
            ("from ninety nine to one hundred one", 99, 101),
            ("from twenty two to twenty four", 22, 24),
            ("nine to seventeen", 9, 17),
            ("from nine bar seventeen", 9, 17),
            ("range to two to four", 2, 4),
        ] {
            assert_eq!(of(said), Some(Command::Range(from, to)), "{said}");
        }
        for said in
            ["nine seventeen", "from seventeen to nine", "from nine", "from nine to", "from to nine", "from nine to one and"]
        {
            assert_eq!(of(said), None, "{said}");
        }
    }

    #[test]
    fn only_a_whole_command_counts_and_a_longer_one_is_waited_for() {
        assert_eq!(of("take it back"), Some(Command::TakeItBack));
        assert_eq!(of("another"), None);
        assert_eq!(of("stop it"), None);
        let goes_on = |said: &str| Command::may_go_on(&said.split(' ').collect::<Vec<_>>());
        assert!(goes_on("take") && goes_on("next") && goes_on("from nine to twenty") && goes_on("nine"));
        assert!(!goes_on("stop") && !goes_on("again") && !goes_on("next track"));
        for (_, command) in FIXED {
            assert_eq!(of(&command.said()), Some(*command));
        }
    }
}
