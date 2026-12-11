# kernel-tools — documentación

Esta carpeta documenta `kernel-tools`, el `xtask` del workspace: un binario de
host (`std` únicamente) que compila el kernel y el stub UEFI, prepara la ESP de
staging, arranca QEMU/OVMF y verifica el framebuffer. No contiene lógica de
kernel ni código `no_std`.

La implementación vive en un único [`src/main.rs`](../src/main.rs); este índice
explica qué documento abrir, qué hace cada comando y cómo se verifica. El
detalle de diseño está en [`tecnica.md`](tecnica.md) y la organización física en
[`estructura.md`](estructura.md).

## Estado actual

- Un único binario `xtask` declarado en [`../Cargo.toml`](../Cargo.toml), con
  `src/main.rs` de 439 líneas y sin dependencias externas.
- Comandos: `help`, `check`, `test`, `clippy`, `build`, `uefi`, `image`, `run`
  y `screenshot`.
- `uefi` compila el PE; `image` lo copia a `esp/EFI/BOOT/BOOTX64.EFI` y añade
  el initramfs si existe. `run` y `screenshot` preparan la imagen antes de
  arrancar.
- No hay tests de host en el crate. La validación funcional se hace con los
  smokes de [`kernel-tests`](../../kernel-tests/docs/README.md) y con la
  ejecución manual de `cargo xtask`.
- `cargo xtask help` es la lista de referencia de comandos y argumentos.

## Inventario de documentos

| Documento | Propósito | Contenido y secciones clave | Cuándo abrirlo |
|---|---|---|---|
| [`../README.md`](../README.md) | Vista rápida | Comandos, estado, reglas de OVMF y notas de workspace | Primera lectura |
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
| Verificar el framebuffer | `cargo xtask screenshot [--release]` | `run_screenshot`, `check_screenshot` | Prepara la imagen, pide un `screendump` por el monitor Unix y valida cuatro bandas RGB/W en el PPM |
| Ejecutar checks del workspace | `cargo xtask check`, `cargo xtask test`, `cargo xtask clippy` | `run_cargo` | Propagan el código de salida de `cargo` |
| Añadir un comando | — | `main` y `print_help` | Ver [`estructura.md`](estructura.md) §3 |
| Añadir un helper puro o un test | — | `src/main.rs` | Añade `#[cfg(test)] mod tests`; ejecuta `cargo test -p kernel-tools` |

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

`image` busca el initramfs en `repos/kernel-tests/userland/build/initramfs.cpio`.
Si no existe, intenta ejecutar `repos/kernel-tests/userland/build.sh` y, si el
script falta o falla, avisa y deja la ESP sin initramfs. No es un error fatal
para el comando, pero `run` no tendrá userland que cargar.

## Flags y entorno

- `--release` selecciona el perfil `release` en `build`, `uefi`, `image`, `run`
  y `screenshot`. Sin el flag se usa `debug`.
- Los argumentos extra de `build`, `uefi`, `image`, `run` y `screenshot` se
  reenvían a `cargo build`, por lo que `--offline` funciona en esos comandos.
  `check`, `test` y `clippy` no reenvían argumentos.
- `uefi` solo compila; el staging en `esp/` lo hace `image`. El texto de
  `help` dice que `uefi` también hace staging, pero el código de `build_uefi`
  no copia archivos.
- OVMF se busca en rutas fijas: `OVMF_CODE.4m.fd`/`OVMF_VARS.4m.fd` y
  `OVMF_CODE.fd`/`OVMF_VARS.fd` bajo `/usr/share/edk2/x64/`, y
  `OVMF_CODE.fd`/`OVMF_VARS.fd` bajo `/usr/share/OVMF/`. Las variables se
  copian a `/tmp/kernel-ovmf-vars.fd` para no tocar el firmware del sistema.
  El mensaje de error menciona `OVMF_CODE`/`OVMF_VARS`, pero `find_ovmf` no lee
  esas variables; los smokes de `kernel-tests` sí las aceptan.
- `screenshot` valida un PPM P6 de 8 bits y muestrea el centro de cuatro bandas
  (rojo, verde, azul y blanco) con tolerancia 8 por canal. No compara la imagen
  completa ni versiona el PPM.
- Los smokes usan variables propias (`BUSYBOX`, `EXT4`, `PARTITION`, `DYN`,
  `BASH`, `PTY`, `PTHREAD`, `SCREENSHOT`, etc.). No son flags del xtask; están
  documentadas en [`kernel-tests/qemu/README.md`](../../kernel-tests/qemu/README.md).

## Tests y verificación

No hay `#[cfg(test)]` en `kernel-tools` actualmente. El crate compila con:

```bash
source scripts/env.sh
cargo check -p kernel-tools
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
```

Los smokes de arranque, virtio, ext4, overlay y userland viven en
[`kernel-tests`](../../kernel-tests/docs/README.md); no se ejecutan desde este
crate. Si añades un helper puro (por ejemplo, un parser de PPM o de flags),
incluye tests unitarios en `src/main.rs` o en el módulo que lo extraiga.

## Límites y próximos pasos

- **Un solo archivo**: `src/main.rs` tiene 439 líneas, por debajo del límite
  blando de 600. Si se acerca al límite, divide por dominio
  (`image.rs`, `qemu.rs`, `screenshot.rs`, `cargo.rs`) según
  [`estructura.md`](estructura.md) §3.
- **Sin tests de host**: el crate no prueba sus helpers. La cobertura actual es
  manual y e2e.
- **Sin imagen de disco**: `image` prepara un árbol `esp/` con FAT simulada por
  QEMU (`fat:rw:esp`), no una imagen GPT/ESP real con partición FAT.
- **Sin `boot-test` dedicado**: el arranque con timeout y log vive en
  `kernel-tests/qemu/boot-smoke.sh`, no en un subcomando del xtask.
- **Sin `package`**: no invoca `makepkg` ni [`kernel-packaging`](../../kernel-packaging/docs/README.md).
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

1. Al añadir o cambiar un comando, actualiza `print_help`, el README raíz y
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
