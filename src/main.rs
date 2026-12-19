//! kernel xtask: local build and test orchestration.
//!
//! Commands are intentionally dependency-free (std only).

use std::env;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::thread;
use std::time::{Duration, Instant};

mod dist;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("help");

    match cmd {
        "check" => run_cargo(&["check", "--workspace"]),
        "test" => run_cargo(&["test", "--workspace"]),
        "clippy" => run_cargo(&[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ]),
        "build" => build_kernel(&args[1..]),
        "uefi" => build_uefi(&args[1..]),
        "image" => match prepare_image(&args[1..]) {
            Ok(path) => {
                println!("image: {}", path.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("image: {e}");
                ExitCode::FAILURE
            }
        },
        "run" => run_qemu(&args[1..]),
        "dist" => match dist::run(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{e}");
                ExitCode::FAILURE
            }
        },
        "kma-sign" => match sign_kma_module(&args[1..]) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("kma-sign: {e}");
                ExitCode::FAILURE
            }
        },
        "screenshot" => match run_screenshot(&args[1..]) {
            Ok(message) => {
                println!("{message}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("screenshot: {e}");
                ExitCode::FAILURE
            }
        },
        "help" | "--help" | "-h" => {
            print_help();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown command: {other}");
            print_help();
            ExitCode::FAILURE
        }
    }
}

fn sign_kma_module(args: &[String]) -> Result<(), String> {
    let path = args
        .first()
        .ok_or("usage: kma-sign <module.kmod> [--seed-hex HEX]")?;
    if path.starts_with("--") {
        return Err("usage: kma-sign <module.kmod> [--seed-hex HEX]".to_string());
    }
    let mut seed = [0x4bu8; 32];
    if let Some(index) = args.iter().position(|arg| arg == "--seed-hex") {
        let text = args
            .get(index + 1)
            .ok_or("--seed-hex needs a 64-character value")?;
        if text.len() != 64 {
            return Err("--seed-hex needs exactly 64 hex characters".to_string());
        }
        let bytes = text.as_bytes();
        for byte_index in 0..32 {
            seed[byte_index] =
                (hex_nibble(bytes[byte_index * 2])? << 4) | hex_nibble(bytes[byte_index * 2 + 1])?;
        }
    }
    let mut data = fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
    let limits = kma::Limits::default();
    let elf = kma::Elf::parse(&data, &limits).map_err(|e| format!("parse: {e}"))?;
    let section = elf
        .section(kma::KMA_SIGNATURE_SECTION)
        .ok_or("module has no .kma.signature section")?;
    let (start, end) = section
        .file_range()
        .ok_or("signature section has no file data")?;
    let start = usize::try_from(start).map_err(|_| "signature offset overflow")?;
    let end = usize::try_from(end).map_err(|_| "signature offset overflow")?;
    if end - start != kma::KMA_SIGNATURE_LEN || end > data.len() {
        return Err(format!(
            "signature section must be {} bytes",
            kma::KMA_SIGNATURE_LEN
        ));
    }
    let digest = kma::canonical_digest(&data).map_err(|e| format!("digest: {e}"))?;
    let public = kma::crypto::ed25519::public_key_from_seed(&seed);
    let signature = kma::crypto::ed25519::sign(&seed, &digest);
    let key_hash = kma::crypto::sha512::sha512(&public);
    let key_id = &key_hash[..kma::KMA_KEY_ID_LEN];
    data[start..start + kma::KMA_SIGNATURE_BYTES].copy_from_slice(&signature);
    data[start + kma::KMA_SIGNATURE_BYTES..end].copy_from_slice(key_id);
    fs::write(path, &data).map_err(|e| format!("write {path}: {e}"))?;
    println!("kma-sign: signed {path}");
    println!("public = {}", hex(&public));
    println!("key_id = {}", hex(key_id));
    Ok(())
}

fn hex_nibble(byte: u8) -> Result<u8, String> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(format!("invalid hex byte {byte:#04x}")),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(char::from_digit(u32::from(byte >> 4), 16).unwrap());
        out.push(char::from_digit(u32::from(byte & 0x0f), 16).unwrap());
    }
    out
}

fn print_help() {
    println!(
        "kernel xtask\n\
         \n\
         usage: cargo xtask <command> [args]\n\
         \n\
         commands:\n\
           check     cargo check --workspace\n\
           test      cargo test --workspace\n\
           clippy    cargo clippy --workspace --all-targets -- -D warnings\n\
           build     cargo build -p kernel --target x86_64-unknown-none [--release]\n\
           uefi      build kernel-uefi.efi and stage esp/EFI/BOOT/BOOTX64.EFI [--release]\n\
           image     stage the UEFI image in ./esp (no QEMU)\n\
           run       image + QEMU/OVMF boot\n\
           screenshot image + QEMU + screendump + pixel check\n\
           dist      reproducible source tarball in dist/ [--out DIR] [--release] [--with-kbi]"
    );
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("kernel-tools must live under repos/ in the workspace")
        .to_path_buf()
}

fn run_cargo(args: &[&str]) -> ExitCode {
    let status = Command::new("cargo")
        .current_dir(workspace_root())
        .args(args)
        .status();
    match status {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("failed to run cargo: {e}");
            ExitCode::FAILURE
        }
    }
}

fn build_kernel(extra: &[String]) -> ExitCode {
    let mut args: Vec<String> = vec![
        "build".into(),
        "-p".into(),
        "kernel".into(),
        "--target".into(),
        "x86_64-unknown-none".into(),
    ];
    args.extend(extra.iter().cloned());
    cargo_status(&args)
}

fn build_uefi(extra: &[String]) -> ExitCode {
    let mut args: Vec<String> = vec![
        "build".into(),
        "-p".into(),
        "kernel".into(),
        "--target".into(),
        "x86_64-unknown-uefi".into(),
        "--features".into(),
        "uefi".into(),
        "--bin".into(),
        "kernel-uefi".into(),
    ];
    args.extend(extra.iter().cloned());
    cargo_status(&args)
}

fn cargo_status(args: &[String]) -> ExitCode {
    let status = Command::new("cargo")
        .current_dir(workspace_root())
        .args(args)
        .status();
    match status {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("failed to run cargo: {e}");
            ExitCode::FAILURE
        }
    }
}

fn prepare_image(extra: &[String]) -> Result<PathBuf, String> {
    let root = workspace_root();
    let release = extra.iter().any(|arg| arg == "--release");
    let status = build_uefi(extra);
    if status != ExitCode::SUCCESS {
        return Err("UEFI build failed".into());
    }

    let profile = if release { "release" } else { "debug" };
    let target_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .map(|path| {
            if path.is_absolute() {
                path
            } else {
                root.join(path)
            }
        })
        .unwrap_or_else(|| root.join("target"));
    let src = target_root
        .join("x86_64-unknown-uefi")
        .join(profile)
        .join("kernel-uefi.efi");
    if !src.is_file() {
        return Err(format!("missing {}", src.display()));
    }
    let dst = root
        .join("esp")
        .join("EFI")
        .join("BOOT")
        .join("BOOTX64.EFI");
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::copy(&src, &dst).map_err(|e| format!("copy to {}: {e}", dst.display()))?;

    let initrd_src = root
        .join("repos")
        .join("kernel-tests")
        .join("userland")
        .join("build")
        .join("initramfs.cpio");
    if !initrd_src.is_file() {
        let build_script = root
            .join("repos")
            .join("kernel-tests")
            .join("userland")
            .join("build.sh");
        if build_script.is_file() {
            let _ = Command::new("bash")
                .arg(&build_script)
                .current_dir(root.join("repos").join("kernel-tests").join("userland"))
                .status();
        }
    }
    if initrd_src.is_file() {
        let initrd_dst = root
            .join("esp")
            .join("EFI")
            .join("BOOT")
            .join("initramfs.cpio");
        fs::copy(&initrd_src, &initrd_dst)
            .map_err(|e| format!("copy initramfs to {}: {e}", initrd_dst.display()))?;
    } else {
        eprintln!("image: warning: missing {}", initrd_src.display());
    }

    Ok(dst)
}

fn find_ovmf() -> Result<(PathBuf, PathBuf), String> {
    let candidates = [
        (
            "/usr/share/edk2/x64/OVMF_CODE.4m.fd",
            "/usr/share/edk2/x64/OVMF_VARS.4m.fd",
        ),
        (
            "/usr/share/edk2/x64/OVMF_CODE.fd",
            "/usr/share/edk2/x64/OVMF_VARS.fd",
        ),
        (
            "/usr/share/OVMF/OVMF_CODE.fd",
            "/usr/share/OVMF/OVMF_VARS.fd",
        ),
    ];
    for (code, vars) in candidates {
        if Path::new(code).is_file() && Path::new(vars).is_file() {
            return Ok((PathBuf::from(code), PathBuf::from(vars)));
        }
    }
    Err("OVMF not found; install edk2-ovmf or set OVMF_CODE/OVMF_VARS".into())
}

fn run_screenshot(extra: &[String]) -> Result<String, String> {
    let root = workspace_root();
    prepare_image(extra)?;
    let (code, vars) = find_ovmf()?;
    let vars_tmp = PathBuf::from("/tmp/kernel-ovmf-vars.fd");
    fs::copy(&vars, &vars_tmp).map_err(|e| format!("copy OVMF vars: {e}"))?;

    let serial = PathBuf::from("/tmp/kernel-screenshot-serial.log");
    let monitor = PathBuf::from("/tmp/kernel-screenshot-monitor.sock");
    let screen = PathBuf::from("/tmp/kernel-screenshot.ppm");
    let _ = fs::remove_file(&serial);
    let _ = fs::remove_file(&monitor);
    let _ = fs::remove_file(&screen);

    let esp = root.join("esp");
    let drive = format!("fat:rw:{}", esp.display());
    let mut child = Command::new("qemu-system-x86_64")
        .current_dir(&root)
        .args([
            "-machine",
            "q35",
            "-m",
            "2G",
            "-smp",
            "1",
            "-drive",
            &format!("if=pflash,format=raw,readonly=on,file={}", code.display()),
            "-drive",
            &format!("if=pflash,format=raw,file={}", vars_tmp.display()),
            "-drive",
            &format!("format=raw,file={drive}"),
            "-serial",
            &format!("file:{}", serial.display()),
            "-monitor",
            &format!("unix:{},server,nowait", monitor.display()),
            "-display",
            "none",
            "-no-reboot",
        ])
        .spawn()
        .map_err(|e| format!("spawn qemu: {e}"))?;

    let result = (|| -> Result<String, String> {
        wait_for_serial(&serial, "kernel: framebuffer ", Duration::from_secs(30))?;
        thread::sleep(Duration::from_millis(250));
        let mut stream = connect_monitor(&monitor, Duration::from_secs(5))?;
        thread::sleep(Duration::from_millis(100));
        stream
            .write_all(format!("screendump {}\n", screen.display()).as_bytes())
            .map_err(|e| format!("monitor write: {e}"))?;
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .map_err(|e| format!("monitor timeout: {e}"))?;
        let mut response = [0u8; 256];
        let _ = stream.read(&mut response);

        wait_for_file(&screen, Duration::from_secs(5))?;
        thread::sleep(Duration::from_millis(200));
        check_screenshot(&screen)?;
        Ok(format!("screenshot: OK {}", screen.display()))
    })();

    let _ = child.kill();
    let _ = child.wait();
    result
}

fn wait_for_serial(path: &Path, needle: &str, timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && text.contains(needle)
        {
            return Ok(());
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "timeout waiting for '{needle}' in {}",
                path.display()
            ));
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn connect_monitor(path: &Path, timeout: Duration) -> Result<UnixStream, String> {
    let deadline = Instant::now() + timeout;
    loop {
        match UnixStream::connect(path) {
            Ok(stream) => return Ok(stream),
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(50)),
            Err(e) => return Err(format!("connect monitor {}: {e}", path.display())),
        }
    }
}

fn wait_for_file(path: &Path, timeout: Duration) -> Result<(), String> {
    let deadline = Instant::now() + timeout;
    while !path.is_file() {
        if Instant::now() >= deadline {
            return Err(format!("timeout waiting for {}", path.display()));
        }
        thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

fn check_screenshot(path: &Path) -> Result<(), String> {
    let data = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let mut parts = data.splitn(4, |byte| *byte == b'\n');
    let magic = parts.next().ok_or("invalid PPM header")?;
    let dimensions = parts.next().ok_or("invalid PPM dimensions")?;
    let max = parts.next().ok_or("invalid PPM max value")?;
    let pixels = parts.next().ok_or("missing PPM pixels")?;

    if magic != b"P6" || max != b"255" {
        return Err("expected a P6 8-bit PPM".into());
    }
    let dimensions = std::str::from_utf8(dimensions).map_err(|_| "invalid PPM dimensions")?;
    let mut values = dimensions.split_ascii_whitespace();
    let width: usize = values
        .next()
        .ok_or("missing PPM width")?
        .parse()
        .map_err(|_| "invalid PPM width")?;
    let height: usize = values
        .next()
        .ok_or("missing PPM height")?
        .parse()
        .map_err(|_| "invalid PPM height")?;
    if width == 0 || height == 0 || pixels.len() < width * height * 3 {
        return Err("invalid PPM layout".into());
    }

    let expected = [(255u8, 0u8, 0u8), (0, 255, 0), (0, 0, 255), (255, 255, 255)];
    for (band, (red, green, blue)) in expected.iter().enumerate() {
        let x = width * (2 * band + 1) / 8;
        let y = height / 2;
        let index = (y * width + x) * 3;
        let pixel = &pixels[index..index + 3];
        if !close(pixel[0], *red) || !close(pixel[1], *green) || !close(pixel[2], *blue) {
            return Err(format!(
                "unexpected pixel at band {band}: ({}, {}, {})",
                pixel[0], pixel[1], pixel[2]
            ));
        }
    }
    Ok(())
}

fn close(left: u8, right: u8) -> bool {
    left.abs_diff(right) <= 8
}

fn run_qemu(extra: &[String]) -> ExitCode {
    let root = workspace_root();
    if let Err(e) = prepare_image(extra) {
        eprintln!("run: {e}");
        return ExitCode::FAILURE;
    }
    let (code, vars) = match find_ovmf() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("run: {e}");
            return ExitCode::FAILURE;
        }
    };

    let vars_tmp = PathBuf::from("/tmp/kernel-ovmf-vars.fd");
    if let Err(e) = fs::copy(&vars, &vars_tmp) {
        eprintln!("run: copy OVMF vars: {e}");
        return ExitCode::FAILURE;
    }

    let esp = root.join("esp");
    let drive = format!("fat:rw:{}", esp.display());
    let status = Command::new("qemu-system-x86_64")
        .current_dir(&root)
        .args([
            "-machine",
            "q35",
            "-m",
            "2G",
            "-smp",
            "1",
            "-drive",
            &format!("if=pflash,format=raw,readonly=on,file={}", code.display()),
            "-drive",
            &format!("if=pflash,format=raw,file={}", vars_tmp.display()),
            "-drive",
            &format!("format=raw,file={drive}"),
            "-serial",
            "stdio",
            "-display",
            "none",
            "-no-reboot",
        ])
        .status();

    match status {
        Ok(s) if s.success() => ExitCode::SUCCESS,
        Ok(_) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("failed to run qemu-system-x86_64: {e}");
            ExitCode::FAILURE
        }
    }
}
