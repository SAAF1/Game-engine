use super::licenses;
use crate::{Outcome, cargo, run as start};
use std::path::{Path, absolute};
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const SCENE: &str = "scenarios/benchmark.scenario.ron";
/// What goes along: every scene, and the models of `SCENE`.
const FILES: [&str; 2] = ["scenarios/*.ron", "assets/cooked/test_ship/test_ship.*"];
/// The same for the speed test, which is a public download: only what it needs. The workflow `speed-test.yml` has the
/// same list, and refuses to publish anything else.
const SPEED_TEST_FILES: [&str; 9] = [
    "scenarios/benchmark.scenario.ron",
    "scenarios/benchmark-detailed.scenario.ron",
    "scenarios/benchmark-people.scenario.ron",
    "scenarios/m1.sea.ron",
    "assets/cooked/public_man/LICENSE-ICT-FaceKit.txt",
    "assets/cooked/public_man/public_man.glb",
    "assets/cooked/public_man/public_man.model.ron",
    "assets/cooked/test_ship/test_ship.glb",
    "assets/cooked/test_ship/test_ship.model.ron",
];

/// The detailed ship isn't in the repo. `npm run detailed-ship` in `tools/cooker` makes these in `out/`. Every Mac reads
/// the textures for PCs, so the others stay out.
const DETAILED_SHIP: [&str; 2] = ["detailed_ship/detailed_ship.glb", "detailed_ship/detailed_ship.model.ron"];
const SURFACES: [&str; 8] = ["canvas", "copper", "deck", "iron", "painted", "rope", "spar", "tarred"];

fn detailed_ship() -> Vec<String> {
    let textures = SURFACES.iter().flat_map(|surface| {
        ["color", "normal", "orm"].map(|picture| format!("out/surfaces/{surface}_{picture}.bc7.ktx2"))
    });
    DETAILED_SHIP.iter().map(|file| format!("out/{file}")).chain(textures).collect()
}

#[derive(clap::Args)]
pub struct Args {
    /// Only the speed test, without the other scenes and without `play`
    #[arg(long)]
    speed_test: bool,
    /// Only the ship and shore at sunset, to look around in. Needs what `collab/tasks/TASK-live-scene.md` makes in `out/`
    #[arg(long, conflicts_with = "speed_test")]
    live: bool,
    /// With the compiler's strongest settings. Takes much longer to build
    #[arg(long)]
    dist: bool,
}

/// What goes along to look around in, and the folders of `out/` with its models.
const LIVE_FILES: [&str; 8] = [
    "scenarios/live_sunset.scenario.ron",
    "scenarios/live_sunset.tour.ron",
    "scenarios/m2_fresh_wind.sea.ron",
    "assets/looks/golden.look.ron",
    "assets/skies/*",
    "assets/cooked/public_man/LICENSE*",
    "assets/CREDITS.md",
    "docs/LIVE-SCENE.md",
];
const LIVE_MODELS: [&str; 7] = ["detailed_ship", "shore", "rocks", "beach", "boathouse", "man", "surfaces"];

/// The models in `out/`, without what no Mac or PC reads.
fn live_models(root: &Path, folder: &Path) -> Outcome {
    for model in LIVE_MODELS {
        let (from, to) = (root.join("out").join(model), folder.join("out").join(model));
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        let files = std::fs::read_dir(&from).map_err(|e| format!("{}: {e}. Make it first", from.display()))?;
        for file in files {
            let file = file.map_err(|e| e.to_string())?;
            let name = file.file_name().to_string_lossy().into_owned();
            let wanted = [".glb", ".model.ron", ".ground.png", ".bc7.ktx2"].iter().any(|end| name.ends_with(end));
            if wanted && !name.contains(".astc.") {
                std::fs::copy(file.path(), to.join(&name)).map_err(|e| format!("{name}: {e}"))?;
            }
        }
    }
    Ok(())
}

/// Text that is only in the program if the tools for agents are.
const TOOLS: [&str; 5] = ["bevy_remote", "out/snapshots", "snapshot.ron", "world.get_components", "studio.order"];

/// Builds what people download: the viewer without the feature `dev`, the scenes, and files to double-click.
pub fn run(args: Args) -> Outcome {
    let io = |e: std::io::Error| e.to_string();
    let root = absolute(ROOT).map_err(io)?;
    let commit = Command::new("git")
        .current_dir(&root)
        .args(["describe", "--always", "--dirty", "--abbrev=40", "--exclude=*"])
        .output()
        .map_err(io)?;
    let commit = String::from_utf8_lossy(&commit.stdout).trim().to_owned();
    let profile = if args.dist { "dist" } else { "release" };
    start(
        cargo(&["build", "--locked", "--profile", profile, "-p", "eng-bevy", "--bin", "eng-view"])
            .env("ENG_COMMIT", &commit),
    )?;

    let program = format!("eng-view{}", std::env::consts::EXE_SUFFIX);
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or(root.join("target"), Into::into);
    let built = target.join(profile).join(&program);
    let bytes = std::fs::read(&built).map_err(|e| format!("{}: {e}", built.display()))?;
    let found = tools_in(&bytes);
    if !found.is_empty() {
        return Err(format!("{} contains tools for agents: {found:?}", built.display()));
    }

    let name = format!("{}-{}", if args.live { "live-scene" } else { "game-engine" }, std::env::consts::OS);
    let folder = root.join("out/package").join(&name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(io)?;
    }
    std::fs::create_dir_all(folder.join("scenarios")).map_err(io)?;
    std::fs::copy(&built, folder.join(&program)).map_err(io)?;
    let files = match (args.speed_test, args.live) {
        (true, _) => &SPEED_TEST_FILES[..],
        (_, true) => &LIVE_FILES[..],
        _ => &FILES[..],
    };
    // Only what is in the repo: a private model may be lying around in the same folder.
    let listed = Command::new("git").current_dir(&root).args(["ls-files", "-z"]).args(files).output();
    let listed = String::from_utf8_lossy(&listed.map_err(io)?.stdout).into_owned();
    for file in listed.split('\0').filter(|file| !file.is_empty()) {
        let copy = folder.join(file);
        std::fs::create_dir_all(copy.parent().unwrap_or(&folder)).map_err(io)?;
        if args.speed_test {
            // Exactly as committed. A checkout on Windows can have other line ends, and the workflow compares.
            let blob =
                Command::new("git").current_dir(&root).args(["cat-file", "blob", &format!("HEAD:{file}")]).output();
            let blob = blob.map_err(io)?;
            if !blob.status.success() {
                return Err(format!("{file} isn't committed"));
            }
            std::fs::write(copy, blob.stdout).map_err(io)?;
        } else {
            std::fs::copy(root.join(file), copy).map_err(io)?;
        }
    }
    let mut licenses = licenses::text(&root)?;
    if args.speed_test {
        for file in detailed_ship() {
            let copy = folder.join(&file);
            std::fs::create_dir_all(copy.parent().unwrap_or(&folder)).map_err(io)?;
            std::fs::copy(root.join(&file), copy)
                .map_err(|e| format!("{file}: {e}. Make it first: `npm run detailed-ship` in tools/cooker"))?;
        }
        licenses = format!(
            "{}\n{licenses}",
            sources(&root, &std::fs::read_to_string(root.join("assets/CREDITS.md")).map_err(io)?)?
        );
    }
    if commit.ends_with("-dirty") {
        println!("note: there are changes that aren't committed. The package is marked `-dirty`");
    }
    std::fs::write(folder.join("LICENSES.txt"), licenses).map_err(io)?;
    if args.live {
        live_models(&root, &folder)?;
        std::fs::write(folder.join("README.txt"), format!("{LIVE}\nBuilt from commit {commit}\n")).map_err(io)?;
        for (name, options) in [("sail-beautiful", "--quality medium --mirror"), ("sail-smooth", "--quality low")] {
            script(
                &folder,
                name,
                &program,
                &format!("{LIVE_SCENE} --around --tour {LIVE_TOUR} {options}"),
                None,
                None,
            )?;
        }
    } else {
        let more = if args.speed_test { "" } else { PLAY };
        std::fs::write(folder.join("README.txt"), format!("{README}{more}\nBuilt from commit {commit}\n"))
            .map_err(io)?;
        let play = format!("{SCENE} --quality low");
        if !args.speed_test {
            script(&folder, "play", &program, &play, None, None)?;
        }
        let own = (args.speed_test && cfg!(unix)).then(|| speed_test_script(&program));
        script(&folder, "benchmark", &program, &format!("{play} --benchmark {REPORT}"), Some(REPORT), own)?;
    }

    let mut tar = Command::new("tar");
    // Windows opens a zip by itself. Elsewhere `tar` keeps the files runnable.
    let archive = if cfg!(windows) {
        // Its own `tar` can write one. The one that comes with Git can't.
        let system = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        tar = Command::new(Path::new(&system).join("System32/tar.exe"));
        tar.args(["-a", "-cf"]);
        format!("{name}.zip")
    } else {
        // Or a Mac adds a hidden file beside each one.
        tar.env("COPYFILE_DISABLE", "1").arg("-czf");
        format!("{name}.tar.gz")
    };
    start(tar.current_dir(root.join("out/package")).args([&archive, &name]))?;
    println!("wrote {}", root.join("out/package").join(archive).display());
    Ok(())
}

/// Who scanned the ship's surfaces and made the man's parts, from the list of credits. Other scenes' scans aren't in the
/// package.
fn sources(root: &Path, credits: &str) -> Result<String, String> {
    let mut text = "The detailed ship's surfaces are made from these scans:\n".to_owned();
    for surface in SURFACES {
        let file = root.join(format!("assets/surfaces/{surface}.surface.json"));
        let recipe = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let recipe: serde_json::Value =
            serde_json::from_str(&recipe).map_err(|e| format!("{}: {e}", file.display()))?;
        let scan = recipe["scan"].as_str().ok_or_else(|| format!("{} names no scan", file.display()))?;
        let row = credits.lines().find(|line| line.contains(&format!("`surfaces/scans/{scan}_*.webp`")));
        let row = row.ok_or_else(|| format!("assets/CREDITS.md doesn't name the scan {scan}"))?;
        text += &(row.trim_matches(['|', ' ']).replace('`', "") + "\n");
    }
    text += "The man is made from these:\n";
    let man: Vec<_> = credits.lines().filter(|line| line.contains("`cooked/public_man/")).collect();
    if man.is_empty() {
        return Err("assets/CREDITS.md doesn't name the man".to_owned());
    }
    for row in man {
        text += &(row.trim_matches(['|', ' ']).replace('`', "") + "\n");
    }
    Ok(text)
}

/// What the speed test measures, each in a run of its own, so that none can spoil another. First what needs no window
/// and a cool machine, then what is newest.
const PARTS: [&str; 4] = [
    "scenarios/benchmark.scenario.ron --processor",
    "scenarios/benchmark-people.scenario.ron --quality medium --seconds 8",
    "scenarios/benchmark-detailed.scenario.ron --quality medium --seconds 8",
    "scenarios/benchmark.scenario.ron --quality low --seconds 8",
];

/// The speed test's own start file for Macs and Linux. The first part is where a Mac may refuse the program.
fn speed_test_script(program: &str) -> String {
    let (open, file) =
        if cfg!(target_os = "macos") { ("open -e", "benchmark.command") } else { ("echo saved in", "benchmark.sh") };
    let [first, rest @ ..] = PARTS;
    let rest: String = rest.iter().map(|options| format!("part {options}\n")).collect();
    format!(
        r#"#!/bin/sh
cd "$(dirname "$0")"
# If the program is killed, the shell itself prints this file's path below the dashes. A full one can hold a name, so it
# starts itself again by a short one. Not with `exec`: bash makes that path a full one.
[ "$1" = again ] || {{ ./{file} again; exit; }}
echo "----------"
# The screen must stay on, or the window counts as hidden. This ends together with the test.
if command -v caffeinate > /dev/null; then caffeinate -di -w $$ & fi
good=0
part() {{
  rm -f part.txt
  ./{program} "$@" --benchmark part.txt; code=$?
  echo >> {REPORT}
  if [ -f part.txt ]; then cat part.txt >> {REPORT}; fi
  if [ $code = 0 ]; then good=1; else echo "NOT FINISHED, exit code $code: $*" >> {REPORT}; fi
}}
for try in 1 2 3; do
  echo "Speed test 2" > {REPORT}
  part {first}
  case $code in 126|137) ;; *) break ;; esac
  [ -t 0 ] || break
  echo
  echo "If the Mac just refused eng-view: press Done there. Open System Settings, Privacy & Security, and"
  echo "press Open Anyway. Then come back here and press Enter."
  read -r answer
done
{rest}if [ $good = 1 ]; then
  [ ! -t 0 ] || {open} {REPORT}
else
  echo
  echo "It didn't work. Copy everything below the dashes into the chat."
  exit 1
fi
"#
    )
}

fn tools_in(program: &[u8]) -> Vec<&'static str> {
    TOOLS.into_iter().filter(|text| program.windows(text.len()).any(|part| part == text.as_bytes())).collect()
}

/// A file to double-click. On a Mac those end in `.command`. Afterwards it opens the file `show`, if there is one.
/// If anything goes wrong, even a crash, it says what to do. `own` replaces the
/// usual text of the file.
fn script(folder: &Path, name: &str, program: &str, options: &str, show: Option<&str>, own: Option<String>) -> Outcome {
    let sorry = "It didn't work. Please copy all the text in this window into the chat.";
    // The Mac may stop `eng-view` only now, after it has let this script through. Then its exit code is 126 or 137.
    let retry = "for try in 1 2 3; do\n  RUN; code=$?\n  case $code in 126|137) ;; *) break ;; esac\n  [ -t 0 ] || break\n  echo\n  \
                 echo \"If the Mac just refused eng-view: press Done there. Open System Settings, Privacy & Security, and\"\n  \
                 echo \"press Open Anyway. Then come back here and press Enter.\"\n  read -r answer\ndone\n\
                 if [ $code = 0 ]; then";
    let unix = |open: &str| {
        // Without a keyboard, as from the line for Terminal, nothing may wait for a key or open another window.
        let then = show.filter(|_| !open.is_empty()).map_or(":".into(), |file| format!("[ ! -t 0 ] || {open} {file}"));
        let run = format!("./{program} {options} \"$@\"");
        let test = if cfg!(target_os = "macos") { retry.replace("RUN", &run) } else { format!("if {run}; then") };
        format!("#!/bin/sh\ncd \"$(dirname \"$0\")\"\n{test} {then}; else echo; echo \"{sorry}\"; exit 1; fi\n")
    };
    let (ending, text) = match std::env::consts::OS {
        "windows" => {
            let then = show.map_or("rem".into(), |file| format!("start \"\" notepad {file}"));
            let lines = [
                "@echo off".into(),
                "cd /d \"%~dp0\"".into(),
                format!("{program} {options} %*"),
                "if errorlevel 1 goto sorry".into(),
                // A crash gives a negative number.
                "if not errorlevel 0 goto sorry".into(),
                then,
                "goto end".into(),
                ":sorry".into(),
                "echo.".into(),
                format!("echo {sorry}"),
                ":end".into(),
                // Nobody is there to press a key on a test machine.
                "if not defined CI pause".into(),
            ];
            ("bat", lines.join("\r\n") + "\r\n")
        }
        "macos" => ("command", unix("open -e")),
        _ => ("sh", unix("")),
    };
    let file = folder.join(format!("{name}.{ending}"));
    std::fs::write(&file, own.unwrap_or(text)).map_err(|e| format!("{}: {e}", file.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const REPORT: &str = "benchmark.txt";

const LIVE_SCENE: &str = "scenarios/live_sunset.scenario.ron";
const LIVE_TOUR: &str = "scenarios/live_sunset.tour.ron";
const LIVE: &str = "\
THE SHIP AT SUNSET

Double-click \"sail-beautiful\". If it stutters, close it and try \"sail-smooth\".

Space goes to the next stop of a tour that shows what the engine can do. B goes back. H shows all the other keys.
C: stay with the ship, or fly freely while she sails on. L: the light. P: smooth, beautiful or max. X: leave out one
effect to see what it does. T: wet or dry. Drag, scroll and W A S D move you around. Escape twice: quit.
";

const PLAY: &str = "\n\
To just look around, double-click \"play\" instead.
Tab goes to the next camera. Fly with W A S D, Q and E for down and up, Shift for faster. Scroll to change speed,
hold the right mouse button to look around, Escape to quit.
";

#[cfg(not(windows))]
const README: &str = "\
SPEED TEST

It takes about 6 minutes, up to 15 on a slow machine. At the end a small text opens.
Paste all of it into the chat.

It holds the speed and the kind of chip, memory and screen. Nothing about you, and nothing is sent anywhere.

1. Close other programs and plug in the charger.

2. Double-click \"benchmark\".

3. The first time, the Mac refuses, because this program isn't signed. It says that Apple could not verify it.
   Press \"Done\". Do NOT press \"Move to Trash\".

4. Open System Settings, then \"Privacy & Security\", and scroll down to the line about \"benchmark.command\".
   Press \"Open Anyway\" and confirm with your password or Touch ID.

5. The Mac may refuse a second time, now because of \"eng-view\". Do steps 3 and 4 again for that one. Then press
   Enter in the text window, or double-click \"benchmark\" once more. If the text window says that it didn't work
   while the Mac is still asking, ignore that and go on.

6. If it asks whether Terminal may use your Downloads folder, press \"Allow\".

7. The Mac first works for 45 seconds without a window. Then three windows with ships open, one after the other.
   Don't cover them and don't touch anything until the text opens.

If steps 3 to 5 don't work, there is another way. It only affects this one folder:
   - Press Command and Space, type Terminal and press Enter.
   - Type   xattr -dr com.apple.quarantine   and then a space. Don't press Enter yet.
   - Drag this folder into the window, then press Enter.
   - Double-click \"benchmark\".
";

#[cfg(windows)]
const README: &str = "\
SPEED TEST

It takes about 6 minutes, up to 15 on a slow machine. At the end a small text opens.
Paste all of it into the chat.

It holds the speed and the kind of chip, memory and screen. Nothing about you, and nothing is sent anywhere.

1. If you are looking at this inside the .zip: right-click the .zip, choose \"Extract All\", and open the new folder.

2. Close other programs and plug in the charger.

3. Double-click \"benchmark\".

4. If a blue window says \"Windows protected your PC\", press \"More info\", then \"Run anyway\". It says that because
   this program isn't signed.

5. A window with ships opens. Don't cover it and don't touch anything until it closes by itself.
";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sources_are_credited() {
        let all = include_str!("../../../assets/CREDITS.md");
        let credits = sources(Path::new(ROOT), all).unwrap();
        assert_eq!(credits.matches("surfaces/scans/").count(), SURFACES.len(), "{credits}");
        // Only what is in the package, so nothing of the shore.
        assert!(!credits.contains("pebbles"), "{credits}");
        assert!(credits.contains("ICT-FaceKit") && credits.contains("MPFB2"), "{credits}");
        // A scan without credit stops the package.
        let without: String = all.lines().filter(|line| !line.contains("rough_linen")).collect::<Vec<_>>().join("\n");
        assert!(sources(Path::new(ROOT), &without).unwrap_err().contains("rough_linen"));
    }

    /// People paste what is below the dashes, and the folder can hold their name.
    #[cfg(unix)]
    #[test]
    fn a_killed_program_tells_nobody_where_it_was() {
        let folder = std::env::temp_dir().join(format!("speed-test-of-somebody-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        script(&folder, "benchmark", "eng-view", "", Some(REPORT), Some(speed_test_script("eng-view"))).unwrap();
        let start = folder.join(if cfg!(target_os = "macos") { "benchmark.command" } else { "benchmark.sh" });
        // Bash is what a Mac has as `sh`, and it is the one that tells.
        let text = std::fs::read_to_string(&start).unwrap().replacen("#!/bin/sh", "#!/bin/bash --posix", 1);
        assert!(text.starts_with("#!/bin/bash"));
        std::fs::write(&start, text).unwrap();
        let runs = |program: &str| {
            use std::os::unix::fs::PermissionsExt;
            let file = folder.join("eng-view");
            std::fs::write(&file, format!("#!/bin/sh\n{program}\n")).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            let output = Command::new(&start).stdin(std::process::Stdio::null()).output().unwrap();
            let report = std::fs::read_to_string(folder.join(REPORT)).unwrap();
            let text = [&output.stdout[..], &output.stderr, report.as_bytes()].concat();
            (output.status.success(), String::from_utf8(text).unwrap())
        };
        let (killed, broken, fine) = (runs("kill -9 $$"), runs("exit 1"), runs("echo fine > part.txt"));
        std::fs::remove_dir_all(&folder).unwrap();
        assert!(!killed.0 && !broken.0 && fine.0 && fine.1.contains("fine"), "{killed:?} {broken:?} {fine:?}");
        for (_, text) in [killed, broken, fine] {
            assert!(!text.contains("somebody"), "{text}");
        }
    }

    #[test]
    fn tools_for_agents_are_noticed() {
        assert_eq!(tools_in(b"\0\x01 out/snapshots/ \xff"), ["out/snapshots"]);
        assert!(tools_in(b"just a game").is_empty());
    }
}
