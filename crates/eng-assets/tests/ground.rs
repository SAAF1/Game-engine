//! Ground that comes with a model as a picture of heights.

use eng_assets::*;
use eng_core::*;
use eng_physics::*;
use std::path::PathBuf;

fn folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("eng-assets-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn shore(x: f64, z: f64) -> f64 {
    25.0 * (x / 60.0).sin() + 6.0 * (z / 31.0).cos() - 0.05 * x
}

#[test]
fn a_model_brings_its_ground_and_its_rocks() {
    let folder = folder("shore");
    let manifest = folder.join("shore.model.ron");
    let ground = HeightGround::rectangle(120, 80, 1.0, shore);
    let pose = Pose { position: DVec3::new(-198.0, 2.0, 40.0), ..Pose::IDENTITY };
    let file = GroundFile::write(&ground, pose, &manifest, "shore.ground.png").unwrap();
    println!(
        "{} kB for {} heights",
        std::fs::metadata(folder.join("shore.ground.png")).unwrap().len() / 1000,
        120 * 80
    );
    for (colliders, parts) in [
        ("None", 1),
        ("Some(Box(half: (1.0, 1.0, 1.0)))", 2),
        (
            "Some(Compound(parts: [((position: (0.0, 9.0, 0.0), rotation: (0.0, 0.0, 0.0, 1.0)), Sphere(radius: 2.0))]))",
            2,
        ),
    ] {
        let text = format!(
            "(gltf_path: \"shore.glb\", lods: [], colliders: {colliders}, ground: Some({}), center_of_mass: None, \
             float: None, interior_mask: None, sockets: [])",
            ron::to_string(&file).unwrap()
        );
        std::fs::write(&manifest, text).unwrap();
        let model = AssetManifest::load(&manifest).unwrap();
        assert!(model.ground.is_none());
        let Some(Shape::Compound { parts: found }) = model.colliders else { panic!("no compound") };
        assert_eq!(found.len(), parts);
        let (place, Shape::Ground(read)) = found.last().unwrap() else { panic!("no ground") };
        assert_eq!((*place, read.columns, read.rows, read.spacing), (pose, 120, 80, 1.0));
        // One step of grey: the range over 65,535. Also shows that no row or column is swapped.
        let worst = read.heights.iter().zip(&ground.heights).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        assert!(worst < 0.7 * (file.high - file.low) / 65_535.0 + 1e-5, "{worst}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn mistakes_in_the_picture_are_explained() {
    let folder = folder("mistakes");
    let manifest = folder.join("a.model.ron");
    let ground = HeightGround::from_fn(8, 1.0, |_, _| 0.0);
    let good = GroundFile::write(&ground, Pose::IDENTITY, &manifest, "a.png").unwrap();
    assert_eq!(good.read(&manifest).unwrap(), ground, "flat ground");
    image::GrayImage::new(8, 8).save(folder.join("grey8.png")).unwrap();
    image::ImageBuffer::<image::Luma<u16>, _>::new(3, 8).save(folder.join("thin.png")).unwrap();
    std::fs::write(folder.join("text.png"), "not a picture").unwrap();
    image::ImageBuffer::<image::Luma<u16>, _>::new(8193, 4).save(folder.join("huge.png")).unwrap();
    // Cut off in the middle.
    let whole = std::fs::read(folder.join("a.png")).unwrap();
    std::fs::write(folder.join("cut.png"), &whole[..whole.len() / 2]).unwrap();
    // The wrong kind of pixels is told from the first bytes, so what follows them doesn't matter.
    image::ImageBuffer::<image::Rgb<u16>, _>::from_fn(64, 64, |x, y| image::Rgb([(x * y) as u16; 3]))
        .save(folder.join("rgb.png"))
        .unwrap();
    let whole = std::fs::read(folder.join("rgb.png")).unwrap();
    std::fs::write(folder.join("rgb.png"), &whole[..whole.len() / 2]).unwrap();
    for (file, spacing, reason) in [
        ("gone.png", 1.0, "gone.png"),
        ("grey8.png", 1.0, "16 bits"),
        ("rgb.png", 1.0, "16 bits"),
        ("thin.png", 1.0, "at least 4"),
        ("text.png", 1.0, "text.png"),
        ("huge.png", 1.0, "at most 8192"),
        ("cut.png", 1.0, "cut.png"),
        ("a.png", 0.0, "spacing"),
    ] {
        let error = GroundFile { file: file.into(), spacing, ..good.clone() }.read(&manifest).unwrap_err().to_string();
        assert!(error.contains(reason), "{error}");
    }
    // What can't be read isn't written, and nothing is written elsewhere.
    let long = HeightGround::rectangle(9000, 4, 0.1, |_, _| 0.0);
    let write = |ground: &HeightGround, file: &str| GroundFile::write(ground, Pose::IDENTITY, &manifest, file);
    assert!(write(&long, "long.png").unwrap_err().to_string().contains("at most 8192"));
    assert!(!folder.join("long.png").exists());
    let outside = format!("../eng-assets-outside-{}.png", std::process::id());
    assert!(write(&ground, &outside).unwrap_err().to_string().contains("without `..`"));
    assert!(!folder.join(&outside).exists());
    // Nor names that lead elsewhere only on Windows.
    for outside in ["..\\a.png", "C:\\a.png", "C:a.png", "\\a.png", "heights\\a.png"] {
        assert!(write(&ground, outside).unwrap_err().to_string().contains("without `..`"), "{outside}");
        let text = format!(
            "(gltf_path: \"a.glb\", lods: [], colliders: None, ground: Some({}), center_of_mass: None, float: None, \
             interior_mask: None, sockets: [])",
            ron::to_string(&GroundFile { file: outside.into(), ..good.clone() }).unwrap()
        );
        std::fs::write(&manifest, text).unwrap();
        assert!(AssetManifest::load(&manifest).unwrap_err().to_string().contains("without `..`"), "{outside}");
    }
    let manifest = AssetManifest {
        gltf_path: "a.glb".into(),
        gltf_path_astc: None,
        pieces: None,
        lods: vec![],
        colliders: None,
        ground: Some(good),
        center_of_mass: None,
        float: None,
        interior_mask: None,
        holes: vec![],
        sockets: vec![],
    };
    manifest.check().unwrap();
    let refused = |change: fn(&mut GroundFile), reason: &str| {
        let mut manifest = manifest.clone();
        change(manifest.ground.as_mut().unwrap());
        let problem = manifest.check().unwrap_err();
        assert!(problem.contains(reason), "{problem}");
    };
    refused(|g| g.file = "../a.png".into(), "without `..`");
    refused(|g| g.high = g.low, "below high");
    refused(|g| g.low = f32::NAN, "below high");
    refused(|g| g.pose.position.x = f64::NAN, "ground: position");
    std::fs::remove_dir_all(folder).unwrap();
}
