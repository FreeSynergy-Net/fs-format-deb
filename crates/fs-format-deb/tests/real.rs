//! Pattern: none (test). Real packages, only when `FS_DEB_REAL_DIR` names a folder of `.deb` files (ignored by default; the other tests
//! never depend on them): every one must read with the default limits, and a summary line of each is printed.

use fs_format_deb::{Limits, read};

#[test]
#[ignore = "needs FS_DEB_REAL_DIR"]
fn real_packages_read_with_the_default_limits() {
    let Ok(dir) = std::env::var("FS_DEB_REAL_DIR") else {
        return;
    };
    let mut failed = Vec::new();
    let mut count = 0;
    let mut folders = vec![std::path::PathBuf::from(dir)];
    while let Some(folder) = folders.pop() {
        for item in std::fs::read_dir(&folder)
            .expect("the folder is readable")
            .flatten()
        {
            let path = item.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "deb") {
                let bytes = std::fs::read(&path).expect("the file is readable");
                match read(&bytes, Limits::default(), &|| false) {
                    Ok(r) => println!(
                        "{} {} {} entries={} md5={} scripts={}",
                        path.display(),
                        r.control.package,
                        r.control.version,
                        r.entries.len(),
                        r.md5sums.len(),
                        r.control_files.len()
                    ),
                    Err(e) => failed.push(format!("{}: {e}", path.display())),
                }
                count += 1;
            }
        }
    }
    assert!(failed.is_empty(), "refused: {failed:#?}");
    assert!(count > 0, "no .deb found");
}
