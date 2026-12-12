# Propósito y estado

`xtask` del workspace: orquesta build, test, clippy, stub UEFI, imagen y QEMU.
Sin dependencias externas (solo `std`). Es un binario de host, no un crate
`no_std` ni parte del kernel.

Documentación: [README.md](README.md) (índice y estado),
[tecnica.md](tecnica.md) (diseño y comandos) y
[estructura.md](estructura.md) (árbol, límites y dónde añadir
comandos).

## Estado

- `src/main.rs` conserva el dispatch, build, imagen/QEMU y screenshot;
  `src/dist.rs` implementa el tarball de release reproducible.
- `src/dist.rs` tiene tests unitarios (opciones, `pkgver`, filtros). La
  validación funcional de build/QEMU se hace con los smokes de `kernel-tests` y
  con la ejecución manual de `cargo xtask`.
- `cargo xtask dist` genera `dist/kavrion-kernel-src-<pkgver>.tar.zst` (o
  `.tar.gz`), `SHA256SUMS` y `README`; `--with-kbi` añade el PE y el initramfs.
- `cargo xtask help` es la lista de referencia de comandos.
