//! Command-line options that the programs in `bin/` share.

use crate::{
    cinema::{Cinema, DrawnShare, LastSteps, OverheadLight},
    indoors::IndoorLight,
    look::Quality,
    saving::Saving,
    water::Newer,
};
use clap::{Args, ValueEnum};
use eng_sim::{Light, Scenario};
use std::path::{Path, PathBuf};

#[derive(Args, Clone, Debug)]
pub struct SceneOptions {
    pub scenario: PathBuf,
    /// Use made-up motion instead of the real simulation.
    #[arg(long)]
    pub fake: bool,
    /// Draw a collision shape where a model file is missing, instead of failing. `--fake` does this too.
    #[arg(long)]
    pub stand_ins: bool,
    /// Draw models made of pieces without these: `stone/57`, or `wall:stone/57` for the object `wall` alone.
    #[arg(long, value_delimiter = ',')]
    pub without: Vec<String>,
    #[arg(long, value_enum, default_value_t)]
    pub quality: Quality,
    /// Instead of the scenario's own light.
    #[arg(long, value_parser = light)]
    pub light: Option<Light>,
    /// A `*.look.ron`, instead of the scenario's own look.
    #[arg(long)]
    pub look: Option<PathBuf>,
    /// How wet everything is, from 0 (dry) to 1 (streaming).
    #[arg(long, default_value_t = 0.0)]
    pub wet: f32,
    /// How hard it rains, from 0 (dry) through 0.2 (a light drizzle) to 1 (a heavy storm).
    #[arg(long, default_value_t = 0.0)]
    pub rain: f32,
    /// Mirror ships in the water.
    #[arg(long)]
    pub mirror: bool,
    /// The loose water leaves wood and iron as dry as they were. To compare.
    #[arg(long)]
    pub loose_wets_nothing: bool,
    /// The loose water is drawn as before these were added. To compare.
    #[arg(long, value_enum, value_delimiter = ',')]
    pub loose_without: Vec<Newer>,
    /// Draw the scene this much smaller, 0.4 to 1 of the width and height, and build the full picture out of several.
    /// Two thirds in a window for people and with `--pace`, otherwise 1.
    #[arg(long, value_parser = share)]
    pub share: Option<f32>,
    /// Follow a ray to the open sea for each pixel instead of drawing a mesh. Slow, for comparing.
    #[arg(long)]
    pub sea_rays: bool,
    /// Where there is a shore, draw the sea on the coarse mesh, as it used to be. Slower, for comparing
    #[arg(long)]
    pub coarse_shore: bool,
    /// Draw the sea with those rays in the first ten pictures, as it used to be. Only eng-view has it, to compare
    #[arg(long)]
    pub rays_first: bool,
    /// Let every pixel search a list of skies for the light around it, as Bevy usually does, to measure what that costs
    #[arg(long)]
    pub many_skies: bool,
    /// Sort lamps on the main processor. The graphics card then has fewer passes in every picture
    #[arg(long)]
    pub no_card_clusters: bool,
    /// What a sky without a sun does with the light from straight above
    #[arg(long, value_enum, default_value_t)]
    pub overhead: OverheadLight,
    /// Whether rooms are lit by what comes in, to compare
    #[arg(long, value_enum, default_value_t)]
    pub indoor_light: IndoorLight,
    /// How many steps over the whole picture come after building it up, to compare
    #[arg(long, value_enum, default_value_t)]
    pub last_steps: LastSteps,
    /// Ways to draw faster that may be seen, to compare
    #[arg(long, value_enum, value_delimiter = ',')]
    pub saving: Vec<Saving>,
}

impl SceneOptions {
    pub fn allow_stand_ins(&self) -> bool {
        self.stand_ins || self.fake
    }
}

/// The look that was asked for, or else the one of the scenario loaded from `path`. Usually there is none.
pub(crate) fn cinema(
    asked: Option<&Path>,
    path: &Path,
    scenario: &Scenario,
    light: Light,
) -> Result<Option<Cinema>, String> {
    let own = scenario.look.as_ref().map(|look| Scenario::beside(path, look));
    asked.map(Path::to_owned).or(own).map(|look| Cinema::load(&look, light)).transpose()
}

fn share(text: &str) -> Result<f32, String> {
    let share: f32 = text.parse().map_err(|_| "expected a number")?;
    let fine = (DrawnShare::LEAST..=1.0).contains(&share);
    fine.then_some(share).ok_or_else(|| format!("expected {} to 1", DrawnShare::LEAST))
}

impl ValueEnum for Quality {
    fn value_variants<'a>() -> &'a [Self] {
        &[Self::Low, Self::Medium]
    }
    fn to_possible_value(&self) -> Option<clap::builder::PossibleValue> {
        Some(match self {
            Self::Low => "low".into(),
            Self::Medium => "medium".into(),
        })
    }
}

fn light(name: &str) -> Result<Light, String> {
    Ok(match name {
        "noon" => Light::Noon,
        "morning" => Light::Morning,
        "sunset" => Light::Sunset,
        "overcast" => Light::Overcast,
        "night" => Light::Night,
        _ => return Err("expected noon, morning, sunset, overcast or night".into()),
    })
}
