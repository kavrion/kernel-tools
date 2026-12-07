# kernel-tools — documentación técnica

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
| `image` | copia el stub a `esp/EFI/BOOT/BOOTX64.EFI` |
| `run` | `image` + QEMU/OVMF con serie a stdio |
| `screenshot` | QEMU + `screendump` + verificación de píxeles |

## 3. Diseño

- `std` únicamente; sin crates.
- `std::process::Command` para invocar `cargo`/QEMU.
- Códigos de salida propagados; CI puede usar `cargo xtask check`.
- OVMF se detecta en `/usr/share/edk2/x64/` (`.4m.fd` primero) y las VARS se
  copian a `/tmp/kernel-ovmf-vars.fd` para no tocar el firmware del sistema.
- `esp/` es un artefacto local (ignorado por git).

## 4. Próximos pasos

1. `image`: imagen GPT/ESP real con initramfs + kernel.
2. `boot-test`: smoke automatizado con timeout y log.
3. `screenshot`: ya implementado (screendump + PPM + bandas RGB/W).
4. `package`: invocar `makepkg` en `kernel-packaging`.
5. CI: matriz QEMU/OVMF.
