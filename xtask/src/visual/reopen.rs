use super::{picture, shot::shoot};
use crate::Outcome;
use std::path::{Path, PathBuf};

#[derive(clap::Args)]
pub struct Args {
    /// A `.snapshot.ron` file. To look around from there, give it to `view` instead
    snapshot: PathBuf,
}

pub fn run(args: Args) -> Outcome {
    let text = args.snapshot.to_string_lossy().into_owned();
    let name = text.strip_suffix(".snapshot.ron").ok_or("expected a file that ends in .snapshot.ron")?;
    let out = Path::new("out/reopen");
    shoot(&args.snapshot, out, &[])?;
    let was = picture::open(Path::new(&format!("{name}.png")))?;
    let now = picture::open(&out.join("reopened.png"))?;
    let found = picture::difference(&was, &now)?;
    println!("{:.3}% of pixels differ, largest step {} of 255", found.changed * 100.0, found.largest);
    let matches = found.matches();
    let trio = [("snapshot".to_owned(), was), ("reopened".into(), now), ("changed pixels".into(), found.map)];
    picture::save(&picture::grid(&trio, 3, 960), &out.join("result.png"))?;
    if matches { Ok(()) } else { Err("the reopened view doesn't match. See out/reopen/result.png".into()) }
}
