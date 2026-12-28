fn main() {
    println!("cargo:rustc-check-cfg=cfg(bundled_receiver)");
    println!("cargo:rerun-if-changed=firmware");
    let count = ["bootloader.bin", "partition-table.bin", "ds3bridge.bin"]
        .iter()
        .filter(|file| std::path::Path::new("firmware").join(file).is_file())
        .count();
    match count {
        0 => (),
        3 => println!("cargo:rustc-cfg=bundled_receiver"),
        _ => panic!("Found {count} of 3 receiver images. Rebuild the complete set with tools/studio-build.sh."),
    }
}
