#![forbid(unsafe_code)]

use replay_verify::{
    FileKind, collect_ron_targets,
    diff::diff_files,
    fuzz::run_corrupt_fuzz,
    gen_pack::generate_pack,
    verify::{VerifyReport, verify_file},
};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> &'static str {
    "Usage: replay-verify <command> [options]\n\
     \n\
     Commands:\n\
       verify [--json] [--strict] <path>...           Validate RON scenarios, seas, skies, recordings, saves\n\
       diff [--tol <eps>] [--json] <left> <right>     Semantic structural diff of two RON/JSON files\n\
       corrupt-fuzz [--seed <N>] [--cases <M>] [--json] <file>  Seeded corruption-fuzz harness\n\
       gen-pack [--out <dir>] [--json]                Generate verified M3/M4 stress-scenario pack"
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        eprintln!("{}", usage());
        return ExitCode::from(2);
    };
    let rest: Vec<String> = args.collect();
    match cmd.as_str() {
        "verify" => cmd_verify(&rest),
        "diff" => cmd_diff(&rest),
        "corrupt-fuzz" => cmd_fuzz(&rest),
        "gen-pack" => cmd_gen_pack(&rest),
        "-h" | "--help" => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown command `{other}`\n{}", usage());
            ExitCode::from(2)
        }
    }
}

fn cmd_verify(args: &[String]) -> ExitCode {
    let mut as_json = false;
    let mut strict = false;
    let mut paths = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => as_json = true,
            "--strict" => strict = true,
            "-h" | "--help" => {
                println!("{}", usage());
                return ExitCode::SUCCESS;
            }
            p => paths.push(PathBuf::from(p)),
        }
    }
    if paths.is_empty() {
        eprintln!("error: verify requires at least one file or directory");
        return ExitCode::from(2);
    }
    let targets = collect_ron_targets(&paths);
    let mut report = VerifyReport::default();
    for target in targets {
        report.files.push(verify_file(&target));
    }

    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        for f in &report.files {
            let status = if f.ok() { "OK" } else { "FAIL" };
            let hash = f.sha256.as_deref().unwrap_or("-");
            let short = &hash[..hash.len().min(12)];
            println!("[{status}] {} (sha256:{short})", f.file.display());
            for d in &f.diagnostics {
                println!("  {} [{}] {}: {}", d.severity, d.code, d.path, d.message);
            }
        }
        println!(
            "Verified {} file(s): {} error(s), {} warning(s)",
            report.files.len(),
            report.error_count(),
            report.warning_count()
        );
    }

    if report.error_count() > 0 || (strict && report.warning_count() > 0) {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn cmd_diff(args: &[String]) -> ExitCode {
    let mut tol = 1e-6f64;
    let mut as_json = false;
    let mut files = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--tol" => {
                i += 1;
                let Some(val) = args.get(i).and_then(|s| s.parse::<f64>().ok()) else {
                    eprintln!("error: --tol requires a finite float");
                    return ExitCode::from(2);
                };
                tol = val;
            }
            "--json" => as_json = true,
            p => files.push(PathBuf::from(p)),
        }
        i += 1;
    }
    if files.len() != 2 {
        eprintln!("error: diff requires exactly two files (<left> <right>)");
        return ExitCode::from(2);
    }
    match diff_files(&files[0], &files[1], tol) {
        Ok(report) => {
            if as_json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                for e in &report.entries {
                    let tag = if e.within_tolerance { "within-tol" } else { "DIFF" };
                    match e.abs_delta {
                        Some(d) => println!("[{tag}] {}: {} vs {} (|delta|={d:.3e})", e.path, e.left, e.right),
                        None => println!("[{tag}] {}: {} vs {} ({:?})", e.path, e.left, e.right, e.kind),
                    }
                }
                println!(
                    "Diff {}: {} difference(s) (tol={tol:.3e})",
                    if report.passed { "PASS" } else { "FAIL" },
                    report.entries.len()
                );
            }
            if report.passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
    }
}

fn cmd_fuzz(args: &[String]) -> ExitCode {
    let mut seed = 1u64;
    let mut cases = 90usize;
    let mut as_json = false;
    let mut file: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                i += 1;
                let Some(v) = args.get(i).and_then(|s| s.parse::<u64>().ok()) else {
                    eprintln!("error: --seed requires a u64");
                    return ExitCode::from(2);
                };
                seed = v;
            }
            "--cases" => {
                i += 1;
                let Some(v) = args.get(i).and_then(|s| s.parse::<usize>().ok()) else {
                    eprintln!("error: --cases requires a usize");
                    return ExitCode::from(2);
                };
                cases = v;
            }
            "--json" => as_json = true,
            p => file = Some(PathBuf::from(p)),
        }
        i += 1;
    }
    let Some(path) = file else {
        eprintln!("error: corrupt-fuzz requires a base RON file");
        return ExitCode::from(2);
    };
    let text = match std::fs::read_to_string(&path) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("error: failed to read {}: {err}", path.display());
            return ExitCode::from(2);
        }
    };
    let report = run_corrupt_fuzz(&path, FileKind::from_path(&path), &text, seed, cases);
    if as_json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        println!(
            "corrupt-fuzz (seed={}): {}/{} caught, {} missed, {} panics",
            report.seed, report.caught, report.total_cases, report.missed, report.panics
        );
        for (strat, count) in &report.by_strategy {
            println!("  {strat}: {count} case(s)");
        }
    }
    if report.missed == 0 && report.panics == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn cmd_gen_pack(args: &[String]) -> ExitCode {
    let mut out = PathBuf::from("tools/replay-verify/packs");
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                i += 1;
                let Some(p) = args.get(i) else {
                    eprintln!("error: --out requires a directory");
                    return ExitCode::from(2);
                };
                out = PathBuf::from(p);
            }
            "--json" => as_json = true,
            other => {
                eprintln!("error: unknown gen-pack argument `{other}`");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    match generate_pack(&out) {
        Ok(manifest) => {
            if as_json {
                println!("{}", serde_json::to_string_pretty(&manifest).unwrap());
            } else {
                println!("Generated {} verified pack file(s) in {}:", manifest.entries.len(), out.display());
                for e in &manifest.entries {
                    println!("  {} (sha256:{})", e.file, &e.sha256[..12]);
                }
            }
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
    }
}
