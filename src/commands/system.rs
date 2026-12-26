//! What the box says about itself: who you are and what time it is.

use crate::args::Args;
use crate::clock;
use crate::shell::{Output, Session, line};

pub fn whoami(_session: &mut Session, _args: &Args<'_>) -> Output {
    line(crate::USER)
}

pub const fn exit(_session: &mut Session, _args: &Args<'_>) -> Output {
    Output::Exit
}

pub const fn clear(_session: &mut Session, _args: &Args<'_>) -> Output {
    Output::Clear
}

pub fn date(_session: &mut Session, _args: &Args<'_>) -> Output {
    line(clock::format_utc(clock::now_millis()))
}
