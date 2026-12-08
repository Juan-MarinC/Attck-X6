# X6 Control

Configurador libre y nativo (Rust) para el mouse **Attack Shark X6** y, por software, para **cualquier mouse**.

- **Attack Shark X6** (protocolo propio): DPI, polling rate, sensor, botones y macros guardados en el mouse.
- **Cualquier otro mouse**: se detecta e identifica (nombre USB, fabricante, VID:PID) y sus botones derecho, central,
  laterales y rueda se pueden reasignar a clics, teclas, combinaciones, multimedia o macros. Lo hace X6 Control en Windows
  (gancho global + SendInput) mientras está abierto, también oculto en la bandeja; vale para todos los mouse a la vez,
  porque Windows no dice cuál pulsó.
  DPI y polling de otras marcas necesitan su protocolo y aún no son compatibles.
- Perfiles, diagnóstico con Raw Input y la imagen del mouse detectado con un punto sobre cada botón.
- Segundo plano: cerrar la ventana la deja en la bandeja (Ajustes → Segundo plano) y puede iniciarse con Windows
  (`--tray`, valor `X6 Control` en `HKCU\...\CurrentVersion\Run`, que el desinstalador borra). Una sola instancia.

Sin dependencias del software del fabricante.

> Proyecto independiente, no afiliado a Attack Shark. El protocolo HID se documentó por interoperabilidad
> analizando el programa original (ver `re/`). Las imágenes de los mouse tienen licencia libre (ver `assets/devices/CREDITS.md`);
> si no hay foto libre del modelo exacto se muestra uno de forma parecida, indicado como referencia.

## Por qué es código abierto

- **El mouse es tuyo.** Poder configurarlo no debería depender de que el fabricante mantenga su programa.
- **Se puede revisar.** X6 Control intercepta los botones del mouse en todo Windows y puede arrancar con la sesión. Con algo
  así no basta con confiar: aquí se puede leer qué hace. No se conecta a internet y guarda todo en `%APPDATA%\X6Control`.
- **Nadie tiene todos los mouse.** Cada modelo habla su propio protocolo. Quien tenga uno puede añadirlo y le servirá a
  todos los que tengan el mismo.
- **Es tuyo para cambiarlo.** La licencia MIT permite usarlo, modificarlo, repartirlo e incluso venderlo, con una condición:
  conservar el aviso de licencia. Se ofrece sin garantía.

## Cómo funciona este repositorio

`main` es la versión que funciona. Cualquiera puede proponer un cambio, sin pedir permiso antes:

1. Haz un **fork** (tu copia del repositorio) y clónalo.
2. Crea una rama: `git checkout -b mi-cambio`.
3. Cambia lo que quieras y comprueba que `cargo test` pasa.
4. Abre un **pull request** y cuenta qué cambia y con qué mouse lo probaste. Se revisa, se comenta y, si encaja, se une a `main`.

GitHub compila y pasa los tests de cada pull request. Para publicar una versión se sube el número en `Cargo.toml` y en
`installer/x6control.iss` y se empuja una etiqueta (`git tag -a v2.4.0`): el instalador de Releases sale de ese mismo código.

¿No programas? También ayuda abrir un **issue** con un fallo o una idea, con el modelo y el VID:PID que sale en Resumen.
Y si prefieres llevarlo por otro camino, tu fork es tuyo: no hace falta que vuelva aquí.

| Quiero… | Empieza por |
|---|---|
| Añadir la foto de un mouse | `assets/devices/CREDITS.md` y `MODELS` en `src/viewer.rs` (solo imágenes con licencia libre) |
| Configurar la memoria de otro mouse | `src/protocol.rs` y `src/device.rs`; hoy solo conocen el X6 |
| Añadir una acción para los botones | `ACTION_GROUPS` en `src/data.rs` y `act_of` en `src/soft.rs` |
| Cambiar el aspecto | `src/theme.rs`: colores, tipografía y mandos |

Dos reglas: no subas programas de fabricantes ni su código descompilado, y lo que se escriba en la memoria de un mouse
tiene que haberse probado en ese modelo o quedar anotado en «Estado» como pendiente.

## Instalar

Si hay una versión publicada en [Releases](https://github.com/Juan-MarinC/Attck-X6/releases), descarga
`X6Control-Setup-x.y.z.exe` y ejecútalo; si no, compílalo como se explica abajo. Se instala para tu usuario (sin administrador),
con acceso directo en Inicio y desinstalador en Configuración → Aplicaciones.

## Compilar

Requisitos: Windows 10/11, [Rust](https://rustup.rs) y Visual Studio Build Tools (carga de trabajo C++, solo por el enlazador).

```powershell
git clone https://github.com/Juan-MarinC/Attck-X6.git
cd Attck-X6
cargo test                      # protocolo, perfiles, mandos e imágenes de dispositivos
cargo build --release           # target\release\x6-control.exe
ISCC installer\x6control.iss    # instalador (Inno Setup 6) en target\installer
```

## Estructura

| Archivo | Qué hace |
|---|---|
| `src/protocol.rs` | Reports HID del X6 (DPI, polling, botones, macros, eventos) con tests |
| `src/device.rs` | Conexión: hilo que lee eventos (batería, ACK, cambio de DPI), envía reports y lista los mouse |
| `src/mice.rs` | Detección de todos los mouse HID e identificación (catálogo, nombre USB, fabricante por VID) |
| `src/soft.rs` | Capa de software: gancho WH_MOUSE_LL, traducción de acciones y ejecución con SendInput |
| `src/tray.rs` | Ícono en la bandeja (Abrir / Salir), instancia única e inicio con Windows |
| `src/viewer.rs` | Device Viewer: imagen por VID:PID (o la más parecida), puntos de interacción y resaltado de piezas |
| `src/rawinput.rs` | Raw Input de Windows para el diagnóstico (datos crudos del sensor) |
| `src/theme.rs` | Sistema de diseño: tokens monocromos, tipografía y componentes |
| `src/app.rs` y una página por archivo (`overview`, `buttons`, `perf`, `macros`, `profiles`, `settings`, `tests`) | Interfaz (egui) en tres zonas |
| `src/data.rs` | Perfil activo, biblioteca de perfiles y ajustes en `%APPDATA%\X6Control` |
| `re/` | Scripts de ingeniería inversa (Ghidra/Python); el pseudocódigo generado no se publica |

## Estado

Verificado en hardware: polling rate, batería/estado, asignación de botones y macros (el mouse confirma con ACK).
Pendiente de verificar: envío de DPI y los modos de repetición de macro «hasta volver a pulsar» y «mientras se mantiene».

Otros mouse: ya funcionan por software. Para configurar su memoria hace falta su protocolo; para su foto, una imagen con
licencia libre (ver `assets/devices/CREDITS.md`). Sin foto propia se muestra una imagen genérica marcada como tal.

## Licencias

Código bajo licencia MIT (`LICENSE`). La interfaz incrusta **IBM Plex Mono** (Regular y Medium), con licencia
SIL Open Font License 1.1 (`assets/fonts/OFL.txt`). Fotos de dispositivos: ver `assets/devices/CREDITS.md`.
