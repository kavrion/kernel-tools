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
cargo xtask kma-sign <module.kmod> [--seed-hex HEX]
```

`uefi` compila `kernel-uefi.efi`; `image` lo copia a
`esp/EFI/BOOT/BOOTX64.EFI`, construye el userland si falta y copia
`initramfs.cpio`; `run` arranca QEMU/OVMF; `screenshot` verifica píxeles.

`kma-sign` valida un módulo `.kmod` con `kma`, calcula el digest canónico
(SHA-512 con `.kma.signature` a cero), firma con Ed25519 y escribe en la
sección `.kma.signature` la firma de 64 bytes y el `key_id` de 16 bytes
(`SHA-512(pubkey)[..16]`). Argumentos: ruta del `.kmod`, opcionalmente
`--seed-hex HEX` con exactamente 64 dígitos hexadecimales (32 bytes); la
semilla por defecto (`0x4b` repetido 32 veces) es la clave de desarrollo de los
fixtures, no una clave de producción. Requiere que el `.kmod` incluya una
sección `.kma.signature` de 80 bytes e imprime `public` y `key_id`.

`dist` empaqueta el árbol fuente en `dist/kavrion-kernel-src-<pkgver>.tar.zst`
(o `.tar.gz` si no hay `zstd`), escribe `SHA256SUMS` y `dist/README`. Incluye
`Cargo.toml`, `Cargo.lock`, `.cargo/`, `vendor/`, `libs/`, `scripts/env.sh` y
todos los `repos/kernel*`; excluye `target/`, `esp/`, `.git`, logs, paquetes y
`repos/kernel-tests/userland/build/`. `--out` cambia el directorio de salida
(relativo a la raíz del workspace), `--release` ejecuta antes
`cargo xtask image --release`, y `--with-kbi` añade `kbi/kernel.efi` e
`kbi/initramfs.cpio` desde `esp/EFI/BOOT/`.
