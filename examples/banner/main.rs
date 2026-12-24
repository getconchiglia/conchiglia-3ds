//! Makes the banner of the HOME menu: a shell that trembles and opens. `assets/banner.sh` runs this, before and after the converter.

mod pack;
mod shell;

use std::path::Path;
use std::{env, fs, io};

fn main() -> io::Result<()> {
    let arguments: Vec<_> = env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["model", folder] => shell::write(Path::new(folder)),
        ["pack", cgfx, banner] => fs::write(banner, pack::banner(&fs::read(cgfx)?)),
        _ => Err(io::Error::other("model <folder> | pack <cgfx> <banner>")),
    }
}
