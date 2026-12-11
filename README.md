# kernel-tools

`xtask` del workspace: orquesta build, test, clippy, stub UEFI, imagen y QEMU.
Sin dependencias externas (solo `std`). Es un binario de host, no un crate
`no_std` ni parte del kernel.

Documentación: [`docs/README.md`](docs/README.md) (índice y estado),
[`docs/tecnica.md`](docs/tecnica.md) (diseño y comandos) y
[`docs/estructura.md`](docs/estructura.md) (árbol, límites y dónde añadir
comandos).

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
```

`uefi` compila `kernel-uefi.efi`; `image` lo copia a
`esp/EFI/BOOT/BOOTX64.EFI`, construye el userland si falta y copia
`initramfs.cpio`; `run` arranca QEMU/OVMF; `screenshot` verifica píxeles.

## Estado

- Un único `src/main.rs` con el dispatch y todos los comandos; 439 líneas, por
  debajo del límite blando de 600.
- Sin tests de host en el crate actualmente. La validación funcional se hace
  con los smokes de `kernel-tests` y con la ejecución manual de `cargo xtask`.
- `cargo xtask help` es la lista de referencia de comandos.

## Reglas

- Es la única fuente de verdad del build local.
- No implementa lógica de kernel; solo invoca `cargo`/QEMU.
- Detecta OVMF en `/usr/share/edk2/x64/` y `/usr/share/OVMF/` (`.4m.fd` primero
  cuando existe) y copia las VARS a `/tmp/kernel-ovmf-vars.fd`.
- No usa `--all-features`: el stub UEFI se compila con su target y feature.

## License

Doble licencia: GPL-3.0-or-later o comercial Kavrion - X - Xscriptor. Copyright (C) 2026 Kavrion - X - Xscriptor <x@xscriptor.com>. See `LICENSE`, `LICENSE-GPL-3.0` and `COMMERCIAL.md`.

## Workspace

This repository is a member of the Kavrion kernel workspace. The binary resolves
the workspace root from its own location and runs `cargo`/QEMU there; check out
the full workspace to use `cargo xtask`.
