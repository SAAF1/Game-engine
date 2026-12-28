use breaker::checks::{check_repo_scenarios, evaluate};
use breaker::repro::{diagnose_calm_ship, diagnose_sideways_hits};
use breaker::runner::{CampaignConfig, print_summary, run_campaign};
use breaker::scenes::{SceneKind, generate};
use breaker::shrink::shrink;
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "breaker", about = "Adversarial scene generator, fault shrinker, and open-fault reproducer")]
struct Cli {
    /// Run a timed campaign for this many minutes (e.g. `--minutes 1`).
    #[arg(long)]
    minutes: Option<f64>,

    /// Run a fixed number of scenes (e.g. `--scenes 10000`).
    #[arg(long)]
    scenes: Option<usize>,

    /// Base PRNG seed for deterministic scene generation.
    #[arg(long, default_value_t = 1)]
    seed: u64,

    /// Restrict campaign to a single scene kind (e.g. `calm_hull`, `ron_sea`, `physics_api_edge`).
    #[arg(long)]
    kind: Option<String>,

    /// Skip automatic shrinking of discovered fault clusters.
    #[arg(long)]
    no_shrink: bool,

    /// Write full machine-readable JSON report (including shrunk minimal scenes) to this path.
    #[arg(long)]
    report_json: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run controlled experimental diagnostics for the open physics faults.
    Repro {
        #[arg(value_enum)]
        target: ReproTarget,
    },
    /// Replay a single deterministic `(kind, seed)` scene and optionally shrink any fault.
    Replay {
        #[arg(long)]
        kind: String,
        #[arg(long)]
        seed: u64,
        #[arg(long)]
        shrink: bool,
    },
    /// Run all repository `scenarios/**/*.scenario.ron` twice to verify stability and bit-exact determinism.
    Scenarios {
        /// Maximum number of steps per scenario (default 600 = 10 s).
        #[arg(long, default_value_t = 600)]
        max_steps: usize,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum ReproTarget {
    CalmShip,
    SidewaysHit,
    All,
}

fn main() {
    let cli = Cli::parse();
    let repo_root = Path::new("../..");

    if let Some(cmd) = cli.command {
        match cmd {
            Command::Repro { target } => match target {
                ReproTarget::CalmShip => diagnose_calm_ship(repo_root),
                ReproTarget::SidewaysHit => diagnose_sideways_hits(),
                ReproTarget::All => {
                    diagnose_calm_ship(repo_root);
                    println!();
                    diagnose_sideways_hits();
                }
            },
            Command::Replay { kind, seed, shrink: do_shrink } => {
                let Some(scene_kind) = SceneKind::from_name(&kind) else {
                    let names: Vec<_> = SceneKind::ALL.iter().map(|k| k.name()).collect();
                    eprintln!("Unknown kind `{kind}`. Valid kinds: {}", names.join(", "));
                    std::process::exit(2);
                };
                let mut spec = generate(scene_kind, seed);
                // Always verify determinism on explicit replay.
                if let breaker::scenes::SceneSpec::Physics(ref mut p) = spec {
                    p.check_determinism = true;
                }
                match evaluate(&spec) {
                    None => println!("OK: kind={kind} seed={seed} passed all checks."),
                    Some(fault) => {
                        println!("FAULT [{}] ({}): {}", fault.kind.name(), fault.signature, fault.detail);
                        if do_shrink {
                            let shrunk = shrink(&spec, &fault);
                            println!("SHRUNK: {}", shrunk.summary);
                            println!("MINIMAL DETAIL: {}", shrunk.fault.detail);
                            if let Ok(ron) =
                                ron::ser::to_string_pretty(&shrunk.minimal, ron::ser::PrettyConfig::default())
                            {
                                println!("MINIMAL SCENE:\n{ron}");
                            }
                        }
                    }
                }
            }
            Command::Scenarios { max_steps } => {
                let reports = check_repo_scenarios(repo_root, max_steps);
                println!(
                    "{:<42} | {:>6} | {:>9} | {:>9} | {:>4} | Status",
                    "Scenario", "Steps", "Med (us)", "Max (us)", "Det"
                );
                println!("{:-<42}-+-{:-<6}-+-{:-<9}-+-{:-<9}-+-{:-<4}-+-------", "", "", "", "", "");
                for r in &reports {
                    let status = r.fault.as_deref().unwrap_or("OK");
                    println!(
                        "{:<42} | {:>6} | {:>9.1} | {:>9.1} | {:>4} | {}",
                        r.name,
                        r.steps,
                        r.median_us,
                        r.max_us,
                        if r.deterministic { "yes" } else { "NO" },
                        status,
                    );
                }
            }
        }
        return;
    }

    let only_kind = match cli.kind {
        None => None,
        Some(ref name) => match SceneKind::from_name(name) {
            Some(k) => Some(k),
            None => {
                let names: Vec<_> = SceneKind::ALL.iter().map(|k| k.name()).collect();
                eprintln!("Unknown kind `{name}`. Valid kinds: {}", names.join(", "));
                std::process::exit(2);
            }
        },
    };

    // Default to 1000 scenes if neither --minutes nor --scenes is provided.
    let scenes = if cli.minutes.is_none() && cli.scenes.is_none() { Some(1000) } else { cli.scenes };

    let summary = run_campaign(&CampaignConfig {
        seed: cli.seed,
        minutes: cli.minutes,
        scenes,
        only_kind,
        shrink_faults: !cli.no_shrink,
    });
    print_summary(&summary);

    if let Some(path) = cli.report_json {
        match serde_json::to_string_pretty(&summary) {
            Ok(json) => {
                if let Err(e) = std::fs::write(&path, json) {
                    eprintln!("Failed to write JSON report to {}: {e}", path.display());
                    std::process::exit(1);
                }
                println!("\nWrote JSON report to {}", path.display());
            }
            Err(e) => {
                eprintln!("Failed to serialize JSON report: {e}");
                std::process::exit(1);
            }
        }
    }
}
