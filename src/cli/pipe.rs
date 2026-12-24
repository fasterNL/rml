//! Ending quietly when the reader of the output goes away, as with `rml … | head`.
//!
//! `println!` panics on a closed pipe. Restoring `SIGPIPE` instead would kill the
//! launcher while a game runs, so only that panic is turned into an exit.

use std::any::Any;

/// The status a shell gives a program ended by `SIGPIPE`.
const STATUS: i32 = 141;

fn is_broken_pipe(panic: &(dyn Any + Send)) -> bool {
    let codes: &[&str] = if cfg!(windows) {
        &["(os error 109)", "(os error 232)"]
    } else {
        &["(os error 32)"]
    };
    panic.downcast_ref::<String>().is_some_and(|message| {
        message.starts_with("failed printing to std") && codes.iter().any(|c| message.ends_with(c))
    })
}

pub fn guard(main: fn()) {
    let report = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !is_broken_pipe(info.payload()) {
            report(info);
        }
    }));
    // Unwinding, unlike an exit from the hook, removes temporary files
    if let Err(panic) = std::panic::catch_unwind(main) {
        if is_broken_pipe(panic.as_ref()) {
            std::process::exit(STATUS);
        }
        std::panic::resume_unwind(panic);
    }
}
