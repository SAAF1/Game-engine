//! The parts of the test for a real graphics card. All of them compare with the highest quality as players get it.

use super::*;
use crate::{
    bench::Part,
    water::{Newer, SeaPiece},
};

/// The people's detail levels as they were before there was one for the middle distance. That one is never seen.
const EARLIER_LEVELS: &[f32] = &[0.9, 0.65, 0.25, f32::INFINITY];

/// The first pieces that [`Part::M`] takes away.
fn up_to(count: usize) -> u32 {
    use SeaPiece::*;
    let order = [Foam, Wakes, Noise, Ripples, Hulls, Mirror, Shine, Shore, Shadows, Sky, Light, Air, Color];
    order[..count].iter().fold(0, |all, piece| all | piece.bit())
}

/// The loose water with its last passes left out.
fn without_passes(passes_less: u8) -> Option<LooseWater> {
    Some(LooseWater { passes_less, ..LooseWater::drawn(true) })
}

/// Every level but the last is only for things larger than the picture.
const COARSEST: &[f32] = &[f32::INFINITY, f32::INFINITY, f32::INFINITY, f32::INFINITY];
/// Far too little for a picture. 256 x 144 of 2560 x 1440.
const TINY: f32 = 0.1;

pub(super) fn lines(part: Part, everything: Change) -> Vec<Change> {
    type Turn = fn(&mut Change);
    let earlier: Turn = |change| {
        change.share = 1.0;
        (change.without_coarsest, change.limits) = (2, EARLIER_LEVELS);
        change.surface_noise = SurfaceNoise::WorkedOut;
        change.shaded_at_once = true;
        change.overhead = OverheadLight::Shadowed;
        change.sea = SeaWork { rays: true, traced_twice: true, added_up: true, added_up_per_pixel: true, ..change.sea };
    };
    let everything = match part {
        Part::P => Change { name: "everything on a tiny picture", share: TINY, ..everything },
        Part::Q => Change { name: "everything, one ship", ships: Some(1), ..everything },
        Part::C | Part::E | Part::V => Change { overhead: OverheadLight::Shadowed, ..everything },
        Part::I => Change { loose: Some(LooseWater::drawn(true)), ..everything },
        _ => everything,
    };
    let lines: Vec<(&'static str, Turn)> = match part {
        // Below zero is what the new way saves.
        Part::A => vec![
            ("all as before tonight", earlier),
            ("every pixel drawn, not 44%", |change| change.share = 1.0),
            ("without light men and far men, also in shadows", |change| change.without_coarsest = 2),
            ("without far men, also in shadows", |change| change.without_coarsest = 1),
            ("without the men for the middle distance", |change| change.limits = EARLIER_LEVELS),
            ("surface noise read once for each size", |change| change.surface_noise = SurfaceNoise::OneBySize),
            ("surface noise worked out, not stored", |change| change.surface_noise = SurfaceNoise::WorkedOut),
            ("corner shading in three directions, not one", |change| change.shaded_at_once = true),
            ("rays to the sea, no mesh", |change| change.sea.rays = true),
            ("waves added up in each picture, not kept", |change| change.sea.added_up = true),
        ],
        Part::B => vec![
            ("without shadows", |change| change.without.shadows = true),
            ("without the sea", |change| change.without_sea = true),
            ("without people", |change| change.people = Some(0)),
            ("without the mirror", |change| change.mirror = Some(false)),
            ("without corner shading", |change| change.without.occlusion = true),
            ("corner shading on sea and sky too", |change| change.without.dry_corners = true),
            ("without haze", |change| change.without.haze = true),
            ("haze also where nobody sees it", |change| change.without.sparing_haze = true),
            ("without sunbeams", |change| change.without.beams = true),
            ("without rain", |change| change.without.rain = true),
            ("without the grey of far rain", |change| change.without.rain_veil = true),
            ("without drops in the air and their splashes", |change| change.without.rain_drops = true),
            ("without rings of drops on the sea and on wet things", |change| change.without.rain_rings = true),
            ("without the wet deck's mirror", |change| change.without.wet_mirror = true),
            ("without glow", |change| change.without.glow = true),
            ("without the ships' ropes", |change| change.without_ropes = true),
            ("without surface noise", |change| change.surface_noise = SurfaceNoise::Constant),
            ("surface noise read once for each size", |change| change.surface_noise = SurfaceNoise::OneBySize),
            ("the 44% alone, nothing built up to full size, simpler corner shading", |change| {
                let small = |side: u32| (side as f32 * change.share).round() as u32;
                change.size = (small(change.size.0), small(change.size.1));
                change.without.smoothing = true;
            }),
        ],
        Part::C => vec![
            ("without shadows", |change| change.without.shadows = true),
            ("nothing in the near map (to 14 m)", |change| change.without_maps = 1),
            ("nothing in the middle map (to about 53 m)", |change| change.without_maps = 2),
            ("nothing in the far map (to 200 m)", |change| change.without_maps = 4),
            ("nothing in any map, but maps read as usual", |change| change.without_maps = 7),
            ("no shadows of people", |change| change.unshadowed = Some(Casters::People)),
            ("no shadows of ships and ropes", |change| change.unshadowed = Some(Casters::Ships)),
            ("no shadows of anything else", |change| change.unshadowed = Some(Casters::Others)),
            ("maps 4096 wide, not 2048", |change| change.map_size = Some(4096)),
            ("maps 1024 wide, not 2048", |change| change.map_size = Some(1024)),
            ("one shadow sample a pixel, not eight", |change| change.one_shadow_sample = true),
        ],
        Part::D => vec![
            ("1920 x 1080", |change| change.size = (1920, 1080)),
            ("1280 x 720", |change| change.size = (1280, 720)),
            ("1 man", |change| change.people = Some(1)),
            ("100 men", |change| change.people = Some(100)),
            ("200 men", |change| change.people = Some(200)),
            ("1 ship", |change| change.ships = Some(1)),
            ("2 ships", |change| change.ships = Some(2)),
            ("2 ships and 100 men", |change| (change.ships, change.people) = (Some(2), Some(100))),
        ],
        Part::E => vec![
            ("only what can cast into a map's part of the view", |change| {
                change.less_in_shadows.only_where_seen = true
            }),
            ("the lightest men in the near map too", |change| change.less_in_shadows.light_people = true),
            ("nothing smaller than three dots", |change| change.less_in_shadows.no_crumbs = true),
            ("all three", |change| {
                change.less_in_shadows = LessInShadows { only_where_seen: true, light_people: true, no_crumbs: true };
            }),
            ("without shadows", |change| change.without.shadows = true),
        ],
        Part::F => vec![
            ("33% drawn, not 44%", |change| change.share = 0.577),
            ("25% drawn, not 44%", |change| change.share = 0.5),
            ("with the empty pass", |change| change.skip_empty_pass = false),
            ("four corner shading samples, not six", |change| change.fewer_corner_samples = true),
            ("all: 25%, no empty pass, four samples", |change| {
                (change.share, change.skip_empty_pass, change.fewer_corner_samples) = (0.5, true, true);
            }),
        ],
        Part::H => vec![
            ("all bones for each mesh of a man (below zero is what only his own save)", |change| {
                change.bones = Bones::All;
            }),
            ("men behind planks move too (below zero is what leaving them out saves)", |change| {
                change.crowd = Crowd::BehindPlanksToo;
            }),
            ("meshes of men nobody sees kept up to date (below zero is what putting them aside saves)", |change| {
                change.crowd = Crowd::HiddenUpToDate;
            }),
            ("men too small to tell move in every picture too (below zero is what turns save)", |change| {
                change.crowd = Crowd::SmallToo;
            }),
            ("every man kept up to date, seen or not", |change| change.crowd = Crowd::AllUpToDate),
            ("without men", |change| change.people = Some(0)),
            ("100 men", |change| change.people = Some(100)),
            ("1280 x 720", |change| change.size = (1280, 720)),
        ],
        Part::J => vec![
            ("rays to the sea, no mesh", |change| change.sea.rays = true),
            ("rays to the sea, never a second look", |change| {
                (change.sea.rays, change.sea.without_second_look) = (true, true);
            }),
            ("waves standing still", |change| change.sea.frozen = true),
            ("waves added up for each pixel", |change| change.sea.added_up_per_pixel = true),
            ("without the sea", |change| change.without_sea = true),
        ],
        Part::K => vec![
            ("rays to the sea, no mesh", |change| change.sea.rays = true),
            ("without the sea", |change| change.without_sea = true),
        ],
        Part::P => vec![
            ("the usual size (below zero is what pixels cost)", |change| change.share = DrawnShare::BUILT_UP.0),
            ("without ships", |change| change.ships = Some(0)),
            ("without men", |change| change.people = Some(0)),
            ("without the sea", |change| change.without_sea = true),
            ("without ropes", |change| change.without_ropes = true),
            ("small things and men as coarse as they get", |change| change.limits = COARSEST),
            ("without corner shading and its depth pass", |change| change.without.occlusion = true),
            ("without shadows", |change| change.without.shadows = true),
        ],
        Part::Q => vec![
            ("without ships", |change| change.ships = Some(0)),
            ("without the sky", |change| change.without_sky = true),
            ("without the wet film", |change| change.without_overlay = Some(Overlay::Film)),
            ("without spray", |change| change.without_overlay = Some(Overlay::Spray)),
            ("without surface noise", |change| change.surface_noise = SurfaceNoise::Constant),
            ("without corner shading", |change| change.without.occlusion = true),
            ("one shadow sample a pixel, not eight", |change| change.one_shadow_sample = true),
            ("without sky light", |change| change.without.sky_light = true),
        ],
        Part::U => vec![
            ("without water on deck", |change| change.without_overlay = Some(Overlay::Aboard)),
            ("without the wet film on hulls", |change| change.without_overlay = Some(Overlay::Film)),
            ("without spray", |change| change.without_overlay = Some(Overlay::Spray)),
            ("water without wakes", |change| change.sea.without = SeaPiece::Wakes.bit()),
            ("water without foam's pattern", |change| change.sea.without = SeaPiece::Foam.bit()),
            ("every pixel looks at all wet places", |change| change.places = PlacesSeen::All),
            ("without wet places", |change| change.places = PlacesSeen::None),
        ],
        Part::N | Part::W | Part::V => vec![
            ("without rain", |change| change.without.rain = true),
            ("without what wet things mirror", |change| change.without.wet_mirror = true),
            ("three rays for that, not one", |change| change.without.one_mirror_ray = true),
            ("without haze", |change| change.without.haze = true),
            ("without glow", |change| change.without.glow = true),
            ("without tones", |change| change.without_tones = true),
            ("without sharpness and grain", |change| change.without.finish = true),
        ],
        Part::S => vec![
            ("glow and tones while joining", |change| change.last_steps = LastSteps::InJoin),
            ("the same, and sharpness straight to the screen", |change| change.last_steps = LastSteps::ToScreen),
            ("joined pictures without what earlier ones hold", |change| change.join = JoinWork::Afresh),
            ("small pictures stretched, not joined", |change| change.join = JoinWork::Stretched),
            ("without any of these", |change| {
                (change.without.haze, change.without.glow, change.without.finish) = (true, true, true);
                (change.without.rain, change.without.wet_mirror) = (true, true);
                (change.without_tones, change.skip_empty_pass) = (true, true);
            }),
            ("the same, and nothing built up to full size", |change| {
                let small = |side: u32| (side as f32 * change.share).round() as u32;
                change.size = (small(change.size.0), small(change.size.1));
                (change.without.haze, change.without.glow, change.without.finish) = (true, true, true);
                (change.without.rain, change.without.wet_mirror) = (true, true);
                (change.without_tones, change.without.smoothing) = (true, true);
            }),
        ],
        Part::T => vec![
            ("without rain", |change| change.without.rain = true),
            ("without the grey of far rain", |change| change.without.rain_veil = true),
            ("without drops in the air and their splashes", |change| change.without.rain_drops = true),
            ("small pictures stretched, not joined", |change| change.join = JoinWork::Stretched),
        ],
        // Below zero is what the new way saves.
        Part::R => vec![
            ("the sea's triangles in whole rings, not strips", |change| change.sea.whole_rings = true),
            ("the models' triangles as in their files", |change| change.triangles = TriangleOrder::AsInFile),
            ("a beach's water drawn in the depth pass too", |change| change.sea.beach_twice = true),
            ("shallow water looked for all over the sea", |change| change.sea.shore_everywhere = true),
            ("all of these as before", |change| {
                (change.sea.whole_rings, change.sea.beach_twice, change.sea.shore_everywhere) = (true, true, true);
                change.triangles = TriangleOrder::AsInFile;
            }),
        ],
        // Below zero is what the new way saves.
        Part::X => vec![
            ("the card groups what is drawn, as before", |change| change.grouping = Grouping::ByCard),
            ("the sea's far points closer together, as before", |change| change.sea.fine_points = true),
            ("these two as before", |change| {
                (change.grouping, change.sea.fine_points) = (Grouping::ByCard, true);
            }),
            ("joints of men nobody sees in Bevy's way, as before", |change| change.crowd = Crowd::JointsInTheWay),
            ("men of whom a few dots show through a port, as before", |change| change.crowd = Crowd::ThroughAnyGap),
            ("men's coarser levels at the size in their files, as before", |change| change.coarser_men = 1.0),
            // Not the normal way: above zero is what each would save.
            ("glow of half the height", |change| change.half_glow = true),
            ("without shadows", |change| change.without.shadows = true),
            ("without the people", |change| change.people = Some(0)),
        ],
        // Trials, not the normal way: above zero is what each would save.
        Part::Far => vec![
            ("men beyond 15 m stand still, coarsest level", |change| change.crowd = Crowd::FarStandStill),
            ("without men beyond 15 m", |change| change.crowd = Crowd::OnlyNear),
            ("without the people", |change| change.people = Some(0)),
            ("fewer dots", |change| change.share = 0.5625),
        ],
        Part::O => vec![
            ("a color for every triangle of the sea", |change| change.sea.color_on_mesh = true),
            ("the coarse mesh at a shore", |change| change.sea.coarse_shore = true),
            ("not in the depth pass", |change| change.sea.without = SeaPiece::Depth.bit()),
            ("without holes", |change| change.sea_keeps_pixels = true),
            ("waves standing still", |change| change.sea.frozen = true),
            ("one color", |change| change.sea.without = SeaPiece::Color.bit()),
            ("without the sea", |change| change.without_sea = true),
        ],
        Part::I => vec![
            ("its skin also where there is none", |change| {
                change.loose = Some(LooseWater { everywhere: true, ..LooseWater::drawn(true) });
            }),
            ("its beads at a third of the size", |change| {
                change.loose = Some(LooseWater { coarser: true, ..LooseWater::drawn(true) });
            }),
            ("froth with every ripple and sails in it, as before", |change| {
                change.loose = Some(LooseWater { froth_in_full: true, ..LooseWater::drawn(true) });
            }),
            ("without what it wets", |change| {
                change.loose = Some(LooseWater { wets_nothing: true, ..LooseWater::drawn(true) });
            }),
            ("without murk where it runs and a line at its edge", |change| {
                change.loose = Some(LooseWater::drawn(true).as_before(&[Newer::Edges]));
            }),
            ("falling water that falls apart, as before", |change| {
                change.loose = Some(LooseWater::drawn(true).as_before(&[Newer::Falls]));
            }),
            ("water that still runs together has a level, as before", |change| {
                change.loose = Some(LooseWater::drawn(true).as_before(&[Newer::Rests]));
            }),
            ("smooth water evened out too, as before", |change| {
                change.loose = Some(LooseWater::drawn(true).as_before(&[Newer::Smooth]));
            }),
            // Each leaves out one more, so what it adds to the line before is what that pass takes.
            ("without its drops", |change| change.loose = without_passes(1)),
            ("and without its color", |change| change.loose = without_passes(2)),
            ("and without evening it out", |change| change.loose = without_passes(3)),
            ("and without the beads added up", |change| change.loose = without_passes(4)),
            ("and without its front and the copy of the scene", |change| change.loose = without_passes(5)),
            ("and without moving its beads", |change| change.loose = without_passes(6)),
            ("splashes on whole cards, as before", |change| change.whole_cards = true),
            ("without splashes and spray of waves", |change| change.without_splashes = true),
            ("without the sea", |change| change.without_sea = true),
            // The old guess is measured by a run of its own at the same moments.
        ],
        Part::Smoke => vec![
            ("without smoke", |change| change.smoke.none = true),
            ("as many puffs far away and later on as near and at first", |change| change.smoke.every_puff = true),
            ("smoke that keeps no light off itself", |change| change.smoke.no_shadows = true),
        ],
        Part::Rooms => vec![
            ("without light for rooms", |change| change.without_rooms = true),
            ("light for rooms worked out for each dot", |change| change.room_work = RoomWork::EachDot),
            ("light for rooms worked out for one dot of nine", |change| change.room_work = RoomWork::Ninth),
            ("without corner shading", |change| change.without.occlusion = true),
        ],
        Part::Air => vec![
            ("without light for rooms", |change| change.without_rooms = true),
            ("light for rooms worked out for one dot of nine", |change| change.room_work = RoomWork::Ninth),
            ("shadows of lamps kept longer", |change| change.lamp_shadows_longer = true),
            ("fewer dots", |change| change.share = 0.5625),
            ("without sunbeams, the glow around lamps and dust", |change| change.without.beams = true),
            ("without banks of fog", |change| change.without.fog = true),
            ("without shadows of clouds", |change| change.without.cloud_shadows = true),
            ("without the sea", |change| change.without_sea = true),
            ("without lamps", |change| change.without.lamps = true),
            ("without loose water", |change| change.loose = without_passes(6)),
            ("larger boxes to find the room in", |change| change.larger_boxes = 2.0),
            ("without what the walls of the lower deck hide", |change| {
                change.only_named = Some("below");
                (change.without_sea, change.without_splashes, change.people) = (true, true, Some(0));
                change.loose = without_passes(6);
            }),
            ("without rain", |change| change.without.rain = true),
            ("without all of these but the two waters", |change| {
                change.without_rooms = true;
                let without = &mut change.without;
                (without.beams, without.fog, without.cloud_shadows) = (true, true, true);
                (without.moving_sky, without.lamps, without.rain) = (true, true, true);
            }),
            ("without corner shading", |change| change.without.occlusion = true),
            ("without shadows", |change| change.without.shadows = true),
        ],
        // Never drawn with a scene.
        Part::Y | Part::Z => vec![],
        Part::L => vec![
            ("without the sea", |change| change.without_sea = true),
            ("water of one color", |change| change.sea.without = SeaPiece::Color.bit()),
            ("water without any light", |change| change.sea.without = SeaPiece::Light.bit()),
            ("water without the mirrored sky", |change| change.sea.without = SeaPiece::Sky.bit()),
            ("water without shadows on it", |change| change.sea.without = SeaPiece::Shadows.bit()),
            ("water without mirrored ships", |change| change.sea.without = SeaPiece::Mirror.bit()),
            ("water without small waves", |change| change.sea.without = SeaPiece::Ripples.bit()),
            ("water without foam's pattern", |change| change.sea.without = SeaPiece::Foam.bit()),
            ("water with foam of one age", |change| change.sea.without = SeaPiece::Ages.bit()),
            ("water without wakes", |change| change.sea.without = SeaPiece::Wakes.bit()),
            ("water without gusts and ragged foam at hulls", |change| change.sea.without = SeaPiece::Noise.bit()),
            ("water without the finest ripples near the eye", |change| change.sea.without = SeaPiece::Finest.bit()),
            ("water without the sun in single points", |change| change.sea.without = SeaPiece::Glints.bit()),
            ("water that isn't left out inside ships", |change| change.sea.without = SeaPiece::Hulls.bit()),
            ("water without shine through crests", |change| change.sea.without = SeaPiece::Shine.bit()),
            ("with the whole of each wake looked at", |change| change.sea.whole_wakes = true),
            ("water without air before it", |change| change.sea.without = SeaPiece::Air.bit()),
            ("waves standing still", |change| change.sea.frozen = true),
            ("without corner shading", |change| change.without.occlusion = true),
        ],
        // Five lines last as long as one ride does, and the third to the fifth meet the ship near a beach.
        Part::G => vec![
            ("the beach's waves worked out in full each time", |change| change.sea.without = SeaPiece::SwashOnce.bit()),
            ("slopes at the beach from two more places", |change| change.sea.without = SeaPiece::BeachSlopes.bit()),
            ("all water near the eye at the beach over the ground", |change| {
                change.sea.without = SeaPiece::CalmNear.bit()
            }),
            ("all water at the beach over the ground", |change| change.sea.without = SeaPiece::DeepShore.bit()),
            ("triangles over the ground, but no pixels", |change| change.sea.without = SeaPiece::BeachPixels.bit()),
        ],
        Part::M => vec![
            ("water without foam", |change| change.sea.without = up_to(1)),
            ("and without wakes", |change| change.sea.without = up_to(2)),
            ("and without gusts and ragged foam", |change| change.sea.without = up_to(3)),
            ("and without small waves", |change| change.sea.without = up_to(4)),
            ("and not left out inside ships", |change| change.sea.without = up_to(5)),
            ("and without mirrored ships", |change| change.sea.without = up_to(6)),
            ("and without shine and shore", |change| change.sea.without = up_to(8)),
            ("and without shadows", |change| change.sea.without = up_to(9)),
            ("and without the mirrored sky", |change| change.sea.without = up_to(10)),
            ("and without any light and air", |change| change.sea.without = up_to(12)),
            ("only one color", |change| change.sea.without = up_to(13)),
            ("without the sea", |change| change.without_sea = true),
        ],
    };
    let change = |(name, turn): (&'static str, Turn)| {
        let mut change = Change { name, ..everything };
        turn(&mut change);
        change
    };
    std::iter::once(everything).chain(lines.into_iter().map(change)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::ValueEnum;

    #[test]
    fn every_line_of_a_part_changes_something() {
        for part in Part::value_variants() {
            let costs = Costs { size: (2560, 1440), minutes: 5.0, only: "", part: Some(*part) };
            let lines = changes(Kind::Costs(costs));
            let share = if *part == Part::P { TINY } else { DrawnShare::BUILT_UP.0 };
            assert_eq!(lines[0].share, share, "compared with what players get");
            for (i, line) in lines.iter().enumerate() {
                let same = |other: &Change| Change { name: "", ..*line } == Change { name: "", ..*other };
                assert!(!lines[..i].iter().any(same), "{}", line.name);
            }
        }
    }
}
