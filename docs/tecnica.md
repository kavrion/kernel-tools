# kernel-tools — documentación técnica

**Versión:** 0.2 · **Estado:** implementado; sin tests de host en el crate

Documentación relacionada: [`README.md`](../README.md) (comandos y uso),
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
  Unix y valida un PPM P6 con cuatro bandas y tolerancia 8.
- No hay tests de host en `src/main.rs`; los helpers puros que se añadan deben
  incluir `#[cfg(test)] mod tests`. Los e2e viven en `kernel-tests`.

## 4. Próximos pasos

1. `image`: imagen GPT/ESP real con partición FAT y kernel + initramfs; hoy
   solo se prepara el árbol `esp/`.
2. `boot-test`: comando dedicado con timeout y log; hoy el smoke equivalente
   vive en `kernel-tests/qemu/boot-smoke.sh`.
3. `screenshot`: ya implementado (screendump + PPM + bandas RGB/W).
4. `package`: invocar `makepkg` en `kernel-packaging`.
5. CI: matriz QEMU/OVMF; el boceto actual está en `kernel-tests/ci/`.
