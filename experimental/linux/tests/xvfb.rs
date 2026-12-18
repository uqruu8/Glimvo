use std::{fs, io::BufReader, os::unix::fs::PermissionsExt, process::Command};

#[test]
#[ignore = "requires the disposable 160x96 Xvfb display from CI"]
fn capture_and_check_root() {
    let dest = std::env::temp_dir().join(format!("glimvo-xvfb-{}.png", std::process::id()));
    let capture = || {
        Command::new(env!("CARGO_BIN_EXE_glimvo-x11"))
            .arg(&dest)
            .output()
            .unwrap()
    };
    let first = capture();
    assert!(
        first.status.success(),
        "{}",
        String::from_utf8_lossy(&first.stderr)
    );
    let file = fs::File::open(&dest).unwrap();
    assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    let mut reader = png::Decoder::new(BufReader::new(file)).read_info().unwrap();
    let mut rgb = vec![0; 160 * 96 * 3];
    let frame = reader.next_frame(&mut rgb).unwrap();
    assert_eq!((frame.width, frame.height), (160, 96));
    assert!(
        rgb.as_chunks::<3>()
            .0
            .iter()
            .all(|p| *p == [0x2d, 0x72, 0xb6])
    );
    let original = fs::read(&dest).unwrap();
    assert!(!capture().status.success());
    assert_eq!(original, fs::read(dest).unwrap());
}
