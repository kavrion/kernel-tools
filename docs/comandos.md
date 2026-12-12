# Comandos

Detalle canónico: [tecnica.md](tecnica.md) §2 y §3.

## Comandos

```bash
source scripts/env.sh
cargo xtask check
cargo xtask test
cargo xtask clippy
cargo xtask build [--release]
cargo xtask uefi  [--release]
cargo xtask image [--release]
cargo xtask run   [--release]
cargo xtask screenshot [--release]
cargo xtask dist  [--out DIR] [--release] [--with-kbi]
```

`uefi` compila `kernel-uefi.efi`; `image` lo copia a
`esp/EFI/BOOT/BOOTX64.EFI`, construye el userland si falta y copia
`initramfs.cpio`; `run` arranca QEMU/OVMF; `screenshot` verifica píxeles.

`dist` empaqueta el árbol fuente en `dist/kavrion-kernel-src-<pkgver>.tar.zst`
(o `.tar.gz` si no hay `zstd`), escribe `SHA256SUMS` y `dist/README`. Incluye
`Cargo.toml`, `Cargo.lock`, `.cargo/`, `vendor/`, `libs/`, `scripts/env.sh` y
todos los `repos/kernel*`; excluye `target/`, `esp/`, `.git`, logs, paquetes y
`repos/kernel-tests/userland/build/`. `--out` cambia el directorio de salida
(relativo a la raíz del workspace), `--release` ejecuta antes
`cargo xtask image --release`, y `--with-kbi` añade `kbi/kernel.efi` e
`kbi/initramfs.cpio` desde `esp/EFI/BOOT/`.
