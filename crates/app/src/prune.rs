//! Keep the other payload until this process has survived the watchdog window.
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub fn after_start() {
    slint::Timer::single_shot(std::time::Duration::from_secs(35), || {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        if let Some(dir) = exe.parent() {
            prune(dir, Path::new("/proc/self/exe"), std::env::consts::ARCH);
        }
    });
}

fn prune(dir: &Path, running: &Path, arch: &str) {
    let other = match arch {
        "arm" => "mips",
        "mips" => "arm",
        _ => return,
    };
    // An update can replace the whole installation while the old UI is open.
    // Pin the original directory before checking which executable owns it.
    let Ok(handle) = fs::File::open(dir) else {
        return;
    };
    use std::os::fd::AsRawFd;
    let base = std::path::PathBuf::from(format!("/proc/self/fd/{}", handle.as_raw_fd()));
    let (Ok(live), Ok(local)) = (fs::metadata(running), fs::metadata(base.join("rivet"))) else {
        return;
    };
    if (live.dev(), live.ino()) != (local.dev(), local.ino()) || base.join("rolled-back").exists() {
        return;
    }
    let Ok(data) = fs::read(base.join("release_info.json")) else {
        return;
    };
    let Ok(info) = serde_json::from_slice::<serde_json::Value>(&data) else {
        return;
    };
    if info["target"] != "universal" || info["project_name"] != "rivet" {
        return;
    }
    for name in ["rivet", "rivet-watchdog"] {
        let path = base.join(format!("{name}.{other}"));
        if let Err(e) = fs::remove_file(&path) {
            if e.kind() == std::io::ErrorKind::NotFound {
                continue;
            }
            tracing::warn!(?path, %e, "could not remove unused printer payload");
        }
    }
}

#[test]
fn prune_only_own_installation_after_success() {
    let dir = std::env::temp_dir().join(format!("rivet-prune-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let live = dir.join("rivet");
    for name in [
        "rivet",
        "rivet.good",
        "rivet-watchdog",
        "rivet.arm",
        "rivet-watchdog.arm",
        "rivet.mips",
        "rivet-watchdog.mips",
        "rolled-back",
    ] {
        fs::write(dir.join(name), name).unwrap();
    }
    fs::write(
        dir.join("release_info.json"),
        r#"{"target":"universal","project_name":"rivet"}"#,
    )
    .unwrap();
    prune(&dir, &live, "arm");
    fs::remove_file(dir.join("rolled-back")).unwrap();
    prune(&dir, &dir.join("rivet.good"), "arm");
    prune(&dir, &live, "unknown");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 8);
    prune(&dir, &live, "arm");
    assert!(!dir.join("rivet.mips").exists() && !dir.join("rivet-watchdog.mips").exists());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 6);
    prune(&dir, &live, "mips");
    assert!(!dir.join("rivet.arm").exists() && !dir.join("rivet-watchdog.arm").exists());
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 4);
    fs::remove_dir_all(dir).unwrap();
}
