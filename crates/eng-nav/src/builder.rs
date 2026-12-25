//! Procedural navmesh builders for multi-deck ships, dockside streets, and verification corridors.

use crate::error::NavError;
use crate::mesh::{DynamicBridge, FrameId, LinkKind, NavMesh, NavPoly, OffMeshLink, SurfaceKind};
use eng_core::DVec3;

/// Helper constructing a strictly CCW (viewed from `+Y`) axis-aligned horizontal quad in local XZ.
#[allow(clippy::too_many_arguments)]
pub fn quad_xz(
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    y: f64,
    surface: SurfaceKind,
    clearance_height: f64,
    deck_layer: i32,
) -> NavPoly {
    let (xmin, xmax) = if x0 < x1 { (x0, x1) } else { (x1, x0) };
    let (zmin, zmax) = if z0 < z1 { (z0, z1) } else { (z1, z0) };
    NavPoly::new(
        vec![
            DVec3::new(xmin, y, zmin),
            DVec3::new(xmin, y, zmax),
            DVec3::new(xmax, y, zmax),
            DVec3::new(xmax, y, zmin),
        ],
        surface,
        clearance_height,
        deck_layer,
    )
}

/// Well-known local-frame landmark coordinates on the procedural 3-deck vessel.
#[derive(Clone, Copy, Debug)]
pub struct MultiDeckAnchors {
    pub lower_deck_fore: DVec3,
    pub lower_deck_aft: DVec3,
    pub lower_deck_port: DVec3,
    pub lower_deck_starboard: DVec3,
    pub main_deck_bow: DVec3,
    pub main_deck_fore: DVec3,
    pub main_deck_waist_port: DVec3,
    pub main_deck_waist_starboard: DVec3,
    pub main_deck_aft: DVec3,
    pub main_deck_boarding_port: DVec3,
    pub quarterdeck_helm: DVec3,
    pub quarterdeck_port: DVec3,
    pub quarterdeck_starboard: DVec3,
    pub fore_ladder_id: u64,
    pub aft_ladder_id: u64,
    pub port_stairs_id: u64,
    pub starboard_stairs_id: u64,
}

/// Builds a validated 3-deck vessel navmesh (Lower Deck, Main Weather Deck, Quarterdeck)
/// with mast/hatch cutouts, two vertical ladders, and port/starboard upper-deck stairs.
///
/// Local frame conventions: `-Z` bow, `+Z` stern, `-X` port, `+X` starboard, `+Y` up.
pub fn build_multi_deck_vessel(frame_id: FrameId) -> Result<(NavMesh, MultiDeckAnchors), NavError> {
    let mut mesh = NavMesh::new(frame_id, "multi_deck_vessel");

    // --- Deck 0: Lower Gun Deck (y = 0.0 m, headroom 1.95 m) ---
    // 3x3 grid around central mast/capstan block [-1, 1] x [-2, 2] (8 convex quads, zero T-junctions).
    let y0 = 0.0;
    let h0 = 1.95;
    let x0_cuts = [-4.0, -1.0, 1.0, 4.0];
    let z0_cuts = [-14.0, -2.0, 2.0, 14.0];
    for ix in 0..3 {
        for iz in 0..3 {
            if ix == 1 && iz == 1 {
                continue; // Main mast & capstan obstruction.
            }
            mesh.polygons.push(quad_xz(
                x0_cuts[ix],
                x0_cuts[ix + 1],
                z0_cuts[iz],
                z0_cuts[iz + 1],
                y0,
                SurfaceKind::DeckWood,
                h0,
                0,
            ));
        }
    }

    // --- Deck 1: Main Weather Deck (y = 2.6 m, open sky headroom 10.0 m) ---
    // 3x3 grid around central cargo hatch & mast [-1.5, 1.5] x [-4.0, 3.0] + tapered 3-piece bow.
    let y1 = 2.6;
    let h1 = 10.0;
    let x1_cuts = [-4.5, -1.5, 1.5, 4.5];
    let z1_cuts = [-16.0, -4.0, 3.0, 12.0];
    for ix in 0..3 {
        for iz in 0..3 {
            if ix == 1 && iz == 1 {
                continue; // Main hatchway & mast opening.
            }
            mesh.polygons.push(quad_xz(
                x1_cuts[ix],
                x1_cuts[ix + 1],
                z1_cuts[iz],
                z1_cuts[iz + 1],
                y1,
                SurfaceKind::DeckWood,
                h1,
                1,
            ));
        }
    }
    // Tapered bow forecastle matching [-4.5, -1.5, 1.5, 4.5] at z = -16 (zero T-junctions).
    mesh.polygons.push(quad_xz(-1.5, 1.5, -20.0, -16.0, y1, SurfaceKind::DeckWood, h1, 1));
    mesh.polygons.push(NavPoly::new(
        vec![DVec3::new(-1.5, y1, -20.0), DVec3::new(-4.5, y1, -16.0), DVec3::new(-1.5, y1, -16.0)],
        SurfaceKind::DeckWood,
        h1,
        1,
    ));
    mesh.polygons.push(NavPoly::new(
        vec![DVec3::new(1.5, y1, -20.0), DVec3::new(1.5, y1, -16.0), DVec3::new(4.5, y1, -16.0)],
        SurfaceKind::DeckWood,
        h1,
        1,
    ));

    // --- Deck 2: Quarterdeck (y = 4.6 m, open sky headroom 10.0 m) ---
    // Overlaps aft main deck vertically over z in [6.0, 12.0] to exercise 3D multi-deck queries.
    let y2 = 4.6;
    let h2 = 10.0;
    for ix in 0..3 {
        mesh.polygons.push(quad_xz(x1_cuts[ix], x1_cuts[ix + 1], 6.0, 16.0, y2, SurfaceKind::DeckWood, h2, 2));
    }

    // Automatically wire all shared polygon edges.
    mesh.auto_link_neighbors(1e-3);

    // Off-mesh ladders (Lower Gun Deck <-> Main Deck) and stairs (Main Deck <-> Quarterdeck).
    let fore_ladder_bot = DVec3::new(0.0, y0, -6.0);
    let fore_ladder_top = DVec3::new(0.0, y1, -6.0);
    let aft_ladder_bot = DVec3::new(0.0, y0, 8.0);
    let aft_ladder_top = DVec3::new(0.0, y1, 8.0);
    let port_stairs_bot = DVec3::new(-3.0, y1, 4.5);
    let port_stairs_top = DVec3::new(-3.0, y2, 7.0);
    let stbd_stairs_bot = DVec3::new(3.0, y1, 4.5);
    let stbd_stairs_top = DVec3::new(3.0, y2, 7.0);

    let (p_fl_bot, _) = mesh.locate_point_local(fore_ladder_bot, 0.25).expect("fore ladder bot on lower deck");
    let (p_fl_top, _) = mesh.locate_point_local(fore_ladder_top, 0.25).expect("fore ladder top on main deck");
    let (p_al_bot, _) = mesh.locate_point_local(aft_ladder_bot, 0.25).expect("aft ladder bot on lower deck");
    let (p_al_top, _) = mesh.locate_point_local(aft_ladder_top, 0.25).expect("aft ladder top on main deck");
    let (p_ps_bot, _) = mesh.locate_point_local(port_stairs_bot, 0.25).expect("port stairs bot on main deck");
    let (p_ps_top, _) = mesh.locate_point_local(port_stairs_top, 0.25).expect("port stairs top on quarterdeck");
    let (p_ss_bot, _) = mesh.locate_point_local(stbd_stairs_bot, 0.25).expect("stbd stairs bot on main deck");
    let (p_ss_top, _) = mesh.locate_point_local(stbd_stairs_top, 0.25).expect("stbd stairs top on quarterdeck");

    mesh.off_mesh_links.push(OffMeshLink {
        id: 1,
        kind: LinkKind::Ladder,
        start_poly: p_fl_bot,
        start_pos: fore_ladder_bot,
        end_poly: p_fl_top,
        end_pos: fore_ladder_top,
        width: 0.80,
        speed_multiplier: 0.45,
        clearance_height: 1.95,
        bidirectional: true,
        cost_multiplier: 1.25,
    });
    mesh.off_mesh_links.push(OffMeshLink {
        id: 2,
        kind: LinkKind::Ladder,
        start_poly: p_al_bot,
        start_pos: aft_ladder_bot,
        end_poly: p_al_top,
        end_pos: aft_ladder_top,
        width: 0.80,
        speed_multiplier: 0.45,
        clearance_height: 1.95,
        bidirectional: true,
        cost_multiplier: 1.25,
    });
    mesh.off_mesh_links.push(OffMeshLink {
        id: 3,
        kind: LinkKind::Stairs,
        start_poly: p_ps_bot,
        start_pos: port_stairs_bot,
        end_poly: p_ps_top,
        end_pos: port_stairs_top,
        width: 1.60,
        speed_multiplier: 0.75,
        clearance_height: 3.0,
        bidirectional: true,
        cost_multiplier: 1.05,
    });
    mesh.off_mesh_links.push(OffMeshLink {
        id: 4,
        kind: LinkKind::Stairs,
        start_poly: p_ss_bot,
        start_pos: stbd_stairs_bot,
        end_poly: p_ss_top,
        end_pos: stbd_stairs_top,
        width: 1.60,
        speed_multiplier: 0.75,
        clearance_height: 3.0,
        bidirectional: true,
        cost_multiplier: 1.05,
    });

    mesh.validate()?;

    let anchors = MultiDeckAnchors {
        lower_deck_fore: DVec3::new(0.0, y0, -11.0),
        lower_deck_aft: DVec3::new(0.0, y0, 11.0),
        lower_deck_port: DVec3::new(-2.5, y0, 0.0),
        lower_deck_starboard: DVec3::new(2.5, y0, 0.0),
        main_deck_bow: DVec3::new(0.0, y1, -18.0),
        main_deck_fore: DVec3::new(0.0, y1, -10.0),
        main_deck_waist_port: DVec3::new(-3.0, y1, 0.0),
        main_deck_waist_starboard: DVec3::new(3.0, y1, 0.0),
        main_deck_aft: DVec3::new(0.0, y1, 9.5),
        main_deck_boarding_port: DVec3::new(-4.2, y1, 0.0),
        quarterdeck_helm: DVec3::new(0.0, y2, 13.5),
        quarterdeck_port: DVec3::new(-3.0, y2, 11.0),
        quarterdeck_starboard: DVec3::new(3.0, y2, 11.0),
        fore_ladder_id: 1,
        aft_ladder_id: 2,
        port_stairs_id: 3,
        starboard_stairs_id: 4,
    };

    Ok((mesh, anchors))
}

/// Well-known local-frame landmark coordinates on the procedural harbor quay & street scene.
#[derive(Clone, Copy, Debug)]
pub struct HarborAnchors {
    pub quay_berth: DVec3,
    pub quay_north: DVec3,
    pub quay_south: DVec3,
    pub plaza_center: DVec3,
    pub north_lane: DVec3,
    pub low_arch_south_courtyard: DVec3,
    pub upper_terrace: DVec3,
}

/// Builds a validated dockside stone quay, harbor street plaza, crouch-height archway shortcut,
/// and elevated stone terrace linked by stairs.
pub fn build_harbor_street(frame_id: FrameId) -> Result<(NavMesh, HarborAnchors), NavError> {
    let mut mesh = NavMesh::new(frame_id, "harbor_street");
    let y_quay = 2.4;
    let y_terrace = 4.4;

    // Consistent X/Z grid cuts for zero T-junctions:
    // X cuts: [-30, -22, -14, -7]
    // Z cuts: [-18, -6, 6, 12, 18]
    // Quay strip [-14, -7]:
    mesh.polygons.push(quad_xz(-14.0, -7.0, -18.0, -6.0, y_quay, SurfaceKind::StoneStreet, 10.0, 0));
    mesh.polygons.push(quad_xz(-14.0, -7.0, -6.0, 6.0, y_quay, SurfaceKind::StoneStreet, 10.0, 0));
    mesh.polygons.push(quad_xz(-14.0, -7.0, 6.0, 12.0, y_quay, SurfaceKind::StoneStreet, 10.0, 0));
    mesh.polygons.push(quad_xz(-14.0, -7.0, 12.0, 18.0, y_quay, SurfaceKind::StoneStreet, 10.0, 0));

    // Mid-street strip [-22, -14]:
    // North cobble lane [-18, -6]
    mesh.polygons.push(quad_xz(-22.0, -14.0, -18.0, -6.0, y_quay, SurfaceKind::Cobble, 10.0, 0));
    // Central main street [-6, 6]
    mesh.polygons.push(quad_xz(-22.0, -14.0, -6.0, 6.0, y_quay, SurfaceKind::StoneStreet, 10.0, 0));
    // Low stone archway shortcut [6, 12] (headroom 1.35 m -> requires crouch!)
    mesh.polygons.push(quad_xz(-22.0, -14.0, 6.0, 12.0, y_quay, SurfaceKind::Cobble, 1.35, 0));
    // (Skip [-22, -14] x [12, 18]: warehouse wall block, forcing south courtyard access via arch or west plaza!)

    // West plaza & courtyard strip [-30, -22]:
    // Central plaza [-6, 6]
    mesh.polygons.push(quad_xz(-30.0, -22.0, -6.0, 6.0, y_quay, SurfaceKind::StoneStreet, 10.0, 0));
    // South courtyard [6, 12] & [12, 18] (open sky)
    mesh.polygons.push(quad_xz(-30.0, -22.0, 6.0, 12.0, y_quay, SurfaceKind::Cobble, 10.0, 0));
    mesh.polygons.push(quad_xz(-30.0, -22.0, 12.0, 18.0, y_quay, SurfaceKind::Cobble, 10.0, 0));

    // Elevated upper terrace [-30, -22] x [-18, -8] at y = 4.4 m (linked to North Lane via stairs).
    mesh.polygons.push(quad_xz(-30.0, -22.0, -18.0, -8.0, y_terrace, SurfaceKind::StoneStreet, 10.0, 1));

    mesh.auto_link_neighbors(1e-3);

    let stairs_bot = DVec3::new(-21.0, y_quay, -12.0);
    let stairs_top = DVec3::new(-23.0, y_terrace, -12.0);
    let (p_bot, _) = mesh.locate_point_local(stairs_bot, 0.25).expect("harbor stairs bot");
    let (p_top, _) = mesh.locate_point_local(stairs_top, 0.25).expect("harbor stairs top");

    mesh.off_mesh_links.push(OffMeshLink {
        id: 101,
        kind: LinkKind::Stairs,
        start_poly: p_bot,
        start_pos: stairs_bot,
        end_poly: p_top,
        end_pos: stairs_top,
        width: 2.0,
        speed_multiplier: 0.78,
        clearance_height: 4.0,
        bidirectional: true,
        cost_multiplier: 1.05,
    });

    mesh.validate()?;

    let anchors = HarborAnchors {
        quay_berth: DVec3::new(-7.3, y_quay, 0.0),
        quay_north: DVec3::new(-10.5, y_quay, -14.0),
        quay_south: DVec3::new(-10.5, y_quay, 15.0),
        plaza_center: DVec3::new(-26.0, y_quay, 0.0),
        north_lane: DVec3::new(-18.0, y_quay, -12.0),
        low_arch_south_courtyard: DVec3::new(-26.0, y_quay, 14.0),
        upper_terrace: DVec3::new(-26.0, y_terrace, -13.0),
    };

    Ok((mesh, anchors))
}

/// Creates a validated [`DynamicBridge`] gangplank connecting the vessel's port boarding portal to
/// the harbor quay berth.
#[allow(clippy::too_many_arguments)]
pub fn connect_gangplank(
    bridge_id: u64,
    vessel_frame: FrameId,
    vessel_mesh: &NavMesh,
    vessel_anchors: &MultiDeckAnchors,
    harbor_frame: FrameId,
    harbor_mesh: &NavMesh,
    harbor_anchors: &HarborAnchors,
    max_span_m: f64,
) -> Result<DynamicBridge, NavError> {
    let (poly_a, pos_a) = vessel_mesh
        .locate_point_local(vessel_anchors.main_deck_boarding_port, 0.5)
        .ok_or_else(|| NavError::invalid_config("vessel_anchors", "boarding portal not on vessel mesh"))?;
    let (poly_b, pos_b) = harbor_mesh
        .locate_point_local(harbor_anchors.quay_berth, 0.5)
        .ok_or_else(|| NavError::invalid_config("harbor_anchors", "quay berth not on harbor mesh"))?;

    let bridge = DynamicBridge {
        id: bridge_id,
        kind: LinkKind::Gangplank,
        frame_a: vessel_frame,
        poly_a,
        local_pos_a: pos_a,
        frame_b: harbor_frame,
        poly_b,
        local_pos_b: pos_b,
        max_span_m,
        max_vertical_diff_m: 1.5,
        max_relative_speed_mps: 2.0,
        width: 1.6,
        speed_multiplier: 0.80,
        clearance_height: 4.0,
        bidirectional: true,
        cost_multiplier: 1.1,
    };
    bridge.validate()?;
    Ok(bridge)
}

/// Builds a clean L-shaped corridor navmesh around an inner 90° corner at `(10.0, 0.0, 4.0)`.
///
/// Layout:
/// - Horizontal arm: `x in [0, 10]`, `z in [0, 4]`
/// - Corner square: `x in [10, 14]`, `z in [0, 4]`
/// - Vertical arm: `x in [10, 14]`, `z in [4, 14]`
///
/// The obstacle occupies `[0, 10] x [4, 14]`, so the shortest Euclidean path from `(1, 0, 2)` to
/// `(12, 0, 13)` MUST hug the exact inner corner vertex `(10, 0, 4)`.
pub fn build_l_corridor_mesh(frame_id: FrameId) -> Result<NavMesh, NavError> {
    let mut mesh = NavMesh::new(frame_id, "l_corridor");
    mesh.polygons.push(quad_xz(0.0, 10.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.polygons.push(quad_xz(10.0, 14.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.polygons.push(quad_xz(10.0, 14.0, 4.0, 14.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.auto_link_neighbors(1e-3);
    mesh.validate()?;
    Ok(mesh)
}

/// Builds an S-shaped two-corner corridor for multi-turn SSFA optimality testing.
///
/// Inner corners are at `(8.0, 0.0, 4.0)` and `(12.0, 0.0, 10.0)`.
pub fn build_s_corridor_mesh(frame_id: FrameId) -> Result<NavMesh, NavError> {
    let mut mesh = NavMesh::new(frame_id, "s_corridor");
    // Arm 1: [0, 8] x [0, 4]
    mesh.polygons.push(quad_xz(0.0, 8.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    // Corner 1: [8, 12] x [0, 4]
    mesh.polygons.push(quad_xz(8.0, 12.0, 0.0, 4.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    // Middle vertical: [8, 12] x [4, 10]
    mesh.polygons.push(quad_xz(8.0, 12.0, 4.0, 10.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    // Corner 2: [8, 12] x [10, 14]
    mesh.polygons.push(quad_xz(8.0, 12.0, 10.0, 14.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    // Arm 2: [12, 20] x [10, 14]
    mesh.polygons.push(quad_xz(12.0, 20.0, 10.0, 14.0, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    mesh.auto_link_neighbors(1e-3);
    mesh.validate()?;
    Ok(mesh)
}

/// Builds a clean rectangular corridor/hallway subdivided into `segments` convex quads along X.
pub fn build_hallway_mesh(
    frame_id: FrameId,
    length_x: f64,
    width_z: f64,
    segments: usize,
    surface: SurfaceKind,
) -> Result<NavMesh, NavError> {
    if !length_x.is_finite() || length_x <= 0.0 || !width_z.is_finite() || width_z <= 0.0 || segments == 0 {
        return Err(NavError::invalid_config("build_hallway_mesh", "length, width, and segments must be > 0"));
    }
    let mut mesh = NavMesh::new(frame_id, "hallway");
    let half_w = 0.5 * width_z;
    let dx = length_x / (segments as f64);
    for i in 0..segments {
        let x0 = (i as f64) * dx;
        let x1 = ((i + 1) as f64) * dx;
        mesh.polygons.push(quad_xz(x0, x1, -half_w, half_w, 0.0, surface, 4.0, 0));
    }
    mesh.auto_link_neighbors(1e-3);
    mesh.validate()?;
    Ok(mesh)
}
