# Reglas y workspace

## Reglas

- Es la única fuente de verdad del build local.
- No implementa lógica de kernel; solo invoca `cargo`/QEMU.
- Detecta OVMF en `/usr/share/edk2/x64/` y `/usr/share/OVMF/` (`.4m.fd` primero
  cuando existe) y copia las VARS a `/tmp/kernel-ovmf-vars.fd`.
- No usa `--all-features`: el stub UEFI se compila con su target y feature.

## Workspace

This repository is a member of the Kavrion kernel workspace. The binary resolves
the workspace root from its own location and runs `cargo`/QEMU there; check out
the full workspace to use `cargo xtask`.
