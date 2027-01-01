//! Hears a running simulation: footsteps, hits, wind and rain, for whoever listens.

use crate::*;
use eng_env::{Climate, Environment};
use eng_physics::{CharacterId, PhysicsApi, World};
use eng_sim::{Change, Frame, Name, Scenario, Sim, SimApi, Since};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// From the ground up to the ears and the eyes, as a share of someone's height.
pub const EARS: f64 = 0.94;
/// How wide a head is in the wind, metres.
const HEAD: f64 = 0.2;
/// Ground further below a listener than this doesn't slow the wind, metres.
const DEEP: f64 = 1000.0;

/// What a scene sounds like, as its files say.
#[derive(Clone, Debug)]
pub struct Sounds {
    pub bank: Bank,
    /// The material of each of the scenario's objects. Those left out get the bank's ordinary sound.
    pub surfaces: BTreeMap<String, String>,
    /// Without it the air is still.
    pub weather: Option<Climate>,
}

impl Sounds {
    /// Reads the `*.sounds.ron` of a folder and, if there are any, its `*.surfaces.ron` and `*.weather.ron`.
    pub fn load(folder: &Path) -> Result<Self, AudioError> {
        let problem = |path: &Path, e: &dyn std::fmt::Display| AudioError::Invalid(format!("{}: {e}", path.display()));
        let mut files = Vec::new();
        for entry in std::fs::read_dir(folder).map_err(|e| problem(folder, &e))? {
            files.push(entry.map_err(|e| problem(folder, &e))?.path());
        }
        let find = |end: &str| -> Result<Option<&PathBuf>, AudioError> {
            let mut found = files.iter().filter(|file| file.to_string_lossy().ends_with(end));
            match (found.next(), found.next()) {
                (file, None) => Ok(file),
                _ => Err(problem(folder, &format!("there are several files called *{end}"))),
            }
        };
        let read = |path: &PathBuf| std::fs::read_to_string(path).map_err(|e| problem(path, &e));
        let bank = find(".sounds.ron")?.ok_or_else(|| problem(folder, &"there is no *.sounds.ron"))?;
        let surfaces = match find(".surfaces.ron")? {
            Some(path) => ron::from_str(&read(path)?).map_err(|e| problem(path, &e))?,
            None => BTreeMap::new(),
        };
        let weather = match find(".weather.ron")? {
            Some(path) => Some(Climate::from_ron(&read(path)?).map_err(|e| problem(path, &e))?),
            None => None,
        };
        Ok(Self { bank: Bank::load(bank)?, surfaces, weather })
    }
}

/// Who listens.
#[derive(Clone, Copy, Debug)]
pub enum Ears {
    /// They hear the wind less their own way through it. `rotation` is where they look.
    Person { who: CharacterId, rotation: DQuat },
    /// Such as a camera. Its own speed makes no wind.
    Place(Listener),
}

/// What [`Hearing::step`] has to know about a step. Sounds that last will need more, so make one with [`Now::of`].
pub struct Now<'a, P> {
    pub physics: &'a P,
    pub frame: &'a Frame,
    /// In the order of [`Frame::names`].
    pub bodies: &'a [BodyId],
    /// Those whose feet are heard.
    pub people: &'a [CharacterId],
    pub ears: Ears,
}

impl<'a> Now<'a, World> {
    pub fn of(sim: &'a Sim, ears: Ears) -> Self {
        Self { physics: sim.physics(), frame: sim.frame(), bodies: sim.bodies(), people: sim.characters(), ears }
    }
}

/// Plays what one listener hears of a simulation. It only listens and changes nothing.
pub struct Hearing {
    player: Player,
    foley: Foley,
    air: Option<Environment>,
    /// Those of the scenario.
    objects: BTreeSet<Name>,
    /// Of everything declared that hasn't gone.
    materials: BTreeMap<Name, String>,
    /// The bodies that `foley` was told about.
    bodies: BTreeMap<Name, BodyId>,
    /// The last frame it saw. `None` if it has to look at everything.
    read: Option<u64>,
}

impl Hearing {
    /// Without a sound card: see [`Player::record`].
    pub fn record(sounds: Sounds, scenario: &Scenario) -> Result<Self, AudioError> {
        Self::new(sounds, scenario, Player::record)
    }

    /// Through the sound card the system prefers.
    #[cfg(feature = "speakers")]
    pub fn speakers(sounds: Sounds, scenario: &Scenario) -> Result<Self, AudioError> {
        Self::new(sounds, scenario, Player::speakers)
    }

    fn new(
        sounds: Sounds,
        scenario: &Scenario,
        player: impl FnOnce(Bank) -> Result<Player, AudioError>,
    ) -> Result<Self, AudioError> {
        let Sounds { bank, surfaces, weather } = sounds;
        let foley = Foley::new(&bank);
        if let Some(wrong) = surfaces.keys().find(|name| !scenario.objects.iter().any(|o| o.name == **name)) {
            let silent = scenario.objects.iter().filter(|o| !surfaces.contains_key(&o.name));
            let left: Vec<_> = silent.map(|o| format!("`{}`", o.name)).collect();
            let message = format!("there is no object called `{wrong}`. Without a material: {}", left.join(", "));
            return Err(AudioError::Invalid(message));
        }
        surfaces.values().try_for_each(|material| foley.check(material))?;
        let air = weather.map(|climate| Environment::new(climate, scenario.seed)).transpose();
        let air = air.map_err(|e| AudioError::Invalid(e.to_string()))?;
        let materials = surfaces.into_iter().map(|(name, material)| (Name::made(&name), material)).collect();
        let objects = scenario.objects.iter().map(|object| Name::made(&object.name)).collect();
        Ok(Self { player: player(bank)?, foley, air, objects, materials, bodies: BTreeMap::new(), read: None })
    }

    pub fn player(&self) -> &Player {
        &self.player
    }

    /// Says what something is made of that came while the scene ran. Call it between the step in which it came and
    /// [`Self::step`]. It stays so until the thing is gone for good, also with another body, or until somebody says
    /// something else.
    ///
    /// Refuses the name of something made in the scenario that the scenario doesn't have. Only the simulation gives names
    /// to what is born in play, so one that isn't there has gone already, and nothing is kept about it.
    pub fn made_of(&mut self, name: Name, material: &str) -> Result<(), AudioError> {
        self.foley.check(material)?;
        if !name.is_born() && !self.objects.contains(&name) {
            return Err(AudioError::Invalid(format!("the scenario has no object with the name {name}")));
        }
        self.materials.insert(name, material.into());
        self.read = None;
        Ok(())
    }

    /// How much it keeps about things and people. It doesn't grow by what came and went.
    pub fn remembers(&self) -> usize {
        self.materials.len() + self.bodies.len() + self.foley.remembers()
    }

    /// The only place that asks what a thing is made of. One day the thing itself says it: see "Rules that keep likely
    /// later games possible" in `docs/LATER.md`.
    fn material(&self, name: Name) -> Option<&str> {
        self.materials.get(&name).map(String::as_str)
    }

    /// Call after every step of the simulation. Returns the hits and footsteps of that step.
    pub fn step<P: PhysicsApi>(&mut self, now: &Now<'_, P>) -> Result<Vec<Event>, AudioError> {
        let world = now.physics;
        let (listener, ground, velocity) = match now.ears {
            Ears::Person { who, rotation } => {
                let me = world.character(who).map_err(|e| AudioError::Invalid(format!("nobody listens: {e}")))?;
                let position = me.position + DVec3::Y * EARS * me.height;
                (Listener { position, rotation }, me.position.y, me.velocity)
            }
            Ears::Place(listener) => {
                let from = listener.position;
                let below = if from.is_finite() { world.cast_ray(from, from - DVec3::Y * DEEP, &[]) } else { None };
                (listener, below.map_or(0.0, |hit| hit.point.y), DVec3::ZERO)
            }
        };
        let left = self.follow(now)?;
        let events = self.foley.listen(world, now.people, now.frame.step);
        // Not before: what broke in this step is still heard as what it was.
        left.into_iter().for_each(|body| self.foley.forget(body));
        let (wind, rain_mm_h) = self.air.as_ref().map_or((DVec3::ZERO, 0.0), |air| {
            let moment = air.at(now.frame.time);
            let rain = moment.weather(listener.position, ground).rain_mm_h;
            (moment.wind(listener.position, ground, HEAD), rain)
        });
        let weather = Weather { wind: (wind - velocity).length(), rain_mm_h };
        self.player.step(&listener, &events, &weather, &Physical { world, ignore: &[] })?;
        Ok(events)
    }

    /// Tells `foley` about new bodies. Returns those that are no longer there.
    fn follow<P>(&mut self, now: &Now<'_, P>) -> Result<Vec<BodyId>, AudioError> {
        match now.frame.since(self.read.replace(now.frame.step)) {
            Since::Changes(changes) => {
                let mut ours = false;
                for change in changes {
                    let name = match change {
                        Change::Came(born) | Change::Changed(born) => born.name,
                        Change::Went(name) | Change::Away(name) | Change::Back(name) => *name,
                    };
                    ours |= self.materials.contains_key(&name);
                    if matches!(change, Change::Went(_)) {
                        self.materials.remove(&name);
                    }
                }
                if !ours {
                    return Ok(Vec::new());
                }
            }
            Since::All { there, gone, .. } => self.materials.retain(|name, _| {
                if name.is_born() { there.iter().any(|born| born.name == *name) } else { !gone.contains(name) }
            }),
        }
        let mut before = std::mem::take(&mut self.bodies);
        for (name, body) in now.frame.names.iter().zip(now.bodies) {
            let Some(material) = self.material(*name).map(str::to_owned) else { continue };
            let known = before.get(name) == Some(body);
            if known {
                before.remove(name);
            }
            // Somebody may have said something else about it since.
            if !known || self.foley.material(*body) != material {
                self.foley.made_of(*body, &material)?;
            }
            self.bodies.insert(*name, *body);
        }
        Ok(before.into_values().collect())
    }
}
