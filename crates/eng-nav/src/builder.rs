//! Procedural navmesh builders for multi-deck vessels, dockside streets, and verification corridors.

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
    let verts = vec![
        DVec3::new(xmin, y, zmin),
        DVec3::new(xmin, y, zmax),
        DVec3::new(xmax, y, zmax),
        DVec3::new(xmax, y, zmin),
    ];
    NavPoly::new(verts, surface, clearance_height, deck_layer)
}

fn push_link(mesh: &mut NavMesh, id: u64, kind: LinkKind, start_pos: DVec3, end_pos: DVec3, spec: [f64; 4]) {
    let (start_poly, _) = mesh.locate_point_local(start_pos, 0.25).expect("link start on mesh");
    let (end_poly, _) = mesh.locate_point_local(end_pos, 0.25).expect("link end on mesh");
    let [width, speed_multiplier, clearance_height, cost_multiplier] = spec;
    mesh.off_mesh_links.push(OffMeshLink {
        id,
        kind,
        start_poly,
        start_pos,
        end_poly,
        end_pos,
        width,
        speed_multiplier,
        clearance_height,
        bidirectional: true,
        cost_multiplier,
    });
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

/// Builds a validated 3-deck vessel navmesh (Lower Deck, Main Weather Deck, Quarterdeck).
pub fn build_multi_deck_vessel(frame_id: FrameId) -> Result<(NavMesh, MultiDeckAnchors), NavError> {
    let mut mesh = NavMesh::new(frame_id, "multi_deck_vessel");
    let (y0, y1, y2) = (0.0, 2.6, 4.6);
    let wood = SurfaceKind::DeckWood;

    // Deck 0 (Lower) and Deck 1 (Main): 3x3 grids around central mast/hatch hole.
    for (xc, zc, y, h, layer) in [
        ([-4.0, -1.0, 1.0, 4.0], [-14.0, -2.0, 2.0, 14.0], y0, 1.95, 0),
        ([-4.5, -1.5, 1.5, 4.5], [-16.0, -4.0, 3.0, 12.0], y1, 10.0, 1),
    ] {
        for ix in 0..3 {
            for iz in 0..3 {
                if !(ix == 1 && iz == 1) {
                    mesh.polygons.push(quad_xz(xc[ix], xc[ix + 1], zc[iz], zc[iz + 1], y, wood, h, layer));
                }
            }
        }
    }

    // Tapered 3-piece bow forecastle + overlapping Deck 2 (Quarterdeck).
    mesh.polygons.push(quad_xz(-1.5, 1.5, -20.0, -16.0, y1, wood, 10.0, 1));
    for verts in [
        vec![DVec3::new(-1.5, y1, -20.0), DVec3::new(-4.5, y1, -16.0), DVec3::new(-1.5, y1, -16.0)],
        vec![DVec3::new(1.5, y1, -20.0), DVec3::new(1.5, y1, -16.0), DVec3::new(4.5, y1, -16.0)],
    ] {
        mesh.polygons.push(NavPoly::new(verts, wood, 10.0, 1));
    }
    let x1 = [-4.5, -1.5, 1.5, 4.5];
    for ix in 0..3 {
        mesh.polygons.push(quad_xz(x1[ix], x1[ix + 1], 6.0, 16.0, y2, wood, 10.0, 2));
    }

    mesh.auto_link_neighbors(1e-3);
    let ladder = [0.80, 0.45, 1.95, 1.25];
    let stairs = [1.60, 0.75, 3.0, 1.05];
    push_link(&mut mesh, 1, LinkKind::Ladder, DVec3::new(0.0, y0, -6.0), DVec3::new(0.0, y1, -6.0), ladder);
    push_link(&mut mesh, 2, LinkKind::Ladder, DVec3::new(0.0, y0, 8.0), DVec3::new(0.0, y1, 8.0), ladder);
    push_link(&mut mesh, 3, LinkKind::Stairs, DVec3::new(-3.0, y1, 4.5), DVec3::new(-3.0, y2, 7.0), stairs);
    push_link(&mut mesh, 4, LinkKind::Stairs, DVec3::new(3.0, y1, 4.5), DVec3::new(3.0, y2, 7.0), stairs);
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

/// Builds a validated dockside quay, street plaza, crouch-height archway shortcut, and elevated terrace.
pub fn build_harbor_street(frame_id: FrameId) -> Result<(NavMesh, HarborAnchors), NavError> {
    let mut mesh = NavMesh::new(frame_id, "harbor_street");
    let (yq, yt) = (2.4, 4.4);
    let (stone, cobble) = (SurfaceKind::StoneStreet, SurfaceKind::Cobble);

    // Quay strip, mid-street strip (with 1.35 m crouch archway at [6,12]), west plaza/courtyard, upper terrace.
    let specs: [([f64; 4], f64, SurfaceKind, f64, i32); 11] = [
        ([-14.0, -7.0, -18.0, -6.0], yq, stone, 10.0, 0),
        ([-14.0, -7.0, -6.0, 6.0], yq, stone, 10.0, 0),
        ([-14.0, -7.0, 6.0, 12.0], yq, stone, 10.0, 0),
        ([-14.0, -7.0, 12.0, 18.0], yq, stone, 10.0, 0),
        ([-22.0, -14.0, -18.0, -6.0], yq, cobble, 10.0, 0),
        ([-22.0, -14.0, -6.0, 6.0], yq, stone, 10.0, 0),
        ([-22.0, -14.0, 6.0, 12.0], yq, cobble, 1.35, 0),
        ([-30.0, -22.0, -6.0, 6.0], yq, stone, 10.0, 0),
        ([-30.0, -22.0, 6.0, 12.0], yq, cobble, 10.0, 0),
        ([-30.0, -22.0, 12.0, 18.0], yq, cobble, 10.0, 0),
        ([-30.0, -22.0, -18.0, -8.0], yt, stone, 10.0, 1),
    ];
    for ([x0, x1, z0, z1], y, surf, h, layer) in specs {
        mesh.polygons.push(quad_xz(x0, x1, z0, z1, y, surf, h, layer));
    }

    mesh.auto_link_neighbors(1e-3);
    push_link(
        &mut mesh,
        101,
        LinkKind::Stairs,
        DVec3::new(-21.0, yq, -12.0),
        DVec3::new(-23.0, yt, -12.0),
        [2.0, 0.78, 4.0, 1.05],
    );
    mesh.validate()?;

    let anchors = HarborAnchors {
        quay_berth: DVec3::new(-7.3, yq, 0.0),
        quay_north: DVec3::new(-10.5, yq, -14.0),
        quay_south: DVec3::new(-10.5, yq, 15.0),
        plaza_center: DVec3::new(-26.0, yq, 0.0),
        north_lane: DVec3::new(-18.0, yq, -12.0),
        low_arch_south_courtyard: DVec3::new(-26.0, yq, 14.0),
        upper_terrace: DVec3::new(-26.0, yt, -13.0),
    };
    Ok((mesh, anchors))
}

/// Creates a validated [`DynamicBridge`] gangplank connecting the vessel boarding portal to the quay berth.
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
    let (poly_a, local_pos_a) = vessel_mesh
        .locate_point_local(vessel_anchors.main_deck_boarding_port, 0.5)
        .ok_or_else(|| NavError::invalid_config("vessel_anchors", "boarding portal not on vessel mesh"))?;
    let (poly_b, local_pos_b) = harbor_mesh
        .locate_point_local(harbor_anchors.quay_berth, 0.5)
        .ok_or_else(|| NavError::invalid_config("harbor_anchors", "quay berth not on harbor mesh"))?;
    let bridge = DynamicBridge {
        id: bridge_id,
        kind: LinkKind::Gangplank,
        frame_a: vessel_frame,
        poly_a,
        local_pos_a,
        frame_b: harbor_frame,
        poly_b,
        local_pos_b,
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

fn build_corridor_boxes(frame_id: FrameId, name: &str, boxes: &[[f64; 4]]) -> Result<NavMesh, NavError> {
    let mut mesh = NavMesh::new(frame_id, name);
    for &[x0, x1, z0, z1] in boxes {
        mesh.polygons.push(quad_xz(x0, x1, z0, z1, 0.0, SurfaceKind::StoneStreet, 4.0, 0));
    }
    mesh.auto_link_neighbors(1e-3);
    mesh.validate()?;
    Ok(mesh)
}

/// Builds an L-shaped corridor navmesh around an inner 90 deg corner at `(10.0, 0.0, 4.0)`.
pub fn build_l_corridor_mesh(frame_id: FrameId) -> Result<NavMesh, NavError> {
    build_corridor_boxes(
        frame_id,
        "l_corridor",
        &[[0.0, 10.0, 0.0, 4.0], [10.0, 14.0, 0.0, 4.0], [10.0, 14.0, 4.0, 14.0]],
    )
}

/// Builds an S-shaped two-corner corridor with inner corners at `(8.0, 0.0, 4.0)` and `(12.0, 0.0, 10.0)`.
pub fn build_s_corridor_mesh(frame_id: FrameId) -> Result<NavMesh, NavError> {
    build_corridor_boxes(
        frame_id,
        "s_corridor",
        &[
            [0.0, 8.0, 0.0, 4.0],
            [8.0, 12.0, 0.0, 4.0],
            [8.0, 12.0, 4.0, 10.0],
            [8.0, 12.0, 10.0, 14.0],
            [12.0, 20.0, 10.0, 14.0],
        ],
    )
}

/// Builds a rectangular corridor subdivided into `segments` convex quads along X.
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
    let (half_w, dx) = (0.5 * width_z, length_x / (segments as f64));
    for i in 0..segments {
        mesh.polygons.push(quad_xz((i as f64) * dx, ((i + 1) as f64) * dx, -half_w, half_w, 0.0, surface, 4.0, 0));
    }
    mesh.auto_link_neighbors(1e-3);
    mesh.validate()?;
    Ok(mesh)
}
