# kernel-tools — estructura

Este documento describe el contenido del `xtask`, la responsabilidad de cada
parte de `src/main.rs` y cómo añadir comandos sin convertirlo en un cajón de
sastre. `kernel-tools` es una herramienta de host: no contiene lógica de kernel
ni código `no_std`.

## 1. Árbol

```text
kernel-tools/
├── Cargo.toml             # Binario xtask; edition 2024, doble licencia GPL/comercial
├── README.md              # índice del repo y enlaces a docs/
├── LICENSE                # Doble licencia GPL-3.0-or-later/comercial
├── NOTICE                 # Copyright y atribución
├── rust-toolchain.toml    # Toolchain 1.100.0 y targets del workspace
├── .gitignore             # Ignora target/
├── docs/
│   ├── README.md          # Índice y punto de entrada
│   ├── proposito-y-estado.md # Propósito, estado y límite de tamaño
│   ├── comandos.md        # Lista de comandos y argumentos
│   ├── reglas-y-workspace.md # Reglas de operación y detección de OVMF
│   ├── licencia.md        # Licencia doble y archivos
│   ├── tecnica.md         # Diseño, comandos, OVMF y errores
│   └── estructura.md      # Este documento
└── src/
    ├── main.rs            # Dispatch, build, imagen, QEMU y screenshot
    └── dist.rs            # Tarball reproducible, SHA256SUMS y README
```

No hay carpeta `src/bin/`; el binario se declara en `Cargo.toml` como
`[[bin]] name = "xtask"` con `path = "src/main.rs"`. Los tests unitarios de
`dist` viven en `src/dist.rs`.

## 2. Responsabilidad de `src/main.rs`

| Zona | Responsabilidad |
|---|---|
| `main` | Lee `env::args()`, selecciona el comando y devuelve `ExitCode`. El comando por defecto es `help`. |
| `print_help` | Lista comandos y argumentos; es la ayuda que ve el usuario. |
| `workspace_root` | Sube dos niveles desde `CARGO_MANIFEST_DIR` (`repos/kernel-tools` -> raíz del workspace). |
| `run_cargo` / `cargo_status` | Ejecutan `cargo` en la raíz del workspace y propagan el resultado. |
| `build_kernel` | `cargo build -p kernel --target x86_64-unknown-none [--release]`. |
| `build_uefi` | `cargo build -p kernel --target x86_64-unknown-uefi --features uefi --bin kernel-uefi [--release]`. |
| `sign_kma_module` | Valida y firma `.kma.signature` de un `.kmod` con `kma::canonical_digest`/Ed25519 y `--seed-hex` opcional. |
| `prepare_image` | Compila el stub UEFI, lo copia a `esp/EFI/BOOT/BOOTX64.EFI`, ejecuta `userland/build.sh` si falta el initramfs y copia `initramfs.cpio` a `esp/`. |
| `find_ovmf` | Busca OVMF en las rutas habituales (`.4m.fd` primero) y devuelve `(CODE, VARS)`. |
| `run_qemu` | Prepara la imagen, copia las VARS a `/tmp/kernel-ovmf-vars.fd` y arranca QEMU con serie a `stdio`. |
| `run_screenshot` | Prepara la imagen, arranca QEMU con monitor Unix, espera el framebuffer, pide `screendump`, verifica el PPM y limpia el proceso. |
| `wait_for_serial`, `wait_for_file`, `connect_monitor` | Esperas acotadas con timeout para el arranque y el monitor. |
| `check_screenshot` | Valida el PPM P6: consola monocroma, sin píxeles de color y con píxeles de texto. |
| `dist::run` | Orquesta `dist`: opciones, versión de `PKGBUILD`, staging, tar, compresión, `SHA256SUMS` y `README`. |
| `dist::populate`, `copy_tree`, `should_skip` | Copian solo las rutas fuente y filtran `.git`, `target`, `esp`, logs y artefactos. |
| `dist::compress`, `sha256sum`, `pkgver` | Generan el archivo determinista y validan `pkgver`; tests unitarios en el módulo. |

`src/main.rs` tiene 535 líneas y `src/dist.rs` 598, por debajo del
límite blando de 600 por archivo. Si un dominio crece, divídelo antes de añadir
más responsabilidades.

## 3. Dónde añadir código nuevo

### Un subcomando nuevo

1. Añade la rama en el `match` de `main`.
2. Implementa una función `fn <comando>(args: &[String]) -> ExitCode` o
   `Result<_, String>` según el estilo del comando.
3. Añade la línea correspondiente en `print_help` y en el README.
4. Si el comando ejecuta un proceso, usa `Command` con `current_dir` en la raíz
   del workspace, propaga el código de salida y da un mensaje claro si falta la
   herramienta.
5. Si genera un artefacto, documéntalo en `estructura.md` y añade el patrón de
   ignorado si corresponde.

### Dividir `main.rs`

Cuando el archivo supere el límite blando:

- deja en `src/main.rs` solo el dispatch, `main`, `print_help` y helpers
  compartidos;
- mueve cada dominio a `src/<dominio>.rs` (`image.rs`, `qemu.rs`,
  `screenshot.rs`, `cargo.rs`);
- si un dominio crece, usa `src/<dominio>/mod.rs` con submódulos por
  responsabilidad;
- mantén las funciones puras (por ejemplo, el parser/validador de PPM) en un
  módulo pequeño y testeable.

### Un helper puro o una validación nueva

- Si no lanza procesos, aíslalo en una función pequeña y añade tests de host en
  `#[cfg(test)] mod tests` dentro del mismo archivo o módulo.
- No dupliques la lógica de OVMF, workspace o QEMU; reutiliza `find_ovmf`,
  `workspace_root` y los helpers de espera.

### Un cambio de imagen o arranque

- `prepare_image` es el único punto que conoce la ruta de la ESP y del
  initramfs; no hardcodees rutas en otros comandos.
- `cargo xtask screenshot` siempre usa `esp/` en la raíz del workspace; si el
  usuario pasa otra imagen, avisa y no mezcla salidas.
- Mantén la compatibilidad con `--release` y con `--offline` cuando el comando
  invoque `cargo`.

## 4. Dónde van los tests

- **Tests de host**: `src/dist.rs` incluye `#[cfg(test)] mod tests` para
  opciones, `pkgver` y filtros. Ejecuta `cargo test -p kernel-tools`. Al añadir
  helpers puros, sigue el mismo patrón en el archivo/módulo correspondiente.
- **Tests de integración/e2e**: en `kernel-tests` (`qemu/`), que ejerce la
  imagen y los smokes generados por `xtask`.
- **Prueba manual de comandos**: `cargo xtask help`, `cargo xtask check`,
  `cargo xtask test`, `cargo xtask uefi --release`, `cargo xtask image`,
  `cargo xtask run`, `cargo xtask dist` y `cargo xtask kma-sign <module.kmod>`.
- No añadas un test que dependa de QEMU/OVMF en este crate: esas pruebas
  pertenecen a `kernel-tests`.

## 5. Qué no debe entrar

- Lógica de kernel, drivers, syscalls, paginación o código `no_std`.
- Crates externos o dependencias de build; solo `std`.
- Rutas absolutas locales del workspace; usa `workspace_root()` y rutas
  relativas.
- Artefactos generados (`esp/`, `target/`, logs, PPM) versionados.
- Comandos que oculten errores de `cargo`/QEMU o que devuelvan éxito sin
  comprobar el artefacto esperado.
- `unwrap`/`expect` en el camino de error de un comando; devuelve `Result` o
  imprime un mensaje y `ExitCode::FAILURE`.
- `--all-features` para compilar el stub UEFI; usa el target y la feature
  `uefi`.

## 6. Artefactos generados e ignorados

| Ruta | Origen | Estado |
|---|---|---|
| `target/` | `cargo` | Ignorado por `.gitignore`. |
| `target/x86_64-unknown-uefi/<perfil>/kernel-uefi.efi` | `cargo xtask uefi` | Artefacto de build. |
| `esp/EFI/BOOT/BOOTX64.EFI` y `esp/EFI/BOOT/initramfs.cpio` | `cargo xtask image` | En la raíz del workspace; no se versiona en este repo. |
| `dist/kavrion-kernel-src-<pkgver>.tar.{zst,gz}`, `dist/SHA256SUMS`, `dist/README` | `cargo xtask dist` | Artefacto de release; no se versiona. |
| `/tmp/kernel-ovmf-vars.fd` | `run`/`screenshot` | Copia temporal de las variables OVMF. |
| `/tmp/kernel-screenshot.ppm`, `/tmp/kernel-screenshot-serial.log`, `/tmp/kernel-screenshot-monitor.sock` | `screenshot` | Temporales del sistema. |

`kernel-tools` no genera código fuente ni fixtures; si un comando necesita un
nuevo artefacto, documéntalo aquí y en `tecnica.md`.
