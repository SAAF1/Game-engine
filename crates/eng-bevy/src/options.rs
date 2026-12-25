//! Command-line options that the programs in `bin/` share.

use crate::look::Quality;
use clap::{Args, ValueEnum};
use eng_sim::Light;
use std::path::PathBuf;

#[derive(Args)]
pub struct SceneOptions {
    pub scenario: PathBuf,
    /// Use made-up motion instead of the real simulation, and collision shapes where a model file is missing.
    #[arg(long)]
    pub fake: bool,
    #[arg(long, value_enum, default_value_t)]
    pub quality: Quality,
    /// Instead of the scenario's own light.
    #[arg(long, value_parser = light)]
    pub light: Option<Light>,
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
