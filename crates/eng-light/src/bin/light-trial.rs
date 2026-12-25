//! Bakes a ship and says how close the quick light comes to the exact one.

use clap::Parser;
use eng_light::{bvh::Bvh, model::Model, sky::Sky, truth::World, *};
use glam::{Affine3A, Quat, Vec3};
use std::{path::PathBuf, time::Instant};

#[derive(Parser)]
struct Args {
    ship: PathBuf,
    #[arg(long)]
    sky: PathBuf,
    /// cd/m2 for a 1 in the sky's files.
    #[arg(long, default_value_t = 1909.9)]
    nits: f32,
    #[arg(long, value_delimiter = ',', default_values_t = [25000.0 * 1.1771, 25000.0 * 0.998, 25000.0 * 0.4983])]
    sun: Vec<f32>,
    #[arg(long, default_value_t = 6.71)]
    sun_height: f32,
    #[arg(long, default_value_t = 0.5)]
    cell: f32,
    #[arg(long, default_value_t = 256)]
    rays: usize,
    #[arg(long, default_value_t = 0.5)]
    patch: f32,
    /// Places to compare at.
    #[arg(long, default_value_t = 600)]
    places: usize,
}

fn main() {
    let args = Args::parse();
    let model = Model::load(&args.ship).unwrap();
    let ship = Bvh::new(&model.triangles);
    let mut sails = Sails::new(model.sails.clone(), Vec3::new(0.699, 0.631, 0.519), 0.42);
    println!("{} triangles, {} of sails", model.triangles.len(), model.sails.len());
    // A closed main hatch, for the test that opens it after baking.
    let plate = [(-0.72, -3.02), (0.72, -3.02), (0.72, 0.02), (-0.72, 0.02)].map(|(x, z)| Vec3::new(x, 1.6, z));
    let lid = [[0, 1, 2], [0, 2, 3], [2, 1, 0], [3, 2, 0]].map(|corners| bvh::Triangle {
        corners: corners.map(|i: usize| plate[i] + Vec3::Y * if corners[0] > corners[1] { 0.03 } else { 0.0 }),
        material: model.triangles[0].material,
    });
    let mut closed = model.triangles.clone();
    closed.extend(lid);
    let closed_ship = Bvh::new(&closed);
    let nothing = Sails::new(Vec::new(), Vec3::ONE, 0.0);
    let grid = Grid::around(Vec3::new(-5.0, -3.0, -16.5), Vec3::new(5.0, 6.0, 16.5), args.cell);
    let began = Instant::now();
    let settings = bake::Settings { rays: args.rays, patch: args.patch, ..Default::default() };
    let baked = bake(&model.triangles, &model.albedos, &ship, grid, &settings);
    let links: usize = baked.from_box.iter().chain(&baked.from_patch).map(|s| s.open.len() + s.patches.len()).sum();
    println!(
        "baked in {:.1} s: {:?} = {} boxes, {} solid, {} patches, {:.1} M links = {:.1} MB at 3 bytes, texture {:.2} MB",
        began.elapsed().as_secs_f32(),
        grid.size,
        grid.count(),
        baked.solid.iter().filter(|s| **s).count(),
        baked.patches.len(),
        links as f64 / 1e6,
        links as f64 * 3.0 / 1e6,
        grid.count() as f64 * 48.0 / 1e6,
    );
    let baked_closed = bake(&closed, &model.albedos, &closed_ship, grid, &settings);
    let sky = Sky::load(&args.sky, 2).unwrap();
    // The sun is at -z in the file.
    let spots: Vec<(Vec3, Vec3)> = baked.patches.iter().flat_map(|p| p.spots.first().copied()).collect();
    let step = (spots.len() / args.places).max(1);
    let near_hatch = |at: Vec3| at.y < 1.3 && at.y > -0.9 && at.x.abs() < 2.0 && (-4.0..1.0).contains(&at.z);
    let extra: Vec<_> = spots.iter().copied().filter(|(at, _)| near_hatch(*at)).collect();
    let mut spots: Vec<_> = spots.into_iter().step_by(step).filter(|(at, _)| at.y > -2.0 && at.y < 5.0).collect();
    spots.extend(extra);
    for (name, turn, heel, brace, case) in [
        ("sun abeam", 90.0f32, 0.0f32, 0.0f32, 0),
        ("sun on the bow", 30.0, 0.0, 0.0, 0),
        ("heeled 20 degrees", 90.0, 20.0, 0.0, 0),
        ("heeled away", 90.0, -20.0, 0.0, 0),
        ("sails turned 40 degrees", 90.0, 0.0, 40.0, 0),
        ("sails forgotten", 90.0, 0.0, 0.0, 1),
        ("hatch opened after baking it closed", 90.0, 0.0, 0.0, 2),
    ] {
        let ship_from_world =
            (Quat::from_rotation_y(turn.to_radians()) * Quat::from_rotation_z(heel.to_radians())).inverse();
        let world_from_ship = ship_from_world.inverse();
        let height = args.sun_height.to_radians();
        let to_sun = ship_from_world * Vec3::new(0.0, height.sin(), -height.cos());
        let look = |along: Vec3| sky.at(world_from_ship * along) * args.nits;
        let moment = Moment { sun: to_sun, sun_lux: Vec3::from_slice(&args.sun), sky: &look };
        sails.place = Affine3A::from_rotation_y(brace.to_radians());
        let mut lamp = Lamp::new(if case == 2 { &baked_closed } else { &baked }, &ship);
        let known = if case == 1 { &nothing } else { &sails };
        let began = Instant::now();
        let mut light = lamp.light(&moment, known);
        let once = began.elapsed().as_secs_f32();
        for _ in 0..5 {
            light = lamp.light(&moment, known);
        }
        let world = World { triangles: &model.triangles, albedos: &model.albedos, bvh: &ship, sails: &sails };
        let exact = all(spots.len(), |i| world.light(spots[i].0, spots[i].1, &moment, 512, i));
        // What there is today: the sky, as if nothing was in its way.
        let today = |normal: Vec3| (0..512).map(|r| look(matte(normal, point(r, 5)))).sum::<Vec3>() / 512.0;
        println!("{name}: lit in {:.0} ms", once * 1000.0);
        let gray = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        for (part, inside, hatch) in
            [("on deck", false, false), ("below deck", true, false), ("under the hatch", true, true)]
        {
            let chosen: Vec<usize> = (0..spots.len())
                .filter(|&i| {
                    let at = spots[i].0;
                    if hatch {
                        return at.y < 1.3 && at.x.abs() < 2.0 && (-4.0..1.0).contains(&at.z) && at.y > -0.9;
                    }
                    (at.y < 1.3 && below(&ship, at)) == inside
                })
                .collect();
            let mean = chosen.iter().map(|&i| gray(exact[i])).sum::<f32>() / chosen.len() as f32;
            let off = |guess: &dyn Fn(usize) -> Vec3| {
                let mut off: Vec<f32> = chosen.iter().map(|&i| (gray(guess(i)) - gray(exact[i])) / mean).collect();
                let bias = off.iter().sum::<f32>() / off.len() as f32;
                off.iter_mut().for_each(|o| *o = o.abs());
                off.sort_by(f32::total_cmp);
                format!(
                    "{:4.0}% typical, {:4.0}% for the worst tenth, {:+4.0}% on average",
                    off[off.len() / 2] * 100.0,
                    off[off.len() * 9 / 10] * 100.0,
                    bias * 100.0
                )
            };
            println!("  {part}: {} places, mean {mean:.0} cd/m2", chosen.len());
            println!("    ours : {}", off(&|i| lamp.read(&light, spots[i].0, spots[i].1)));
            println!("    today: {}", off(&|i| today(spots[i].1)));
        }
    }
}

fn below(ship: &Bvh, at: Vec3) -> bool {
    (0..32).filter(|&i| ship.blocked(at, matte(Vec3::Y, point(i, 3)), 30.0)).count() > 24
        && [Vec3::X, Vec3::NEG_X].iter().all(|&side| ship.blocked(at, side, 12.0))
}
