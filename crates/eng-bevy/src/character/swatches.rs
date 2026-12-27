//! Six small squares, one of each material, in front of the camera. Only there while the shaders are
//! being collected for the Mac and Windows compilers: a shader nobody draws with can't be checked.

use super::{Extended, mesh, surface};
use bevy::prelude::*;
use surface::{Cloth, Eye, Hair, Skin, Small, Strand};

#[allow(clippy::too_many_arguments)]
pub fn show(
    mut commands: Commands,
    cameras: Query<Entity, Added<Camera3d>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut skins: ResMut<Assets<Extended<Skin>>>,
    mut eyes: ResMut<Assets<Extended<Eye>>>,
    mut hairs: ResMut<Assets<Extended<Hair>>>,
    mut threads: ResMut<Assets<Extended<Strand>>>,
    mut cloths: ResMut<Assets<Extended<Cloth>>>,
    mut smalls: ResMut<Assets<Extended<Small>>>,
) {
    for camera in &cameras {
        let mut square: Mesh = Rectangle::from_length(0.04).into();
        square.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0f32; 4]; 4]);
        mesh::add_strand_directions(&mut square);
        let square = Mesh3d(meshes.add(square));
        let at = |i: f32| Transform::from_xyz(-0.09 + 0.06 * i, 0.0, -0.4);
        let pores = images.add(surface::pores());
        let skin = skins.add(surface::skin(default(), 250.0, pores, default(), &default(), true));
        let eye = eyes.add(surface::eye(default(), [0.5, 0.5, 0.2], &default(), true));
        let hair = hairs.add(surface::hair(default(), default(), &default(), true));
        let strand = threads.add(surface::strand(default(), default(), &default(), true));
        let cloth = cloths.add(surface::cloth(default(), 0.4, 60.0, 0.1, default(), &default(), true));
        let small = smalls.add(surface::small(default(), 0.35, 0.15, default(), &default(), true));
        commands.entity(camera).with_children(|parent| {
            parent.spawn((square.clone(), MeshMaterial3d(skin), at(0.0)));
            parent.spawn((square.clone(), MeshMaterial3d(eye), at(1.0)));
            parent.spawn((square.clone(), MeshMaterial3d(hair), at(2.0)));
            parent.spawn((square.clone(), MeshMaterial3d(strand), at(4.0)));
            parent.spawn((square.clone(), MeshMaterial3d(cloth), at(3.0)));
            parent.spawn((square, MeshMaterial3d(small), at(5.0)));
        });
    }
}
