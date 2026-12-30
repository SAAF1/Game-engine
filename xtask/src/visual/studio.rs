use super::shot::{Scene, shoot};
use crate::Outcome;
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpStream},
    path::{Path, PathBuf, absolute},
    time::{Duration, Instant},
};

#[derive(clap::Args)]
pub struct Args {
    #[command(flatten)]
    scene: Scene,
}

/// Stays open until it is stopped, so start it in the background.
pub fn run(args: Args) -> Outcome {
    let mut options = args.scene.options();
    options.push("--studio");
    println!("the studio closes with Ctrl+C or `cargo xtask snap --close`");
    shoot(&args.scene.scenario, Path::new("out/studio"), &options)
}

/// What isn't given stays as it was for the last picture, except --focus, --only and --off.
#[derive(clap::Args)]
pub struct SnapArgs {
    /// A PNG inside `out`
    #[arg(default_value = "out/snap.png")]
    out: PathBuf,
    /// A camera of the scenario
    #[arg(long)]
    camera: Option<String>,
    /// Any other view: from x,y,z towards x,y,z and optionally the height of the view in degrees
    #[arg(long, value_delimiter = ',', allow_hyphen_values = true, conflicts_with = "camera", value_parser = number)]
    view: Vec<f64>,
    /// Seconds into the scenario
    #[arg(long, value_parser = number)]
    at: Option<f64>,
    /// noon, morning, sunset, overcast or night
    #[arg(long)]
    light: Option<String>,
    /// low or medium
    #[arg(long)]
    quality: Option<String>,
    /// Such as 640x360
    #[arg(long)]
    size: Option<String>,
    /// Zoom in until this object or character fills the picture
    #[arg(long)]
    focus: Option<String>,
    /// Draw nothing but this object or character, and the sky
    #[arg(long)]
    only: Option<String>,
    /// How wet everything is, from 0 to 1
    #[arg(long, value_parser = number)]
    wet: Option<f64>,
    /// How hard it rains, from 0 to 1
    #[arg(long, value_parser = number)]
    rain: Option<f64>,
    /// Leave out effects: shadows, occlusion, smoothing, glow, wet_mirror, one_mirror_ray
    #[arg(long, value_delimiter = ',')]
    off: Vec<String>,
    /// Change the plain material of this object or character, with --color, --roughness and --metallic
    #[arg(long)]
    paint: Option<String>,
    /// Red, green and blue from 0 to 1, such as 0.8,0.2,0.1
    #[arg(long, value_delimiter = ',', requires = "paint", value_parser = number)]
    color: Vec<f64>,
    #[arg(long, requires = "paint", value_parser = number)]
    roughness: Option<f64>,
    #[arg(long, requires = "paint", value_parser = number)]
    metallic: Option<f64>,
    /// Close the studio instead
    #[arg(long)]
    close: bool,
}

/// JSON has no way to write NaN or infinity: they would arrive as if nothing was asked for.
fn number(text: &str) -> Result<f64, String> {
    text.parse().ok().filter(|number: &f64| number.is_finite()).ok_or("expected an ordinary number".into())
}

/// The same as in `eng_bevy::remote`.
const PORT: u16 = 15713;
const LONGEST: Duration = Duration::from_secs(600);

pub fn snap(args: SnapArgs) -> Outcome {
    if args.close {
        // The program ends before it can answer.
        let _ = ask("world.write_message", json!({"message": "bevy_app::app::AppExit", "value": "Success"}));
        return Ok(());
    }
    let started = Instant::now();
    let file = absolute(&args.out).map_err(|e| e.to_string())?;
    let out = absolute(concat!(env!("CARGO_MANIFEST_DIR"), "/../out")).and_then(|p| {
        std::fs::create_dir_all(&p)?;
        p.canonicalize()
    });
    let out = out.map_err(|e| e.to_string())?;
    if let Some(folder) = file.parent().filter(|folder| folder.starts_with(&out)) {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    ask("studio.order", order(&args, &file)?)?;
    while started.elapsed() < LONGEST {
        let answer = ask("studio.result", Value::Null)?;
        match answer["state"].as_str() {
            Some("working") => std::thread::sleep(Duration::from_millis(40)),
            Some("done") => {
                let cost = &answer["cost"];
                let (triangles, draws) = (&cost["view"]["triangles"], &cost["view"]["draws"]);
                println!("wrote {} in {:.1} s", args.out.display(), started.elapsed().as_secs_f32());
                println!("triangles {triangles}, draws {draws}, at {} s", cost["time"]);
                return Ok(());
            }
            _ => return Err(answer["problem"].as_str().unwrap_or("the studio gave no reason").to_owned()),
        }
    }
    Err(format!("no picture after {} s", LONGEST.as_secs()))
}

fn order(args: &SnapArgs, file: &Path) -> Result<Value, String> {
    let capital = |word: &String| {
        let mut letters = word.chars();
        letters.next().map(|first| first.to_uppercase().chain(letters).collect::<String>())
    };
    let view = match args.view[..] {
        [] => Value::Null,
        [x, y, z, tx, ty, tz] => json!([[x, y, z], [tx, ty, tz], 50.0]),
        [x, y, z, tx, ty, tz, degrees] => json!([[x, y, z], [tx, ty, tz], degrees]),
        _ => return Err("--view needs six or seven numbers: from x,y,z towards x,y,z and optionally degrees".into()),
    };
    let size = match &args.size {
        None => Value::Null,
        Some(size) => {
            let numbers =
                size.split_once('x').and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)));
            json!(numbers.ok_or("--size looks like 640x360")?)
        }
    };
    let color = match args.color[..] {
        [] => Value::Null,
        [red, green, blue] => json!([red, green, blue]),
        _ => return Err("--color needs three numbers".into()),
    };
    let paint = args
        .paint
        .as_ref()
        .map(|on| json!({"on": on, "color": color, "roughness": args.roughness, "metallic": args.metallic}));
    Ok(json!({
        "file": file, "camera": args.camera, "view": view, "at": args.at, "size": size,
        "light": args.light.as_ref().and_then(capital), "quality": args.quality.as_ref().and_then(capital),
        "focus": args.focus, "only": args.only, "off": args.off, "paint": paint,
        "wet": args.wet, "rain": args.rain,
    }))
}

/// One request to the studio. Plain HTTP, only ever to this machine.
fn ask(method: &str, params: Value) -> Result<Value, String> {
    let closed = "no studio is open. Start `cargo xtask studio <scenario>` in the background and wait for `ready`";
    // The studio writes a new one when it opens. Web pages can't read it, so they can't send orders.
    let file = format!("{}/../out/remote-{PORT}.token", env!("CARGO_MANIFEST_DIR"));
    let token = std::fs::read_to_string(file).map_err(|_| closed.to_owned())?;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).map_err(|_| closed.to_owned())?;
    let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).to_string();
    let length = body.len();
    let request = format!(
        "POST / HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nAuthorization: Bearer {token}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
    );
    let mut answer = String::new();
    stream
        .write_all(request.as_bytes())
        .and_then(|()| stream.read_to_string(&mut answer))
        .map_err(|e| format!("the studio stopped answering: {e}. Look at its output"))?;
    read_answer(&answer)
}

fn read_answer(answer: &str) -> Result<Value, String> {
    let odd = || format!("the studio gave an answer that makes no sense: {answer:?}");
    let body = answer.split_once("\r\n\r\n").ok_or_else(odd)?.1;
    // From the first to the last brace, whichever way the server split its answer into pieces.
    let (first, last) = (body.find('{').ok_or_else(odd)?, body.rfind('}').ok_or_else(odd)?);
    let answer: Value = serde_json::from_str(&body[first..=last]).map_err(|_| odd())?;
    match answer["error"]["message"].as_str() {
        Some(problem) => Err(problem.to_owned()),
        None => Ok(answer["result"].clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_json_cannot_write_are_refused() {
        assert_eq!(number("-1.5"), Ok(-1.5));
        assert!(["NaN", "inf", "1e999", "x"].iter().all(|text| number(text).is_err()));
    }

    #[test]
    fn answers_and_errors_are_understood() {
        let http = |body: &str| format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\n\r\n{body}");
        assert_eq!(read_answer(&http(r#"{"id":1,"result":"working"}"#)), Ok(json!("working")));
        assert_eq!(read_answer(&http(r#"{"error":{"code":1,"message":"busy"}}"#)), Err("busy".into()));
        assert!(read_answer("").is_err());
    }
}
