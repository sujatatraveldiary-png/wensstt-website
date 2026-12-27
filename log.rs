//! Console output, copied into a log file too once `to_file` is called, so errors can be read after the
//! window closes (like the Java bot's bot.log).

use std::fs::File;
use std::io::Write;
use std::sync::Mutex;

static FILE: Mutex<Option<File>> = Mutex::new(None);

/// Starts copying every line into `path` (the file is emptied first).
#[allow(dead_code)]
pub fn to_file(path: &str) -> std::io::Result<()> {
    *FILE.lock().unwrap() = Some(File::create(path)?);
    Ok(())
}

pub fn line(text: &str) {
    println!("{text}");
    if let Some(f) = FILE.lock().unwrap().as_mut() {
        let _ = writeln!(f, "{text}");
    }
}

pub fn error(text: &str) {
    eprintln!("{text}");
    if let Some(f) = FILE.lock().unwrap().as_mut() {
        let _ = writeln!(f, "{text}");
    }
}

/// `info!("...", args)`: one line to the console and the log file.
#[macro_export]
macro_rules! info {
    ($($t:tt)*) => { $crate::log::line(&format!($($t)*)) };
}

/// `warn!("...", args)`: one line to stderr and the log file.
#[macro_export]
macro_rules! warn {
    ($($t:tt)*) => { $crate::log::error(&format!($($t)*)) };
}
