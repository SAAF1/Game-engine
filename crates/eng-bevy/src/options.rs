//! Command-line options that the programs in `bin/` share.

use crate::look::Quality;
use clap::{Args, ValueEnum};
use eng_sim::Light;
use std::path::PathBuf;

#[derive(Args, Clone, Debug)]
pub struct SceneOptions {
    pub scenario: PathBuf,
    /// Use made-up motion instead of the real simulation.
    #[arg(long)]
    pub fake: bool,
    /// Draw a collision shape where a model file is missing, instead of failing. `--fake` does this too.
    #[arg(long)]
    pub stand_ins: bool,
    #[arg(long, value_enum, default_value_t)]
    pub quality: Quality,
    /// Instead of the scenario's own light.
    #[arg(long, value_parser = light)]
    pub light: Option<Light>,
    /// How wet everything is, from 0 (dry) to 1 (streaming).
    #[arg(long, default_value_t = 0.0)]
    pub wet: f32,
    /// Mirror ships in the water.
    #[arg(long)]
    pub mirror: bool,
}

impl SceneOptions {
    pub fn allow_stand_ins(&self) -> bool {
        self.stand_ins || self.fake
    }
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
        _ => return Err("expected noon, morning, sunset or overcast".into()),
    })
}
