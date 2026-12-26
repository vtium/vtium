//! Run the package lifecycle on disposable overlays. The caller supplies
//! native package commands and a trusted pin for each input image.
//!
//! References:
//! - ADR-1512 D7: testing native package installation.
use super::*;
use std::{io::Read, os::unix::fs::DirBuilderExt, process::Command};

fn io(e: std::io::Error) -> String {
    e.to_string()
}

fn checked(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd:?}: {status}"))
    }
}

fn digest(file: &Path) -> Result<String, String> {
    let output = Command::new("sha256sum")
        .stdin(fs::File::open(file).map_err(|e| format!("{}: {e}", file.display()))?)
        .output()
        .map_err(io)?;
    if !output.status.success() {
        return Err(format!("cannot hash {}", file.display()));
    }
    String::from_utf8(output.stdout)
        .map_err(|e| e.to_string())?
        .split_whitespace()
        .next()
        .map(str::to_owned)
        .ok_or("missing digest".into())
}

fn copy(src: &Path, dst: &Path, sha: &str) -> Result<(), String> {
    if !src.symlink_metadata().map_err(io)?.is_file() {
        return Err(format!("expected regular file {}", src.display()));
    }
    fs::copy(src, dst).map_err(io)?;
    if !digest(dst)?.eq_ignore_ascii_case(sha) {
        return Err(format!("wrong SHA-256 for {}", src.display()));
    }
    Ok(())
}

fn stage(os: &str, version: &str, src: &Path, sums: &Path, dst: &Path) -> Result<Pair, String> {
    let p = Pair::read(os, version, &read(sums)?)?;
    let kind = if os == "arch" { ".pkg.tar.zst" } else { ".deb" };
    for entry in fs::read_dir(src).map_err(io)? {
        let file = entry.map_err(io)?.file_name();
        let file = file.to_string_lossy();
        if file.ends_with(kind) && !p.sums.iter().any(|s| s.ends_with(&format!("  {file}"))) {
            return Err(format!("{file} is not in {}", sums.display()));
        }
    }
    fs::create_dir(dst).map_err(io)?;
    for line in &p.sums {
        let (hash, name) = line.split_once("  ").unwrap();
        copy(&src.join(name), &dst.join(name), hash)?;
    }
    fs::write(dst.join("SHA256SUMS"), p.sums.join("\n") + "\n").map_err(io)?;
    Ok(p)
}

fn id() -> Result<String, String> {
    let mut bytes = [0; 16];
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(io)?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

fn overlay(base: &Path, path: &Path, grow: bool) -> Result<(), String> {
    let mut cmd = Command::new("qemu-img");
    cmd.args(["create", "-f", "qcow2", "-F", "qcow2", "-b"])
        .arg(base)
        .arg(path);
    if grow {
        cmd.arg("10G");
    }
    checked(&mut cmd)
}

pub(super) fn run(args: &[String]) -> Result<(), String> {
    let [os, tools, adapter, image, old_version, old_dir, old_sums, new_version, new_dir, new_sums, out] =
        args
    else {
        return Err("expected OS TOOLS ADAPTER IMAGE OLD_VERSION OLD_DIR OLD_SUMS NEW_VERSION NEW_DIR NEW_SUMS NEW_OUTPUT".into());
    };
    if !matches!(os.as_str(), "arch" | "debian") || old_version == new_version {
        return Err("expected arch or debian and two distinct versions".into());
    }
    let tools = Path::new(tools);
    let adapter = Path::new(adapter);
    fs::DirBuilder::new()
        .mode(0o700)
        .create(out)
        .map_err(|e| format!("create {out}: {e}"))?;
    let dir = fs::canonicalize(out).map_err(io)?;
    let image = fs::canonicalize(image).map_err(io)?;
    for path in [&image, &dir] {
        if path.to_str().is_none_or(|s| s.contains([',', '\n', '\r'])) {
            return Err("use UTF-8 paths without commas or newlines for QEMU".into());
        }
    }
    let run = id()?;
    let old = stage(
        os,
        old_version,
        old_dir.as_ref(),
        old_sums.as_ref(),
        &dir.join("old"),
    )?;
    let new = stage(
        os,
        new_version,
        new_dir.as_ref(),
        new_sums.as_ref(),
        &dir.join("new"),
    )?;
    new.follows(os, &old)?;
    let pins = read(&adapter.join("image.sha256"))?;
    let hash = digest(&image)?;
    if pins.lines().next() != Some(hash.as_str()) {
        return Err("guest image differs from the approved digest".into());
    }
    let bridge = |mode: &str| {
        let mut cmd = Command::new("python3");
        cmd.args(["-I", "-B"]).arg(tools.join("qemu.py")).arg(mode);
        cmd
    };
    checked(
        bridge("image")
            .arg(&image)
            .arg(os)
            .arg(adapter.join("image.sha256")),
    )?;
    fs::write(
        dir.join("run"),
        format!(
            "{run}\n{os} {old_version} {new_version}\n{}\n{pins}",
            image.display()
        ),
    )
    .map_err(io)?;
    let base = if os == "debian" {
        let work = dir.join("seed");
        let disk = work.join("os.qcow2");
        fs::create_dir(&work).map_err(io)?;
        overlay(&image, &disk, true)?;
        checked(bridge("seed").arg(&work).arg(&disk).arg(adapter))?;
        disk
    } else {
        image
    };

    for (name, phases) in super::PHASES {
        let guest = dir.join(name);
        fs::create_dir(&guest).map_err(io)?;
        let disk = guest.join("os.qcow2");
        overlay(&base, &disk, false)?;
        for &phase in phases {
            println!("{os} {name} {phase}");
            let work = guest.join(phase);
            let disc = work.join("disc");
            fs::create_dir_all(&disc).map_err(io)?;
            let token = format!("{run}-{name}");
            for (file, value) in [
                ("runid", token.as_str()),
                ("phase", phase),
                ("guest", name),
                ("previous", old_version),
                ("candidate", new_version),
            ] {
                fs::write(disc.join(file), format!("{value}\n")).map_err(io)?;
            }
            for file in ["setup", "check"] {
                fs::copy(tools.join(file), disc.join(file)).map_err(io)?;
            }
            fs::copy(adapter.join("packages"), disc.join("packages")).map_err(io)?;
            if matches!(phase, "old" | "live" | "install") {
                let (src, pair) = if phase == "old" {
                    ("old", &old)
                } else {
                    ("new", &new)
                };
                for line in &pair.sums {
                    let (sum, file) = line.split_once("  ").unwrap();
                    copy(&dir.join(src).join(file), &disc.join(file), sum)?;
                }
            }
            checked(bridge(phase).arg(&work).arg(&disk).arg(name))?;
            verify(
                os,
                phase,
                &token,
                &old,
                &new,
                &read(&work.join("events.log"))?,
            )?;
        }
    }
    fs::write(dir.join("passed"), format!("{run}\n")).map_err(io)?;
    println!("{os} {run} passed. Evidence in {}", dir.display());
    Ok(())
}
#[cfg(test)]
mod trials {
    use super::*;
    #[test]
    fn stages_only_the_approved_packages() {
        use std::os::unix::fs::symlink;
        let root = env::temp_dir().join(format!("native-test-{}", id().unwrap()));
        fs::create_dir(&root).unwrap();
        let manifest = root.join("sums");
        let a = "vtium-1-1-x86_64.pkg.tar.zst";
        let b = "vtium-terminfo-1-1-any.pkg.tar.zst";
        let hash = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        fs::write(&manifest, format!("{hash}  {a}\n{hash}  {b}\n")).unwrap();
        fs::write(root.join(a), "changed").unwrap();
        fs::write(root.join(b), "").unwrap();
        let trial = |dir: &str| stage("arch", "1-1", &root, &manifest, &root.join(dir));
        assert!(trial("changed").is_err());
        fs::remove_file(root.join(a)).unwrap();
        symlink(b, root.join(a)).unwrap();
        assert!(trial("link").is_err());
        fs::remove_file(root.join(a)).unwrap();
        fs::write(root.join(a), "").unwrap();
        let extra = root.join("vtium-config-1-1-x86_64.pkg.tar.zst");
        fs::write(&extra, "").unwrap();
        assert!(trial("extra").is_err());
        fs::remove_file(extra).unwrap();
        trial("good").unwrap();
        assert!(trial("good").is_err());
        assert!(root.join("good").join(b).is_file());
        assert!(!root.join("good/sums").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
