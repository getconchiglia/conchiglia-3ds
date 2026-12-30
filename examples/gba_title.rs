//! Makes the title of a GBA game on a computer, as the launcher does on the console:
//! `gba_title <template> <list of games> <game> <package>`.

use std::fs::{self, File};
use std::{env, error, io};

use conchiglia_3ds::gba_title::{Kit, PIECE, Plan, Reading, title_for};

fn main() -> Result<(), Box<dyn error::Error>> {
    let args: Vec<_> = env::args().skip(1).collect();
    let [template, games, game, package] = args.as_slice() else {
        return Err("gba_title <template> <list of games> <game> <package>".into());
    };
    let kit = Kit::new(fs::read(template)?, fs::read(games)?).ok_or("unknown template")?;
    let mut reading = Reading::new(File::open(game)?, title_for(game, 0))?;
    let prints = loop {
        if let Some(prints) = reading.step(&kit, PIECE)? {
            break prints;
        }
    };
    let plan = Plan::new(&kit, fs::metadata(game)?.len(), &prints);
    plan.write(
        File::open(game)?,
        io::BufWriter::new(File::create(package)?),
        |_| true,
    )?;
    println!("{:016X}, {} bytes of save", prints.title, prints.save.len());
    Ok(())
}
