//! Print the GGUF header and quant histogram for each supplied file.

use anyhow::Result;
use llmnpu_gguf::{format_report, read_gguf};
use std::{env, path::PathBuf};

fn main() -> Result<()> {
    for argument in env::args_os().skip(1) {
        let path = PathBuf::from(argument);
        let gguf = read_gguf(&path, true)?;
        print!("{}", format_report(&path, &gguf));
    }
    Ok(())
}
