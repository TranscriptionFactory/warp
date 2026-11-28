use super::*;

fn decode(path: &Path) -> image::RgbaImage {
    image::open(path).expect("a decodable PNG").to_rgba8()
}

#[test]
fn an_rgba_frame_round_trips_through_the_png() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("rgba.png");
    let frame = CapturedFrame::new(2, 1, vec![10, 20, 30, 255, 40, 50, 60, 255]);

    write_png(&frame, &path).unwrap();

    let image = decode(&path);
    assert_eq!(image.dimensions(), (2, 1));
    assert_eq!(image.get_pixel(0, 0).0, [10, 20, 30, 255]);
    assert_eq!(image.get_pixel(1, 0).0, [40, 50, 60, 255]);
}

#[test]
fn a_bgra_frame_is_saved_with_its_channels_swapped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bgra.png");
    let frame = CapturedFrame::new_bgra(1, 1, vec![30, 20, 10, 255]);

    write_png(&frame, &path).unwrap();

    assert_eq!(decode(&path).get_pixel(0, 0).0, [10, 20, 30, 255]);
}

#[test]
fn a_missing_parent_directory_is_an_error_naming_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing").join("x.png");
    let frame = CapturedFrame::new(1, 1, vec![0, 0, 0, 255]);

    let err = format!("{:#}", write_png(&frame, &path).unwrap_err());

    assert!(err.contains(&path.display().to_string()), "{err}");
    assert!(!dir.path().join("missing").exists());
}

#[test]
fn a_failed_rename_leaves_no_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("taken.png");
    std::fs::create_dir(&path).unwrap();
    let frame = CapturedFrame::new(1, 1, vec![0, 0, 0, 255]);

    assert!(write_png(&frame, &path).is_err());

    let names: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("taken.png")]);
}
