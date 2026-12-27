use std::fmt;

#[derive(Debug)]
pub enum Fault {
    Platform,
    NoSteam,
    Busy,
    Denied,
    Io(String),
    Line,
    Token(&'static str),
    Missing,
    Net,
    Store,
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::Platform => write!(f, "This needs the Windows app."),
            Fault::NoSteam => write!(
                f,
                "Steam wasn't found. Install the Steam client and try again."
            ),
            Fault::Busy => write!(f, "Already working on it. Give it a moment."),
            Fault::Denied => write!(
                f,
                "Windows denied access. Restart NFA Loader as administrator."
            ),
            Fault::Io(what) => write!(
                f,
                "Couldn't {what}. Check that Steam is closed and try again."
            ),
            Fault::Line => write!(f, "Paste the account as username----token."),
            Fault::Token(why) => write!(f, "{why}"),
            Fault::Missing => write!(f, "That account is no longer in the list."),
            Fault::Net => write!(
                f,
                "Can't reach Steam right now. Check your connection and try again."
            ),
            Fault::Store => write!(f, "Couldn't save the list. Check disk space and try again."),
        }
    }
}

impl From<Fault> for String {
    fn from(fault: Fault) -> Self {
        fault.to_string()
    }
}

pub type Outcome<T> = Result<T, Fault>;
