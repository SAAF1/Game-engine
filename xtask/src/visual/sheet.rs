use super::picture;
use crate::Outcome;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// Pictures, and folders with pictures
    #[arg(required = true)]
    pictures: Vec<PathBuf>,
    #[arg(long, default_value = "out/sheet.png")]
    out: PathBuf,
    #[arg(long, default_value_t = 3)]
    columns: u32,
    /// The widest a picture may be
    #[arg(long, default_value_t = 640)]
    width: u32,
}

pub fn run(args: Args) -> Outcome {
    let mut files = Vec::new();
    for path in &args.pictures {
        if path.is_dir() { files.extend(picture::list(path)?) } else { files.push(path.clone()) }
    }
    if files.is_empty() {
        return Err("those folders contain no PNG files".into());
    }
    // The folder is part of the label, because `noon/deck.png` and `sunset/deck.png` are different.
    let label = |file: &PathBuf| {
        let folder = file.parent().and_then(|p| p.file_name()).unwrap_or_default().to_string_lossy();
        let name = file.file_stem().unwrap_or_default().to_string_lossy();
        if folder.is_empty() { name.into_owned() } else { format!("{folder}/{name}") }
    };
    let pictures: Vec<_> =
        files.iter().map(|file| Ok((label(file), picture::open(file)?))).collect::<Result<_, String>>()?;
    picture::save(&picture::grid(&pictures, args.columns, args.width.max(16)), &args.out)
}
