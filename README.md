# kernel-tools

`xtask` del workspace: orquesta build, test, clippy, stub UEFI, imagen, QEMU y
el tarball de release. Sin dependencias externas (solo `std`); es un binario de
host, no un crate `no_std`.

Estado: `src/main.rs` (dispatch y comandos de build/QEMU) más `src/dist.rs`
(archivo reproducible); once comandos y tests unitarios de host. Se valida con
los smokes de `kernel-tests`, `cargo test -p kernel-tools` y la ejecución
manual.

| Documento | Contenido |
|---|---|
| [`docs/proposito-y-estado.md`](docs/proposito-y-estado.md) | Propósito, estado y límite de tamaño. |
| [`docs/comandos.md`](docs/comandos.md) | Lista de comandos y qué hace cada uno. |
| [`docs/reglas-y-workspace.md`](docs/reglas-y-workspace.md) | Reglas de operación, detección de OVMF y nota de workspace. |
| [`docs/licencia.md`](docs/licencia.md) | Licencia doble y archivos de licencia. |
| [`docs/tecnica.md`](docs/tecnica.md) | Diseño, tabla de comandos, detección de OVMF y próximos pasos. |
| [`docs/estructura.md`](docs/estructura.md) | Árbol, zonas de `src/main.rs` y dónde añadir comandos. |

Portal de documentación: [`docs/README.md`](docs/README.md) (índice y estado).

Licencia: doble GPL-3.0-or-later o comercial Kavrion - X - Xscriptor; ver [`LICENSE`](LICENSE), [`LICENSE-GPL-3.0`](LICENSE-GPL-3.0) y [`COMMERCIAL.md`](COMMERCIAL.md).

## `kma-sign`

`cargo xtask kma-sign <module.kmod> [--seed-hex HEX]` calcula el digest canónico
de KMA (SHA-512 con `.kma.signature` a cero), firma con Ed25519 y escribe la
firma y el `key_id` (`SHA-512(pubkey)[..16]`) en la sección. La semilla por
defecto es la clave de desarrollo de los fixtures, no una clave de producción.
