//! The text files of a battle.

use eng_core::*;
use eng_sim::{Scenario, Smoke};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::path::{Path, PathBuf};

/// `*.battle.ron`. Paths are relative to it.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setup {
    /// Ships and people are taken from this one, its cameras and look too.
    pub scene: PathBuf,
    /// Beside the scene, instead of its own.
    pub sea: PathBuf,
    /// The scene's own without one. The look is named from the scene that is written.
    #[serde(default)]
    pub light: Option<eng_sim::Light>,
    #[serde(default)]
    pub look: Option<PathBuf>,
    pub seed: u64,
    pub ships: Vec<Placed>,
    pub rules: PathBuf,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    /// Of an object in the scene.
    pub name: String,
    pub side: usize,
    /// World x and z.
    pub place: (f64, f64),
    /// 0 is towards -Z, 90 towards +X.
    pub heading_deg: f64,
}

/// `*.rules.ron`. What each number means stands in `battles/ordinary.rules.ron`.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub ports: Vec<DVec3>,
    pub gun: Gun,
    pub range: f64,
    pub strength: u32,
    pub slowed: f64,
    pub gun_lost: f64,
    pub dust: Smoke,
    pub burning: Burning,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gun {
    pub mass: f64,
    pub radius: f64,
    pub speed: f64,
    pub reload: f64,
    pub gap: (f64, f64),
    pub error_deg: f64,
    pub turn_deg: f64,
    pub tilt_deg: f64,
    pub reach: f64,
    pub aim: (f64, f64),
    pub smoke: Smoke,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Burning {
    pub every: f64,
    pub at: DVec3,
    pub smoke: Smoke,
}

pub type Problem = Box<dyn std::error::Error + Send + Sync>;

pub fn read<T: DeserializeOwned>(path: &Path) -> Result<T, Problem> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let read = ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
        .from_str(&text)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(read)
}

/// Puts the ships of `setup` where they start, each with everybody who stands on her. The others go.
pub fn arrange(mut scene: Scenario, setup: &Setup) -> Result<Scenario, Problem> {
    let old: Vec<_> = scene.objects.iter().map(|o| (o.name.clone(), o.body.pose)).collect();
    let mut objects = Vec::new();
    // Where each old ship has gone.
    let mut moves = vec![None; old.len()];
    for ship in &setup.ships {
        let i = old.iter().position(|(name, _)| *name == ship.name);
        let i = i.ok_or_else(|| format!("the scene has no object called `{}`", ship.name))?;
        let mut object = scene.objects[i].clone();
        let rotation = DQuat::from_rotation_y(-ship.heading_deg.to_radians());
        let position = DVec3::new(ship.place.0, old[i].1.position.y, ship.place.1);
        let turn = rotation * old[i].1.rotation.inverse();
        object.body.pose = Pose { position, rotation };
        object.body.motion.linear = turn * object.body.motion.linear;
        moves[i] = Some((turn, position));
        objects.push(object);
    }
    let mut gone = Vec::new();
    let mut turns = std::collections::BTreeMap::new();
    scene.characters.retain_mut(|person| {
        let place = person.value.position;
        let far = |i: &usize| (old[*i].1.position - place).with_y(0.0).length();
        let on = (0..old.len()).min_by(|a, b| far(a).total_cmp(&far(b)));
        let Some((turn, to)) = on.and_then(|on| moves[on]) else {
            gone.push(person.name.clone());
            return false;
        };
        let from = old[on.unwrap_or(0)].1.position;
        person.value.position = to + turn * (place - from);
        turns.insert(person.name.clone(), turn);
        true
    });
    scene.objects = objects;
    scene.events.retain_mut(|event| {
        let eng_sim::Event::Walk { character, input, .. } = event else { return false };
        turns.get(character).map(|turn| input.walk = *turn * input.walk).is_some()
    });
    let kept: Vec<&str> = scene.objects.iter().map(|o| o.name.as_str()).collect();
    scene.cameras.retain(|camera| match &camera.follow {
        eng_sim::Follow::FollowPosition(name) | eng_sim::Follow::FollowPose(name) => kept.contains(&name.as_str()),
        eng_sim::Follow::World => false,
    });
    scene.shots.clear();
    scene.sea = Some(setup.sea.clone());
    scene.light = setup.light.unwrap_or(scene.light);
    scene.look = setup.look.clone().or(scene.look);
    Ok(scene)
}
