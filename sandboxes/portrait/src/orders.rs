//! What a sitting may be asked to do. The command line and `--live` use the same words.

use crate::light::Rig;
use clap::ValueEnum;
use eng_bevy::character::{CharacterDetail, CharacterLook};

/// How edges are smoothed.
#[derive(Clone, Copy, Debug, PartialEq, ValueEnum)]
pub enum Samples {
    /// As the game draws now: one sample, SMAA, ambient occlusion.
    Game,
    /// The same, with Bevy's TAA instead of SMAA: each frame is averaged with those before.
    Taa,
    /// Four samples a pixel, no ambient occlusion.
    Four,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Light(Rig),
    Views(Vec<String>),
    /// A clip and the second to show.
    Pose(String, f32),
    Shape(String, f32),
    Set(String, f32),
    /// Degrees his eyes look to his left and up.
    Look(f32, f32),
    Detail(CharacterDetail),
    Samples(Samples),
    /// Degrees he turns each frame, ending where he stands still: shows what smoothing does to movement.
    Spin(f32),
    /// Frames to time after each picture.
    Time(u32),
    /// Take the pictures. A name goes in front of their file names.
    Shoot(Option<String>),
    Quit,
}

/// Orders are separated by semicolons.
pub fn read(line: &str) -> Result<Vec<Order>, String> {
    let line = line.split('#').next().unwrap_or_default();
    line.split(';').map(str::trim).filter(|part| !part.is_empty()).map(order).collect()
}

fn order(text: &str) -> Result<Order, String> {
    let mut words = text.split_whitespace();
    let what = words.next().unwrap_or_default();
    let rest: Vec<&str> = words.collect();
    Ok(match (what, rest.as_slice()) {
        ("light", [name]) => Order::Light(Rig::from_str(name, true)?),
        ("views", [names]) => {
            let names: Vec<String> = names.split(',').map(str::to_owned).collect();
            if let Some(bad) = names.iter().find(|name| crate::view(name).is_none()) {
                return Err(format!("there is no camera called `{bad}`"));
            }
            Order::Views(names)
        }
        ("pose", [clip, at]) => Order::Pose((*clip).into(), number(at)?),
        ("shape", [pair]) => {
            let (name, value) = pair_of(pair)?;
            Order::Shape(name, value)
        }
        ("look", [left, up]) => Order::Look(number(left)?, number(up)?),
        ("set", [pair]) => {
            let (name, value) = pair_of(pair)?;
            if !CharacterLook::NAMES.contains(&name.as_str()) {
                return Err(format!("there is no value `{name}`. There are: {}", CharacterLook::NAMES.join(", ")));
            }
            Order::Set(name, value)
        }
        ("detail", ["high"]) => Order::Detail(CharacterDetail::High),
        ("detail", ["low"]) => Order::Detail(CharacterDetail::Low),
        ("samples", [name]) => Order::Samples(Samples::from_str(name, true)?),
        ("spin", [degrees]) => Order::Spin(number(degrees)?),
        ("time", [frames]) => Order::Time(frames.parse().map_err(|_| format!("`{frames}` isn't a number of frames"))?),
        ("shoot", []) => Order::Shoot(None),
        ("shoot", [name]) if name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') => {
            Order::Shoot(Some((*name).into()))
        }
        ("quit", []) => Order::Quit,
        _ => return Err(format!("`{text}` isn't an order. See sandboxes/portrait/README.md")),
    })
}

fn pair_of(text: &str) -> Result<(String, f32), String> {
    let (name, value) = text.split_once('=').ok_or_else(|| format!("`{text}` should look like name=0.5"))?;
    Ok((name.into(), number(value)?))
}

fn number(text: &str) -> Result<f32, String> {
    text.parse::<f32>().ok().filter(|n| n.is_finite()).ok_or_else(|| format!("`{text}` isn't a number"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_orders_on_a_line() {
        let got = read("light lantern; set pores=0; views face,eyes; shoot no_pores # a try").unwrap();
        assert_eq!(
            got,
            [
                Order::Light(Rig::Lantern),
                Order::Set("pores".into(), 0.0),
                Order::Views(vec!["face".into(), "eyes".into()]),
                Order::Shoot(Some("no_pores".into())),
            ]
        );
    }

    #[test]
    fn mistakes_are_named() {
        for bad in [
            "light disco",
            "set poers=1",
            "set pores",
            "views nose",
            "shoot ../elsewhere",
            "pose walk x",
            "set pores=nan",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
        assert!(read("set poers=1").unwrap_err().contains("pores"));
    }
}
