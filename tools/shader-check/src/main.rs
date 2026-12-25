//! Usage: `shader-check <folder of .wgsl> [--translate-only]`
//!
//! Translates every shader to Metal and HLSL. On a Mac it then runs `xcrun metal`, on Windows `dxc`.
//! Fails if there was nothing to check, so a broken dump can't look like a pass.

use naga::{ShaderStage, back, valid};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let translate_only = args.iter().any(|a| a == "--translate-only");
    let Some(folder) = args.iter().find(|a| !a.starts_with("--")).map(PathBuf::from) else {
        eprintln!("usage: shader-check <folder of .wgsl> [--translate-only]");
        return ExitCode::FAILURE;
    };
    let mut shaders: Vec<PathBuf> = match std::fs::read_dir(&folder) {
        Ok(entries) => {
            entries.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "wgsl")).collect()
        }
        Err(error) => {
            eprintln!("{}: {error}", folder.display());
            return ExitCode::FAILURE;
        }
    };
    shaders.sort();
    if shaders.is_empty() {
        eprintln!("{}: no .wgsl files", folder.display());
        return ExitCode::FAILURE;
    }
    let mut failed = 0;
    for shader in &shaders {
        match check(shader, translate_only) {
            Ok(what) => println!("ok   {} ({what})", shader.display()),
            Err(error) => {
                failed += 1;
                eprintln!("FAIL {}\n{error}", shader.display());
            }
        }
    }
    println!("{} shaders, {failed} failed", shaders.len());
    if failed == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn check(path: &Path, translate_only: bool) -> Result<&'static str, String> {
    let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let module = naga::front::wgsl::parse_str(&source).map_err(|e| e.emit_to_string(&source))?;
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all())
        .validate(&module)
        .map_err(|e| e.emit_to_string(&source))?;

    let options = back::msl::Options { lang_version: (3, 0), fake_missing_bindings: true, ..Default::default() };
    let (metal, _) =
        back::msl::write_string(&module, &info, &options, &Default::default()).map_err(|e| format!("to Metal: {e}"))?;
    let metal_file = path.with_extension("metal");
    std::fs::write(&metal_file, metal).map_err(|e| e.to_string())?;

    let options = back::hlsl::Options {
        shader_model: back::hlsl::ShaderModel::V6_0,
        binding_map: hlsl_registers(&module),
        fake_missing_bindings: true,
        ..Default::default()
    };
    let mut hlsl = String::new();
    let written = back::hlsl::Writer::new(&mut hlsl, &options, &Default::default())
        .write(&module, &info, None)
        .map_err(|e| format!("to HLSL: {e}"))?;
    let hlsl_file = path.with_extension("hlsl");
    std::fs::write(&hlsl_file, hlsl).map_err(|e| e.to_string())?;

    if translate_only {
        return Ok("translated only");
    }
    if cfg!(target_os = "macos") {
        run(Command::new("xcrun").args(["metal", "-std=metal3.0", "-c"]).arg(&metal_file).args(["-o", "/dev/null"]))?;
        Ok("xcrun metal")
    } else if cfg!(target_os = "windows") {
        for (entry, name) in module.entry_points.iter().zip(&written.entry_point_names) {
            let name = name.as_ref().map_err(|e| e.to_string())?;
            let profile = match entry.stage {
                ShaderStage::Vertex => "vs_6_0",
                ShaderStage::Fragment => "ps_6_0",
                ShaderStage::Compute => "cs_6_0",
                other => return Err(format!("no dxc profile for {other:?} shaders yet")),
            };
            run(Command::new(dxc()?)
                .args(["-nologo", "-HV", "2018", "-T", profile, "-E", name, "-Fo", "NUL"])
                .arg(&hlsl_file))?;
        }
        Ok("dxc")
    } else {
        Ok("translated only: no native compiler on this system")
    }
}

/// Gives every resource its own DirectX register. An array of textures needs one for each texture, which
/// wgpu takes into account. Naga's stand-in numbers don't, so an array would overlap its neighbour.
fn hlsl_registers(module: &naga::Module) -> back::hlsl::BindingMap {
    /// For arrays without a size, which wgpu gets from the bind group layout instead.
    const UNSIZED: u32 = 64;
    let mut found: Vec<_> = (module.global_variables.iter())
        .filter_map(|(_, variable)| {
            let (count, is_unsized) = match module.types[variable.ty].inner {
                naga::TypeInner::BindingArray { size: naga::ArraySize::Constant(size), .. } => (size.get(), false),
                naga::TypeInner::BindingArray { .. } => (UNSIZED, true),
                // Samplers go through a shared heap and have no register of their own.
                naga::TypeInner::Sampler { .. } => return None,
                _ => (1, false),
            };
            Some((variable.binding?, count, is_unsized))
        })
        .collect();
    found.sort_by_key(|(binding, ..)| *binding);
    let (mut group, mut register) = (0, 0);
    (found.into_iter())
        .map(|(binding, count, is_unsized)| {
            if binding.group != group {
                (group, register) = (binding.group, 0);
            }
            let target = back::hlsl::BindTarget {
                space: binding.group as u8,
                register,
                binding_array_size: is_unsized.then_some(count),
                ..Default::default()
            };
            register += count;
            (binding, target)
        })
        .collect()
}

/// `dxc` from the PATH, or the newest one in the Windows SDK.
fn dxc() -> Result<PathBuf, String> {
    if Command::new("dxc").arg("--version").output().is_ok() {
        return Ok("dxc".into());
    }
    let sdk = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut found: Vec<PathBuf> = std::fs::read_dir(sdk)
        .map_err(|e| format!("{}: {e}", sdk.display()))?
        .flatten()
        .map(|version| version.path().join(r"x64\dxc.exe"))
        .filter(|exe| exe.exists())
        .collect();
    found.sort();
    found.pop().ok_or_else(|| "dxc not found on the PATH or in the Windows SDK".into())
}

fn run(command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| format!("{command:?}: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("{command:?}\n{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_arrays_do_not_overlap_their_neighbours() {
        let source = "
            enable wgpu_binding_array;
            @group(1) @binding(0) var many: binding_array<texture_2d<f32>, 8>;
            @group(1) @binding(1) var more: binding_array<texture_2d<f32>>;
            @group(1) @binding(2) var one: texture_2d<f32>;
            @group(2) @binding(5) var other_group: texture_2d<f32>;";
        let map = hlsl_registers(&naga::front::wgsl::parse_str(source).unwrap());
        let registers: Vec<_> = map.iter().map(|(b, t)| (b.group, b.binding, t.space, t.register)).collect();
        assert_eq!(registers, [(1, 0, 1, 0), (1, 1, 1, 8), (1, 2, 1, 72), (2, 5, 2, 0)]);
    }
}
