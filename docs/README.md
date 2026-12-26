# kernel-tools — documentación

Esta carpeta documenta `kernel-tools`, el `xtask` del workspace: un binario de
host (`std` únicamente) que compila el kernel y el stub UEFI, prepara la ESP de
staging, arranca QEMU/OVMF y verifica el framebuffer. No contiene lógica de
kernel ni código `no_std`.

La implementación vive en [`src/main.rs`](../src/main.rs) (dispatch, build e
imagen/QEMU) y [`src/dist.rs`](../src/dist.rs) (tarball de release); este índice
explica qué documento abrir, qué hace cada comando y cómo se verifica. El
detalle de diseño está en [`tecnica.md`](tecnica.md) y la organización física en
[`estructura.md`](estructura.md).

## Estado actual

- Un único binario `xtask` declarado en [`../Cargo.toml`](../Cargo.toml), sin
  dependencias externas.
- Comandos: `help`, `check`, `test`, `clippy`, `build`, `uefi`, `image`, `run`,
  `screenshot`, `dist` y `kma-sign` (once comandos).
- `uefi` compila el PE; `image` lo copia a `esp/EFI/BOOT/BOOTX64.EFI` y añade
  el initramfs si existe. `run` y `screenshot` preparan la imagen antes de
  arrancar.
- `dist` genera `dist/kavrion-kernel-src-<pkgver>.tar.zst` (o `.tar.gz`),
  `SHA256SUMS` y `README` con el árbol fuente, `vendor/` y `libs/`; `--with-kbi`
  añade el PE y el initramfs generados por `image`.
- `kma-sign <module.kmod> [--seed-hex HEX]` valida el `.kmod` con `kma`, calcula
  el digest canónico con `.kma.signature` a cero, firma con Ed25519 y escribe
  firma (64 B) y `key_id` (`SHA-512(pubkey)[..16]`) en la sección; exige una
  sección `.kma.signature` de 80 B y acepta una semilla hexadecimal de 64
  caracteres (la semilla por defecto es la clave de desarrollo de los
  fixtures).
- Hay tests unitarios de host en `src/dist.rs`. La validación funcional se hace
  con los smokes de [`kernel-tests`](../../kernel-tests/docs/README.md) y con la
  ejecución manual de `cargo xtask`.
- `cargo xtask help` es la lista de referencia de comandos y argumentos.

## Inventario de documentos

| Documento | Propósito | Contenido y secciones clave | Cuándo abrirlo |
|---|---|---|---|
| [`../README.md`](../README.md) | Índice del repositorio | Enlaces a las páginas de `docs/` | Primera lectura |
| [`proposito-y-estado.md`](proposito-y-estado.md) | Propósito y estado | Qué es el xtask, tamaño de `src/main.rs` y validación actual | Primera lectura |
| [`comandos.md`](comandos.md) | Comandos | Lista de comandos y efecto de `uefi`, `image`, `run`, `screenshot` y `kma-sign` | Para usar el xtask |
| [`reglas-y-workspace.md`](reglas-y-workspace.md) | Reglas y workspace | Fuente única del build, OVMF, `--all-features` y resolución de la raíz | Antes de cambiar el comportamiento |
| [`licencia.md`](licencia.md) | Licencia | Doble licencia y archivos | Distribución |
| [`tecnica.md`](tecnica.md) | Diseño y comportamiento | Tabla de comandos, diseño, detección de OVMF, errores, screenshot y próximos pasos | Para entender qué hace un comando por dentro |
| [`estructura.md`](estructura.md) | Organización física | Árbol, zonas de `src/main.rs`, dónde añadir comandos o tests, artefactos y qué no debe entrar | Antes de modificar `main.rs` |
| [`../src/main.rs`](../src/main.rs) | Implementación | `main`, dispatch, `print_help`, `workspace_root`, helpers de cargo, imagen, QEMU y PPM | Para depurar o extender el xtask |
| [`../LICENSE`](../LICENSE) y [`../NOTICE`](../NOTICE) | Licencia y atribución | doble licencia GPL-3.0-or-later/comercial y copyright | Distribución |

## Mapa por tarea

| Necesito... | Comando | Dónde está el código | Resultado o verificación |
|---|---|---|---|
| Compilar la librería del kernel para bare metal | `cargo xtask build [--release]` | `build_kernel` | `cargo build -p kernel --target x86_64-unknown-none`; salida en `target/x86_64-unknown-none/<perfil>/` |
| Compilar el stub UEFI | `cargo xtask uefi [--release]` | `build_uefi` | `target/x86_64-unknown-uefi/<perfil>/kernel-uefi.efi`; no copia nada a `esp/` |
| Preparar la imagen de arranque | `cargo xtask image [--release]` | `prepare_image` | Copia el PE a `esp/EFI/BOOT/BOOTX64.EFI`; construye el userland si falta el initramfs y lo copia a `esp/EFI/BOOT/initramfs.cpio` |
| Arrancar QEMU de forma interactiva | `cargo xtask run [--release]` | `run_qemu` | Prepara la imagen y arranca QEMU/OVMF con serie en `stdio`, sin ventana |
| Verificar el framebuffer | `cargo xtask screenshot [--release]` | `run_screenshot`, `check_screenshot` | Prepara la imagen, pide un `screendump` por el monitor Unix y valida consola monocroma con píxeles de texto en el PPM |
| Generar el tarball de release | `cargo xtask dist [--out DIR] [--release] [--with-kbi]` | `dist::run`, `dist::populate`, `dist::compress` | `dist/kavrion-kernel-src-<pkgver>.tar.zst` (o `.gz`), `SHA256SUMS` y `README` |
| Firmar un módulo KMA | `cargo xtask kma-sign <module.kmod> [--seed-hex HEX]` | `sign_kma_module` en `src/main.rs` | Actualiza `.kma.signature` (firma Ed25519 + `key_id`) e imprime `public`/`key_id`; validar con `cargo test -p kma --test fixture --offline` |
| Ejecutar checks del workspace | `cargo xtask check`, `cargo xtask test`, `cargo xtask clippy` | `run_cargo` | Propagan el código de salida de `cargo` |
| Añadir un comando | — | `main` y `print_help` | Ver [`estructura.md`](estructura.md) §3 |
| Añadir un helper puro o un test | — | `src/main.rs` o el módulo del dominio | Añade `#[cfg(test)] mod tests`; ejecuta `cargo test -p kernel-tools` |

## Comandos y artefactos

| Comando | Acción exacta | Artefactos o efectos |
|---|---|---|
| `cargo xtask help` | Muestra la ayuda integrada; es también el comando por defecto | Ninguno |
| `cargo xtask check` | `cargo check --workspace` | Caché de `target/` |
| `cargo xtask test` | `cargo test --workspace` | Caché de `target/` |
| `cargo xtask clippy` | `cargo clippy --workspace --all-targets -- -D warnings` | Caché de `target/` |
| `cargo xtask build [--release]` | Compila `kernel` para `x86_64-unknown-none` | `target/x86_64-unknown-none/<perfil>/` |
| `cargo xtask uefi [--release]` | Compila `kernel-uefi` con la feature `uefi` | `target/x86_64-unknown-uefi/<perfil>/kernel-uefi.efi` |
| `cargo xtask image [--release]` | Ejecuta `uefi`, copia el PE a la ESP de staging y copia el initramfs si existe | `esp/EFI/BOOT/BOOTX64.EFI`, `esp/EFI/BOOT/initramfs.cpio` |
| `cargo xtask run [--release]` | Ejecuta `image` y arranca QEMU/OVMF | Consola serie en `stdio`; QEMU `q35`, 2 GiB, 2 CPUs, sin display |
| `cargo xtask screenshot [--release]` | Ejecuta `image`, arranca QEMU sin display y verifica el PPM | `/tmp/kernel-screenshot.ppm`, log serie y monitor temporales |
| `cargo xtask dist [--out DIR] [--release] [--with-kbi]` | Empaqueta el árbol fuente y genera checksums con herramientas del sistema | `dist/…tar.zst` (o `.gz`), `dist/SHA256SUMS`, `dist/README`; con `--with-kbi`, `kbi/kernel.efi` e `kbi/initramfs.cpio` dentro del tar |
| `cargo xtask kma-sign <module.kmod> [--seed-hex HEX]` | Valida y firma `.kma.signature` de un `.kmod` con Ed25519 usando `kma::canonical_digest` | Modifica el `.kmod` en sitio; imprime `public` y `key_id`; semilla por defecto de desarrollo (no producción) |

`dist` incluye `Cargo.toml`, `Cargo.lock`, `.cargo/`, `rust-toolchain.toml`,
`vendor/`, `libs/`, `scripts/env.sh` y todos los `repos/kernel*`, y excluye
`target/`, `esp/`, `.git`, logs, paquetes y `repos/kernel-tests/userland/build/`.
El tar usa entradas ordenadas, mtime fijo (`SOURCE_DATE_EPOCH`, 0 por defecto) y
owner/group 0; por eso dos ejecuciones producen el mismo SHA-256. `--release`
ejecuta antes `cargo xtask image --release`; `--with-kbi` exige que
`esp/EFI/BOOT/` contenga el PE y el initramfs.

`image` busca el initramfs en `repos/kernel-tests/userland/build/initramfs.cpio`.
Si no existe, intenta ejecutar `repos/kernel-tests/userland/build.sh` y, si el
script falta o falla, avisa y deja la ESP sin initramfs. No es un error fatal
para el comando, pero `run` no tendrá userland que cargar.

## Flags y entorno

- `--release` selecciona el perfil `release` en `build`, `uefi`, `image`, `run`
  y `screenshot`; en `dist` ejecuta antes `image --release`. Sin el flag se usa
  `debug`.
- `kma-sign` recibe la ruta del `.kmod` como primer argumento y
  `--seed-hex HEX` (64 caracteres hexadecimales = 32 bytes) opcional; sin
  semilla usa la clave de desarrollo de los fixtures.
- Los argumentos extra de `build`, `uefi`, `image`, `run` y `screenshot` se
  reenvían a `cargo build`, por lo que `--offline` funciona en esos comandos.
  `check`, `test`, `clippy` y `dist` no reenvían argumentos.
- `dist` usa `zstd` si está disponible y, si no, `gzip`; `--out` es relativo a
  la raíz del workspace salvo que se pase una ruta absoluta.
- `uefi` solo compila; el staging en `esp/` lo hace `image`. El texto de
  `help` dice que `uefi` también hace staging, pero el código de `build_uefi`
  no copia archivos.
- OVMF se busca en rutas fijas: `OVMF_CODE.4m.fd`/`OVMF_VARS.4m.fd` y
  `OVMF_CODE.fd`/`OVMF_VARS.fd` bajo `/usr/share/edk2/x64/`, y
  `OVMF_CODE.fd`/`OVMF_VARS.fd` bajo `/usr/share/OVMF/`. Las variables se
  copian a `/tmp/kernel-ovmf-vars.fd` para no tocar el firmware del sistema.
  El mensaje de error menciona `OVMF_CODE`/`OVMF_VARS`, pero `find_ovmf` no lee
  esas variables; los smokes de `kernel-tests` sí las aceptan.
- `screenshot` valida un PPM P6 de 8 bits monocromo con texto dibujado y sin píxeles de color
  (rojo, verde, azul y blanco) con tolerancia 8 por canal. No compara la imagen
  completa ni versiona el PPM.
- Los smokes usan variables propias (`BUSYBOX`, `EXT4`, `PARTITION`, `DYN`,
  `BASH`, `PTY`, `PTHREAD`, `SCREENSHOT`, etc.). No son flags del xtask; están
  documentadas en [`kernel-tests/qemu/README.md`](../../kernel-tests/qemu/README.md).

## Tests y verificación

`src/dist.rs` incluye tests unitarios de opciones, `pkgver` y filtros. El crate
se compila y prueba con:

```bash
source scripts/env.sh
cargo test -p kernel-tools
cargo clippy -p kernel-tools --all-targets -- -D warnings
```

La validación real del comportamiento es manual y e2e:

```bash
cargo xtask help
cargo xtask check
cargo xtask uefi --release
cargo xtask image
cargo xtask run
cargo xtask screenshot
cargo xtask dist
cargo xtask kma-sign <module.kmod>
cd dist && sha256sum -c SHA256SUMS
```

Los smokes de arranque, virtio, ext4, overlay y userland viven en
[`kernel-tests`](../../kernel-tests/docs/README.md); no se ejecutan desde este
crate. Si añades un helper puro, incluye tests unitarios en el módulo que lo
contenga.

## Límites y próximos pasos

- **Dos archivos**: `src/main.rs` (535 líneas) y `src/dist.rs` (598), por
  debajo del límite blando de 600 por archivo. Si un dominio crece, divídelo
  (`image.rs`, `qemu.rs`, `screenshot.rs`, `cargo.rs`) según
  [`estructura.md`](estructura.md) §3.
- **Tests parciales de host**: `dist` tiene tests unitarios; los comandos de
  build/QEMU se cubren de forma manual y e2e.
- **Sin imagen de disco**: `image` prepara un árbol `esp/` con FAT simulada por
  QEMU (`fat:rw:esp`), no una imagen GPT/ESP real con partición FAT.
- **Sin `boot-test` dedicado**: el arranque con timeout y log vive en
  `kernel-tests/qemu/boot-smoke.sh`, no en un subcomando del xtask.
- **Sin `package`**: no invoca `makepkg` ni [`kernel-packaging`](../../kernel-packaging/docs/README.md);
  `dist` solo produce el tarball fuente que consume ese flujo.
- **`PKGBUILD` sin `source=()`**: el empaquetado sigue construyendo desde el
  workspace o desde artefactos locales, no desde el tarball descargado.
- **OVMF fijo**: no hay override por variable de entorno dentro del xtask.
- Próximos pasos razonables: imagen GPT/ESP real, comando `boot-test` con
  timeout, comando `package` y matriz de CI (el boceto vive en
  `kernel-tests/ci/`).

## Documentos relacionados

- [`kernel/docs/README.md`](../../kernel/docs/README.md): composition root,
  arranque, syscalls y módulos que el xtask compila.
- [`kernel-tests/docs/README.md`](../../kernel-tests/docs/README.md) y
  [`kernel-tests/qemu/README.md`](../../kernel-tests/qemu/README.md): smokes,
  requisitos de QEMU/OVMF y fixtures.
- [`kernel-packaging/docs/README.md`](../../kernel-packaging/docs/README.md):
  empaquetado Arch, mkinitcpio, UKI y firma.
- [`kernel-boot/docs/README.md`](../../kernel-boot/docs/README.md): contrato de
  `BootInfo` que consume la imagen.

## Cómo mantener este índice

1. Al añadir o cambiar un comando, actualiza `print_help`, `comandos.md` y
   este documento; si genera artefactos, añádelos a la tabla.
2. Al cambiar la detección de OVMF o los argumentos de QEMU, actualiza
   `tecnica.md` y la sección de flags.
3. Al extraer código de `src/main.rs`, actualiza
   [`estructura.md`](estructura.md) §3 y añade tests de host para los helpers
   puros.
4. No dupliques la tabla de smokes de `kernel-tests`: enlaza su README y
   mantén aquí solo los comandos que invoca el xtask.
5. Verifica que los enlaces relativos resuelven y que no se versionan
   artefactos, logs, PPM ni rutas locales.
