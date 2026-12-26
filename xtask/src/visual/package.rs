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
const SPEED_TEST_FILES: [&str; 5] = [
    "scenarios/benchmark.scenario.ron",
    "scenarios/benchmark-detailed.scenario.ron",
    "scenarios/m1.sea.ron",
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
    start(
        cargo(&["build", "--locked", "--release", "-p", "eng-bevy", "--bin", "eng-view"]).env("ENG_COMMIT", &commit),
    )?;

    let program = format!("eng-view{}", std::env::consts::EXE_SUFFIX);
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or(root.join("target"), Into::into);
    let built = target.join("release").join(&program);
    let bytes = std::fs::read(&built).map_err(|e| format!("{}: {e}", built.display()))?;
    let found = tools_in(&bytes);
    if !found.is_empty() {
        return Err(format!("{} contains tools for agents: {found:?}", built.display()));
    }

    let name = format!("game-engine-{}", std::env::consts::OS);
    let folder = root.join("out/package").join(&name);
    if folder.exists() {
        std::fs::remove_dir_all(&folder).map_err(io)?;
    }
    std::fs::create_dir_all(folder.join("scenarios")).map_err(io)?;
    std::fs::copy(&built, folder.join(&program)).map_err(io)?;
    let files = if args.speed_test { &SPEED_TEST_FILES[..] } else { &FILES[..] };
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
            scans(&root, &std::fs::read_to_string(root.join("assets/CREDITS.md")).map_err(io)?)?
        );
    }
    if commit.ends_with("-dirty") {
        println!("note: there are changes that aren't committed. The package is marked `-dirty`");
    }
    let more = if args.speed_test { "" } else { PLAY };
    std::fs::write(folder.join("README.txt"), format!("{README}{more}\nBuilt from commit {commit}\n")).map_err(io)?;
    std::fs::write(folder.join("LICENSES.txt"), licenses).map_err(io)?;
    let play = format!("{SCENE} --quality low");
    if !args.speed_test {
        script(&folder, "play", &program, &play, None, &[])?;
    }
    let (seconds, more) = if args.speed_test { (" --seconds 8", &MORE[..]) } else { ("", &[][..]) };
    script(&folder, "benchmark", &program, &format!("{play} --benchmark {REPORT}{seconds}"), Some(REPORT), more)?;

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

/// Who scanned the ship's surfaces, from the list of credits. Other scenes' scans aren't in the package.
fn scans(root: &Path, credits: &str) -> Result<String, String> {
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
    Ok(text)
}

/// What the speed test measures after the first scene. Each adds to the report, and none can spoil it.
const MORE: [&str; 2] = [
    "scenarios/benchmark-detailed.scenario.ron --quality medium --seconds 8",
    "scenarios/benchmark.scenario.ron --processor",
];

fn tools_in(program: &[u8]) -> Vec<&'static str> {
    TOOLS.into_iter().filter(|text| program.windows(text.len()).any(|part| part == text.as_bytes())).collect()
}

/// A file to double-click. On a Mac those end in `.command`. Afterwards it opens the file `show`, if there is one.
/// If anything goes wrong, even a crash, it says what to do. On a Mac it then does `more`, see [`MORE`].
fn script(folder: &Path, name: &str, program: &str, options: &str, show: Option<&str>, more: &[&str]) -> Outcome {
    let sorry = "It didn't work. Please copy all the text in this window into the chat.";
    // The Mac may stop `eng-view` only now, after it has let this script through. Then its exit code is 126 or 137.
    let retry = "for try in 1 2 3; do\n  RUN; code=$?\n  case $code in 126|137) ;; *) break ;; esac\n  [ -t 0 ] || break\n  echo\n  \
                 echo \"If the Mac just refused eng-view: press Done there. Open System Settings, Privacy & Security, and\"\n  \
                 echo \"press Open Anyway. Then come back here and press Enter.\"\n  read -r answer\ndone\n\
                 if [ $code = 0 ]; then";
    let unix = |open: &str| {
        // Without a keyboard, as from the line for Terminal, nothing may wait for a key or open another window.
        let then = show.filter(|_| !open.is_empty()).map_or(":".into(), |file| format!("[ ! -t 0 ] || {open} {file}"));
        let also = show.filter(|_| !more.is_empty()).map_or(String::new(), |file| {
            let runs: String = more.iter().map(|options| format!("  also {options}\n")).collect();
            // Whatever is measured counts, also if it ends too early.
            format!(
                "\n  also() {{\n    ./{program} \"$@\" --benchmark part.txt || echo \"NOT FINISHED: $1\" >> {file}\n    \
                 {{ echo; cat part.txt; }} >> {file}\n  }}\n{runs} "
            )
        });
        let run = format!("./{program} {options} \"$@\"");
        let test = if cfg!(target_os = "macos") { retry.replace("RUN", &run) } else { format!("if {run}; then") };
        format!("#!/bin/sh\ncd \"$(dirname \"$0\")\"\n{test}{also} {then}; else echo; echo \"{sorry}\"; exit 1; fi\n")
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
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    Ok(())
}

const REPORT: &str = "benchmark.txt";

const PLAY: &str = "\n\
To just look around, double-click \"play\" instead.
Tab goes to the next camera. Fly with W A S D, Q and E for down and up, Shift for faster. Scroll to change speed,
hold the right mouse button to look around, Escape to quit.
";

#[cfg(not(windows))]
const README: &str = "\
SPEED TEST

It takes about 4 minutes, up to 10 on a slow machine. At the end a small text opens.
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

7. A window with ships opens, closes, and opens once more. Don't cover it and don't touch anything until the text
   opens. Before that, the Mac works for 20 seconds without a window.

If steps 3 to 5 don't work, there is another way. It only affects this one folder:
   - Press Command and Space, type Terminal and press Enter.
   - Type   xattr -dr com.apple.quarantine   and then a space. Don't press Enter yet.
   - Drag this folder into the window, then press Enter.
   - Double-click \"benchmark\".
";

#[cfg(windows)]
const README: &str = "\
SPEED TEST

It takes about 4 minutes, up to 10 on a slow machine. At the end a small text opens.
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
    fn the_scans_are_credited() {
        let all = include_str!("../../../assets/CREDITS.md");
        let credits = scans(Path::new(ROOT), all).unwrap();
        assert_eq!(credits.matches("CC0").count(), SURFACES.len(), "{credits}");
        // Only what is in the package: no man, and nothing of the shore.
        assert!(!credits.contains("public_man") && !credits.contains("pebbles"), "{credits}");
        // A scan without credit stops the package.
        let without: String = all.lines().filter(|line| !line.contains("rough_linen")).collect::<Vec<_>>().join("\n");
        assert!(scans(Path::new(ROOT), &without).unwrap_err().contains("rough_linen"));
    }

    #[test]
    fn tools_for_agents_are_noticed() {
        assert_eq!(tools_in(b"\0\x01 out/snapshots/ \xff"), ["out/snapshots"]);
        assert!(tools_in(b"just a game").is_empty());
    }
}
