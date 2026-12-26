# kernel-tools — documentación técnica

**Versión:** 0.3 · **Estado:** implementado; tests unitarios de host en `src/dist.rs`

Documentación relacionada: [`comandos.md`](comandos.md) (comandos) y [`reglas-y-workspace.md`](reglas-y-workspace.md) (reglas y workspace),
[`estructura.md`](estructura.md) (árbol y límites) y
[`README.md` de docs](README.md) (índice).

## 1. Propósito

Automatizar el ciclo local: compilar, testear, generar la imagen UEFI y
arrancar en QEMU/OVMF. Es el equivalente a `cargo xtask` de otros proyectos.

## 2. Interfaz

| Comando | Acción |
|---|---|
| `check` | `cargo check --workspace` |
| `test` | `cargo test --workspace` |
| `clippy` | `cargo clippy --workspace --all-targets -- -D warnings` |
| `build` | compila `kernel` para `x86_64-unknown-none` |
| `uefi` | compila `kernel-uefi.efi` (`--features uefi`) |
| `image` | compila el stub, lo copia a `esp/EFI/BOOT/BOOTX64.EFI`, construye el userland si falta y copia `initramfs.cpio` |
| `run` | `image` + QEMU/OVMF con serie a `stdio` |
| `screenshot` | `image` + QEMU + `screendump` + verificación de píxeles |
| `dist` | tarball fuente reproducible, `SHA256SUMS` y `README` en `dist/` |
| `kma-sign` | firma Ed25519 de `.kma.signature` en un `.kmod` (`--seed-hex HEX` opcional) |

## 3. Diseño

- `std` únicamente; sin crates.
- `std::process::Command` para invocar `cargo`/QEMU.
- Códigos de salida propagados; CI puede usar `cargo xtask check`.
- `image` reutiliza `userland/build.sh` de `kernel-tests` si falta
  `initramfs.cpio`; si el script no existe o falla, avisa y deja la ESP sin
  initramfs.
- OVMF se detecta en `/usr/share/edk2/x64/` y `/usr/share/OVMF/` (`.4m.fd`
  primero cuando existe) y las VARS se copian a `/tmp/kernel-ovmf-vars.fd` para
  no tocar el firmware del sistema.
- `esp/` es un artefacto local en la raíz del workspace (ignorado por git).
- `screenshot` espera `kernel: framebuffer `, pide `screendump` por el monitor
  Unix y valida un PPM P6 monocromo con texto y sin bandas de color.
- `dist` vive en `src/dist.rs`: copia a un staging temporal solo las rutas
  seleccionadas, omite artefactos y usa `tar`, `zstd`/`gzip` y `sha256sum` del
  sistema. El tar se genera con `--sort=name`, `--mtime=@SOURCE_DATE_EPOCH`
  (0 por defecto), `--owner=0 --group=0 --numeric-owner`; `--release` ejecuta
  `image --release` y `--with-kbi` añade el PE y el initramfs de `esp/`.
- `src/main.rs` conserva el dispatch y los comandos de build/QEMU, además de
  `sign_kma_module` (`kma-sign`); `dist.rs` tiene tests unitarios de parsing,
  versión y filtros. Los e2e viven en `kernel-tests`.

## 4. Próximos pasos

1. `image`: imagen GPT/ESP real con partición FAT y kernel + initramfs; hoy
   solo se prepara el árbol `esp/`.
2. `boot-test`: comando dedicado con timeout y log; hoy el smoke equivalente
   vive en `kernel-tests/qemu/boot-smoke.sh`.
3. `screenshot`: ya implementado (screendump + PPM monocromo con texto).
4. `dist`: ya implementado; el `PKGBUILD` todavía se construye desde el
   workspace o desde artefactos locales, no desde `source=()` del tarball.
5. `package`: invocar `makepkg` en `kernel-packaging`.
6. CI: matriz QEMU/OVMF; el boceto actual está en `kernel-tests/ci/`.
