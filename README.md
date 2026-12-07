# kernel-tools

`xtask` del workspace: orquesta build, test, clippy, stub UEFI, imagen y QEMU.
Sin dependencias externas (solo `std`).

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
`esp/EFI/BOOT/BOOTX64.EFI`; `run` arranca QEMU/OVMF con ese `esp`;
`screenshot` captura el framebuffer y verifica cuatro bandas por píxeles.

## Reglas

- Es la única fuente de verdad del build local.
- No implementa lógica de kernel; solo invoca `cargo`/QEMU.
- Detecta OVMF en `/usr/share/edk2/x64/` (`.4m.fd` primero) y copia las VARS a
  `/tmp/kernel-ovmf-vars.fd`.
- No usa `--all-features`: el stub UEFI se compila con su target y feature.

## License

GPL-3.0-or-later. Copyright (C) 2026 xscriptor <x@xscriptor.com>. See `LICENSE`.

## Workspace

This repository is part of the Kavrion kernel workspace. Cross-repo crates use
sibling path dependencies (`../kernel-*`); check out the full workspace to build.
