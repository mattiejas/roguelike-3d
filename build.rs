//! Gives the game a fingerprint of its own source, so that two computers can tell whether they
//! have the same build. The version number alone can't: it isn't raised with every change.

use std::{fs, path::Path};

fn main() {
    println!("cargo::rerun-if-changed=src");
    println!("cargo::rerun-if-changed=vendor");
    println!("cargo::rerun-if-changed=Cargo.lock");
    let mut source = vec![(
        String::from("Cargo.lock"),
        fs::read_to_string("Cargo.lock").unwrap_or_default(),
    )];
    collect(Path::new("src"), &mut source);
    collect(Path::new("vendor"), &mut source);
    source.sort();

    // FNV-1a, because the standard library's own hash may change between compilers.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (path, text) in &source {
        // By line, because Windows may check the files out with other line endings.
        for line in std::iter::once(path.as_str()).chain(text.lines()) {
            for byte in line.bytes().chain(*b"\n") {
                hash = (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
    }
    println!("cargo::rustc-env=SOURCE_FINGERPRINT={hash:016x}");
}

fn collect(folder: &Path, source: &mut Vec<(String, String)>) {
    for entry in fs::read_dir(folder).expect("the source is there") {
        let path = entry.expect("the source can be listed").path();
        if path.is_dir() {
            collect(&path, source);
        } else if path.extension().is_some_and(|kind| kind == "rs") {
            let text = fs::read_to_string(&path).expect("the source can be read");
            source.push((path.to_string_lossy().replace('\\', "/"), text));
        }
    }
}
