# kernel-tools — documentación

`kernel-tools` es el `xtask` del workspace: un binario `std` que orquesta las
tareas locales de compilación, test, clippy, build UEFI, staging de la imagen,
arranque en QEMU/OVMF y verificación del framebuffer. No implementa lógica de
kernel; solo invoca `cargo` y QEMU con los argumentos correctos.

## Estado

- Un único binario `xtask` en `src/main.rs` (439 líneas), sin dependencias
  externas.
- Comandos: `check`, `test`, `clippy`, `build`, `uefi`, `image`, `run`,
  `screenshot` y `help`.
- `image` compila el stub UEFI, lo copia a `esp/EFI/BOOT/BOOTX64.EFI`,
  construye el userland si falta el initramfs y lo copia a `esp/`.
- `run` reutiliza `image` y arranca QEMU con serie a `stdio`.
- `screenshot` reutiliza `image`, arranca QEMU sin pantalla, pide `screendump`
  por el monitor Unix y verifica cuatro bandas RGB/W en el PPM.
- No hay tests de host en el crate actualmente; la validación funcional es la
  matriz e2e de `kernel-tests`.

## Índice

| Documento | Qué contiene |
|---|---|
| [`../README.md`](../README.md) | Comandos, reglas y uso rápido. |
| [`tecnica.md`](tecnica.md) | Diseño, tabla de comandos, detección de OVMF, errores y estado. |
| [`estructura.md`](estructura.md) | Árbol, responsabilidad de cada archivo, dónde añadir comandos/tests y qué no debe entrar. |

## Por dónde empezar

Desde la raíz del workspace:

```bash
source scripts/env.sh
cargo xtask help
cargo xtask image
cargo xtask run
```

La ayuda integrada lista los comandos y argumentos. Para el detalle de cada
paso, consulta `tecnica.md`; para saber dónde añadir un comando nuevo, consulta
`estructura.md`.

## Convenciones

- Documentación en español; código, identificadores y comentarios técnicos en
  inglés.
- Solo `std`; no se añaden crates externos.
- Los comandos propagan el código de salida de `cargo`/QEMU y fallan con un
  mensaje claro si falta una herramienta, OVMF o un artefacto.
- `esp/`, `target/` y los ficheros temporales de `/tmp` son artefactos locales;
  no se versionan.
- No usar `--all-features`: el stub UEFI se compila con su target y la feature
  `uefi`.
