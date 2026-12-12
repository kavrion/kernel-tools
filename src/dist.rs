//! `xtask dist`: reproducible source distribution for the Kavrion kernel.
//!
//! The archive contains the workspace metadata, the vendored crates, the
//! local libraries and every `repos/kernel*` checkout, minus build outputs.
//! It is assembled with the system `tar`, `zstd`/`gzip` and `sha256sum` so the
//! workspace does not grow external dependencies.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{prepare_image, workspace_root};

/// Source of the package version and of the archive name.
const PKGBUILD: &str = "repos/kernel-packaging/PKGBUILD";

/// Workspace files that are copied verbatim before the trees.
const ROOT_FILES: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "README.md",
];

/// Workspace directories that are copied recursively.
const ROOT_DIRS: &[&str] = &["vendor", "libs", ".cargo"];

/// Directory names that must never enter the source archive, at any depth.
const SKIPPED_COMPONENTS: &[&str] = &[".git", "target", "esp", "__pycache__"];

/// Generated trees outside the generic component names.
const SKIPPED_TREES: &[&str] = &[
    "repos/kernel-tests/userland/build",
    "repos/kernel-packaging/pkg",
    "repos/kernel-packaging/src",
];

/// File suffixes that are build outputs, logs or archives, not sources.
const SKIPPED_SUFFIXES: &[&str] = &[
    ".log",
    ".pyc",
    ".o",
    ".a",
    ".so",
    ".rlib",
    ".rmeta",
    ".efi",
    ".cpio",
    ".img",
    ".sig",
    ".pkg.tar.zst",
    ".pkg.tar.xz",
    ".pkg.tar.gz",
];

#[derive(Debug, PartialEq, Eq)]
struct Options {
    out: PathBuf,
    release: bool,
    with_kbi: bool,
}

/// Entry point for `cargo xtask dist`.
pub fn run(args: &[String]) -> Result<(), String> {
    let root = workspace_root();
    let options = Options::parse(&root, args)?;

    if options.release {
        prepare_image(&["--release".to_string()])?;
    }

    let version = pkgver(&root)?;
    let out = resolve_out(&root, &options.out);
    ensure_out(&root, &out)?;
    fs::create_dir_all(&out).map_err(|e| format!("mkdir {}: {e}", out.display()))?;

    let stage = env::temp_dir().join(format!("kavrion-dist-{}", std::process::id()));
    if stage.exists() {
        fs::remove_dir_all(&stage).map_err(|e| format!("remove stale {}: {e}", stage.display()))?;
    }
    fs::create_dir_all(&stage).map_err(|e| format!("mkdir {}: {e}", stage.display()))?;
    let _cleanup = Cleanup(stage.clone());

    populate(&root, &stage, &options)?;

    let base = format!("kavrion-kernel-src-{version}");
    let (archive, compression) = compress(&stage, &out, &base)?;

    let sums = sha256sum(&out, &archive)?;
    let archive_name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("archive name is not valid UTF-8")?;
    let readme = dist_readme(&version, archive_name, compression, options.with_kbi);
    let readme_path = out.join("README");
    fs::write(&readme_path, readme).map_err(|e| format!("write {}: {e}", readme_path.display()))?;

    println!("dist: {}", archive.display());
    println!("dist: sha256 {}", sums.trim_end());
    println!("dist: {}", out.join("SHA256SUMS").display());
    println!("dist: {}", readme_path.display());
    Ok(())
}

impl Options {
    fn parse(root: &Path, args: &[String]) -> Result<Self, String> {
        let mut out = root.join("dist");
        let mut release = false;
        let mut with_kbi = false;
        let mut iter = args.iter();

        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--release" => release = true,
                "--with-kbi" => with_kbi = true,
                "--out" => {
                    let value = iter.next().ok_or("dist: --out requires a directory")?;
                    out = PathBuf::from(value);
                }
                other => {
                    if let Some(value) = other.strip_prefix("--out=") {
                        if value.is_empty() {
                            return Err("dist: --out requires a directory".into());
                        }
                        out = PathBuf::from(value);
                    } else {
                        return Err(format!("dist: unknown argument {other}"));
                    }
                }
            }
        }

        Ok(Self {
            out,
            release,
            with_kbi,
        })
    }
}

fn resolve_out(root: &Path, out: &Path) -> PathBuf {
    if out.is_absolute() {
        out.to_path_buf()
    } else {
        root.join(out)
    }
}

/// Keep the output outside the trees that `populate` copies. The staging
/// directory itself lives in the system temp dir, but a previous archive left
/// under `repos/`, `vendor/` or `libs/` would otherwise enter the new one.
fn ensure_out(root: &Path, out: &Path) -> Result<(), String> {
    for name in ["repos", "vendor", "libs", ".cargo", "scripts"] {
        let tree = root.join(name);
        if out.starts_with(&tree) {
            return Err(format!("dist: --out must not be inside {}", tree.display()));
        }
    }
    Ok(())
}

/// Copy the selected workspace content into the staging directory.
fn populate(root: &Path, stage: &Path, options: &Options) -> Result<(), String> {
    for name in ROOT_FILES {
        let src = root.join(name);
        let dst = stage.join(name);
        copy_file(&src, &dst)?;
    }

    for name in ROOT_DIRS {
        let src = root.join(name);
        let dst = stage.join(name);
        copy_tree(&src, &dst, Path::new(name))?;
    }

    let env_sh = root.join("scripts").join("env.sh");
    if env_sh.is_file() {
        copy_file(&env_sh, &stage.join("scripts").join("env.sh"))?;
    }

    let repos = root.join("repos");
    let entries = fs::read_dir(&repos).map_err(|e| format!("read {}: {e}", repos.display()))?;
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", repos.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("kernel") && entry.path().is_dir() {
            names.push(name);
        }
    }
    names.sort();

    for name in names {
        let rel = Path::new("repos").join(&name);
        copy_tree(&root.join(&rel), &stage.join(&rel), &rel)?;
    }

    if options.with_kbi {
        copy_kbi(root, stage)?;
    }

    Ok(())
}

fn copy_kbi(root: &Path, stage: &Path) -> Result<(), String> {
    let boot = root.join("esp").join("EFI").join("BOOT");
    let kernel = boot.join("BOOTX64.EFI");
    let initramfs = boot.join("initramfs.cpio");

    for (src, name) in [(&kernel, "kernel.efi"), (&initramfs, "initramfs.cpio")] {
        if !src.is_file() {
            return Err(format!(
                "dist: --with-kbi needs {}; run `cargo xtask image --release` first",
                src.display()
            ));
        }
        let dst = stage.join("kbi").join(name);
        copy_file(src, &dst)?;
    }

    Ok(())
}

fn copy_file(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::copy(src, dst).map_err(|e| format!("copy {} -> {}: {e}", src.display(), dst.display()))?;
    Ok(())
}

fn copy_tree(src: &Path, dst: &Path, rel: &Path) -> Result<(), String> {
    let metadata = fs::symlink_metadata(src).map_err(|e| format!("stat {}: {e}", src.display()))?;
    if should_skip(rel, metadata.is_dir()) {
        return Ok(());
    }
    if metadata.file_type().is_symlink() {
        let target = fs::read_link(src).map_err(|e| format!("readlink {}: {e}", src.display()))?;
        if target.is_absolute() {
            return Err(format!(
                "dist: refusing absolute symlink {} -> {}",
                rel.display(),
                target.display()
            ));
        }
        fs::create_dir_all(dst.parent().unwrap_or(dst))
            .map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
        std::os::unix::fs::symlink(&target, dst)
            .map_err(|e| format!("symlink {}: {e}", dst.display()))?;
        return Ok(());
    }
    if metadata.is_file() {
        return copy_file(src, dst);
    }
    if !metadata.is_dir() {
        return Err(format!("dist: unsupported file type in {}", rel.display()));
    }

    fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    let entries = fs::read_dir(src).map_err(|e| format!("read {}: {e}", src.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", src.display()))?;
        let child_rel = rel.join(entry.file_name());
        copy_tree(&entry.path(), &dst.join(entry.file_name()), &child_rel)?;
    }
    Ok(())
}

fn should_skip(rel: &Path, is_dir: bool) -> bool {
    let has_skipped_component = rel.components().any(|component| {
        matches!(
            component,
            std::path::Component::Normal(name)
                if name.to_str().is_some_and(|name| SKIPPED_COMPONENTS.contains(&name))
        )
    });
    if has_skipped_component
        || SKIPPED_TREES
            .iter()
            .any(|skip| rel == Path::new(skip) || rel.starts_with(Path::new(skip)))
    {
        return true;
    }

    if is_dir {
        return false;
    }

    let name = rel.file_name().and_then(|name| name.to_str()).unwrap_or("");
    if matches!(name, ".DS_Store" | "Thumbs.db") || name.ends_with('~') {
        return true;
    }
    let lower = rel.to_string_lossy().to_ascii_lowercase();
    SKIPPED_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
        || lower.contains(".pkg.tar.zst.")
        || lower.contains(".pkg.tar.xz.")
}

/// Create the source tarball with deterministic metadata and compression.
fn compress(stage: &Path, out: &Path, base: &str) -> Result<(PathBuf, &'static str), String> {
    let epoch = source_date_epoch()?;
    let tar_path = out.join(format!("{base}.tar"));
    let _ = fs::remove_file(&tar_path);

    run_checked(
        Command::new("tar")
            .arg("--create")
            .arg("--file")
            .arg(&tar_path)
            .arg("--directory")
            .arg(stage)
            .arg("--sort=name")
            .arg(format!("--mtime=@{epoch}"))
            .arg("--owner=0")
            .arg("--group=0")
            .arg("--numeric-owner")
            .arg("--format=gnu")
            .arg("."),
        "tar",
    )?;

    if command_available("zstd") {
        let archive = out.join(format!("{base}.tar.zst"));
        let _ = fs::remove_file(&archive);
        run_checked(
            Command::new("zstd")
                .args(["-19", "-T1", "-q", "-f"])
                .arg("-o")
                .arg(&archive)
                .arg(&tar_path),
            "zstd",
        )?;
        let _ = fs::remove_file(&tar_path);
        Ok((archive, "zstd"))
    } else if command_available("gzip") {
        let archive = out.join(format!("{base}.tar.gz"));
        let _ = fs::remove_file(&archive);
        run_checked(
            Command::new("gzip").args(["-9", "-n", "-f"]).arg(&tar_path),
            "gzip",
        )?;
        Ok((archive, "gzip"))
    } else {
        Err("dist: neither zstd nor gzip is available".into())
    }
}

fn source_date_epoch() -> Result<u64, String> {
    match env::var("SOURCE_DATE_EPOCH") {
        Ok(value) => value
            .parse()
            .map_err(|_| format!("dist: invalid SOURCE_DATE_EPOCH {value:?}")),
        Err(_) => Ok(0),
    }
}

fn sha256sum(out: &Path, archive: &Path) -> Result<String, String> {
    let name = archive
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("archive name is not valid UTF-8")?;
    let output = Command::new("sha256sum")
        .arg(name)
        .current_dir(out)
        .output()
        .map_err(|e| format!("sha256sum: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "sha256sum failed: {}",
            String::from_utf8_lossy(&output.stderr).trim_end()
        ));
    }
    let sums = String::from_utf8(output.stdout)
        .map_err(|_| "sha256sum produced non-UTF-8 output".to_string())?;
    if sums.trim().is_empty() {
        return Err("sha256sum produced no output".into());
    }
    let mut file = fs::File::create(out.join("SHA256SUMS"))
        .map_err(|e| format!("write {}: {e}", out.join("SHA256SUMS").display()))?;
    file.write_all(sums.as_bytes())
        .map_err(|e| format!("write {}: {e}", out.join("SHA256SUMS").display()))?;
    Ok(sums)
}

fn command_available(program: &str) -> bool {
    Command::new(program)
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn run_checked(command: &mut Command, what: &str) -> Result<(), String> {
    let output = command
        .output()
        .map_err(|e| format!("dist: failed to run {what}: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    Err(format!(
        "dist: {what} failed with {:?}: {}",
        output.status.code(),
        stderr.trim_end()
    ))
}

fn pkgver(root: &Path) -> Result<String, String> {
    let path = root.join(PKGBUILD);
    let text = fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let version = text
        .lines()
        .map(str::trim)
        .find_map(|line| line.strip_prefix("pkgver="))
        .map(|value| {
            value
                .trim()
                .trim_matches(|c| c == '\'' || c == '"')
                .to_string()
        })
        .ok_or_else(|| format!("dist: no pkgver= in {}", path.display()))?;

    if version.is_empty()
        || !version
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
    {
        return Err(format!(
            "dist: unsafe pkgver {version:?} in {}",
            path.display()
        ));
    }
    Ok(version)
}

fn dist_readme(version: &str, archive: &str, compression: &str, with_kbi: bool) -> String {
    let extract = if compression == "zstd" {
        format!("tar --zstd -xf {archive}")
    } else {
        format!("tar -xzf {archive}")
    };
    let kbi = if with_kbi {
        "\nPrebuilt KBI\n\
         - kbi/kernel.efi\n\
         - kbi/initramfs.cpio\n\n"
    } else {
        ""
    };

    format!(
        "Kavrion kernel source distribution {version}\n\
         \n\
         Archive: {archive} ({compression})\n\
         \n\
         Contents\n\
         - Cargo.toml, Cargo.lock, rust-toolchain.toml and .cargo/config.toml\n\
         - vendor/ with the offline crates.io sources\n\
         - libs/ with the workspace libraries\n\
         - repos/kernel*/ including kernel, kernel-tools, kernel-packaging and kernel-tests\n\
         - scripts/env.sh\n\
         {kbi}\
         Build outputs (target/, esp/, userland/build/, packages, logs, .git) are excluded.\n\
         \n\
         Verify\n\
           sha256sum -c SHA256SUMS\n\
         \n\
         Extract\n\
           {extract}\n\
         \n\
         Release build from a clean checkout\n\
           source scripts/env.sh\n\
           cargo xtask image --release --offline\n\
           cd repos/kernel-packaging\n\
           makepkg -f --nodeps --noconfirm\n\
         \n\
         Packaging reads the UEFI image and initramfs from esp/EFI/BOOT/ (or from\n\
         kernel.efi + initramfs.cpio placed next to the PKGBUILD).\n\
         \n\
         Reproducibility\n\
         - tar entries are sorted by name and stored with owner/group 0 and numeric ids.\n\
         - entry mtimes use SOURCE_DATE_EPOCH, defaulting to 0.\n\
         - zstd runs single-threaded; gzip uses -n so no timestamp or file name is stored.\n"
    )
}

/// Removes the staging directory even when `dist` fails halfway.
struct Cleanup(PathBuf);

impl Drop for Cleanup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_default_options() {
        let options = Options::parse(Path::new("/workspace"), &[]).unwrap();
        assert_eq!(options.out, PathBuf::from("/workspace/dist"));
        assert!(!options.release);
        assert!(!options.with_kbi);
    }

    #[test]
    fn parses_flags_and_out() {
        let args = [
            "--release".to_string(),
            "--with-kbi".to_string(),
            "--out".to_string(),
            "out".to_string(),
        ];
        let options = Options::parse(Path::new("/workspace"), &args).unwrap();
        assert_eq!(options.out, PathBuf::from("out"));
        assert!(options.release);
        assert!(options.with_kbi);

        let args = ["--out=/tmp/dist".to_string(), "--with-kbi".to_string()];
        let options = Options::parse(Path::new("/workspace"), &args).unwrap();
        assert_eq!(options.out, PathBuf::from("/tmp/dist"));
        assert!(options.with_kbi);
    }

    #[test]
    fn rejects_unknown_arguments() {
        let args = ["--bogus".to_string()];
        assert!(Options::parse(Path::new("/workspace"), &args).is_err());
        let args = ["--out".to_string()];
        assert!(Options::parse(Path::new("/workspace"), &args).is_err());
    }

    #[test]
    fn reads_and_validates_pkgver() {
        let dir = tempdir("pkgver");
        let file = dir.join(PKGBUILD);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "pkgname=x\npkgver=1.2.3\n").unwrap();
        assert_eq!(pkgver(&dir).unwrap(), "1.2.3");

        fs::write(&file, "pkgver='0.1.0-rc1'\n").unwrap();
        assert_eq!(pkgver(&dir).unwrap(), "0.1.0-rc1");

        fs::write(&file, "pkgver=../evil\n").unwrap();
        assert!(pkgver(&dir).is_err());

        fs::write(&file, "pkgname=x\n").unwrap();
        assert!(pkgver(&dir).is_err());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn rejects_output_inside_copied_trees() {
        let root = Path::new("/workspace");
        assert!(ensure_out(root, &root.join("dist")).is_ok());
        assert!(ensure_out(root, Path::new("/tmp/dist")).is_ok());
        assert!(ensure_out(root, &root.join("repos/kernel/dist")).is_err());
        assert!(ensure_out(root, &root.join("vendor/dist")).is_err());
    }

    #[test]
    fn skips_artifacts_and_keeps_sources() {
        assert!(should_skip(Path::new("repos/kernel/.git"), true));
        assert!(should_skip(Path::new("repos/kernel/target"), true));
        assert!(should_skip(
            Path::new("repos/kernel-tests/userland/build"),
            true
        ));
        assert!(should_skip(
            Path::new("repos/kernel-tests/userland/build/initramfs.cpio"),
            false
        ));
        assert!(should_skip(Path::new("repos/kernel-packaging/pkg"), true));
        assert!(should_skip(Path::new("repos/kernel/run.log"), false));
        assert!(should_skip(
            Path::new("repos/kernel/foo.pkg.tar.zst"),
            false
        ));
        assert!(should_skip(
            Path::new("repos/kernel/foo.pkg.tar.zst.sig"),
            false
        ));
        assert!(!should_skip(Path::new("repos/kernel/src/main.rs"), false));
        assert!(!should_skip(Path::new("repos/kernel/docs"), true));
        assert!(!should_skip(Path::new("vendor/uefi/src/lib.rs"), false));
    }

    fn tempdir(tag: &str) -> PathBuf {
        let dir = env::temp_dir().join(format!("kernel-tools-dist-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
