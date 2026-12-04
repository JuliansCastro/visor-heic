# Bitácora de desarrollo

Este es el registro paso a paso de cómo se construyó Visor HEIC, incluidos los
intentos que no funcionaron. Se reconstruyó a partir del registro de la sesión
de **Claude Code** (el agente de programación de Anthropic, modelo Claude Opus
5.5). Ese agente hizo el trabajo en el PC del usuario con herramientas de
consola (PowerShell y Git Bash), y lectura y escritura de archivos.

- **Horas:** de Colombia (UTC−5).
- **Fotos:** las de prueba eran 40 fotos reales de un iPhone 13 Pro Max. No se
  publican.
- **Para el resumen:** las decisiones y la arquitectura están en el
  [PRD](PRD.md).
- **Scripts:** los que se mencionan están en [`pruebas/`](pruebas/README.md),
  con sus nombres actuales.

| Sesión | Fecha | Duración | Resultado |
| --- | --- | --- | --- |
| [1](#sesión-1--de-la-petición-al-programa-instalado) | 3 nov 2026, 12:19–12:54 | 35 min | Visor, conversor, miniaturas e instalador funcionando en el PC |
| [2](#sesión-2--documentación-y-publicación) | 3 nov 2026, 13:57–14:16 | 19 min | Rust en el PATH, PRD, guía de uso, repositorio público y versión 1.0.0 |
| [3](#sesión-3--recuperación-de-las-pruebas) | 4 dic 2026 | — | Scripts de prueba recuperados y esta bitácora |

---

## Sesión 1 — De la petición al programa instalado

### 12:19 · La petición

El usuario recibió fotos de un iPhone y no podía verlas. Adjuntó dos capturas:
la página de Microsoft Store de «Extensiones de video HEVC» ($2.900) y el error
de la app Fotos. Pidió *«la extensión .exe para instalarla y que en Windows
pueda visualizarla»* y sugirió un stack en Rust.

### 12:20 · Inventario del equipo

Se buscaron herramientas de compilación instaladas:

| Herramienta | Estado |
| --- | --- |
| `cargo`, `rustc`, `rustup` | No encontrados |
| `cl` (Visual Studio) | No encontrado |
| `cmake`, `vcpkg`, `ninja` | No encontrados |
| `vswhere` | No encontrado |
| `git`, `winget` | Instalados |

**Conclusión:** no había forma de compilar C/C++ sin instalar varios GB de
Visual Studio. Eso inclinó la balanza hacia un decodificador en Rust puro.

### 12:20 · Las fotos

El usuario indicó la carpeta: 40 archivos `.HEIC` de 1,9 a 3,9 MB, numerados
con saltos (IMG_4930 … IMG_4973), y 4 videos `.MOV`.

### 12:20–12:21 · Búsqueda de decodificadores

Se consultó la API de crates.io con «heic», «hevc», «heif» y «h265».

| Opción | Tipo | Veredicto |
| --- | --- | --- |
| `libheif-rs` / `libheif-sys` | Enlaces a libheif + libde265, en C | Descartada: hay que compilar y empaquetar C |
| `heif-oxide` 0.1.0 | Rust puro, sobre `rust_h265` | Candidata |
| `heic-rs` 0.1.4 | Rust puro, decodificador HEVC propio, sin dependencias | Candidata |

Las dos candidatas son MIT o Apache-2.0.

### 12:21–12:22 · Instalación de Rust

1. Se descargó `rustup-init.exe` del sitio oficial. Su firma Authenticode salió
   como `NotSigned`, así que se verificó con el SHA-256 publicado junto al
   instalador. El primer intento de comparar falló porque el `.sha256` se leyó
   como bytes; al guardarlo y leerlo como texto, **coincidió**.
2. Se instaló Rust 1.99.1 con este comando:

   ```
   rustup-init -y --default-host x86_64-pc-windows-gnu --default-toolchain stable --profile minimal --no-modify-path
   ```

   La toolchain GNU no necesita Visual Studio. El PATH se dejó sin tocar en esta
   sesión.

### 12:22–12:23 · Prototipo de evaluación

Se creó el proyecto `heic-eval` (hoy `comparar_decodificadores.rs`) con los dos
decodificadores y `jpeg-encoder`, y se leyó el código de ambos para entender sus
API. Se probó con las 6 primeras fotos:

```
probe IMG_4930.HEIC: 3024x4032 depth=8 chroma=Yuv420 rot=270 mirror=None grid=Some((6, 8, 512)) exif=true icc=true
IMG_4930.HEIC    heic-rs: 3024x4032 0.15s    heif-oxide: 3024x4032 ch=3 bd=8 0.23s
IMG_4931.HEIC    heic-rs: 3024x4032 0.11s    heif-oxide: 3024x4032 ch=3 bd=8 0.20s
…
RESUMEN heic-rs ok=6 t=0.7s | heif-oxide ok=6 t=1.1s
```

Lo que mostró:

- Las fotos vienen en **cuadrícula** (6 × 8 teselas de 512 px), **giradas
  270°** y con **EXIF y perfil ICC**.
- Las dos bibliotecas las decodifican bien. Se compararon a ojo versiones
  reducidas de ambas.
- **`heic-rs` es ≈ 1,6 veces más rápida.**

### 12:24–12:26 · Detalles que definieron el núcleo

| Qué se revisó | Hallazgo | Decisión |
| --- | --- | --- |
| Manejo del color en `heif-oxide` | Convierte Display P3 → sRGB a partir de la etiqueta `nclx`, pero ignora el perfil ICC («*noted, not applied*»). El iPhone describe el color con un ICC. | Aplicar el ICC por cuenta propia (`color.rs`). |
| API de `jpeg-encoder` | Permite escribir el EXIF. | Usarlo para el JPG. |
| `heic-rs` | Su `Context` da acceso al ICC y al EXIF del ítem principal, y tiene un límite de 268 MP. | — |
| Orden de los decodificadores | — | `heic-rs` principal y `heif-oxide` de respaldo. |

### 12:26–12:27 · Núcleo `heic-core`

Se escribieron `lib.rs`, `color.rs`, `exif.rs` y `resize.rs`.

El primer `cargo test` falló: el `Cargo.toml` del *workspace* ya nombraba los
crates `visor`, `heic-thumb` y `winres`, que aún no existían. Se crearon vacíos
y las **2 pruebas unitarias pasaron**:

- ida y vuelta de la matriz de color;
- parche de la orientación EXIF.

### 12:28 · Primera conversión real

El ejemplo `convert` convirtió una foto así:

```
3024x4032 exif=2954 bytes | decodificar 0.16s, total 0.40s
```

`verificar-jpg` confirmó que Windows abre el JPG y que el EXIF quedó con
`Orientation = 1`, `Apple`, `iPhone 13 Pro Max` y la fecha de captura.

### 12:30–12:36 · Visor e instalador

1. Se generó el CLSID del proveedor de miniaturas.
2. Se escribió el visor Win32:
   - `main.rs`, `win.rs`, `loader.rs`;
   - `viewer.rs`, de unas 970 líneas;
   - `install.rs`, `shortcut.rs` y `build.rs`.

### 12:36–12:38 · Errores de compilación

| Error | Corrección |
| --- | --- |
| `GlobalFree` no está en `Win32::System::Memory` | Se quitó de esa importación |
| No existe el tipo `BOOL` | Se usó `i32` |
| Falta `RegCreateKeyExW` | Se activó la *feature* `Win32_Security` |
| Tipos de los argumentos de `CreateFontW` | Se agregaron conversiones `as u32` |
| Importación sin usar (`Dib`) | Se eliminó |

El visor compiló: 1,5 MB.

### 12:39–12:40 · Proveedor de miniaturas

Se escribió y compiló `heic-thumb.dll` (1,19 MB). `probar-dll` confirmó que
carga y exporta `DllGetClassObject` y `DllCanUnloadNow`.

### 12:40–12:41 · Recursos y script de compilación

Se escribieron `tools/winres` (ícono dibujado por código, manifiesto y versión)
y `build.ps1`. La primera compilación completa generó
`dist\VisorHEIC-Instalador.exe` de **2,9 MB**.

En la salida, las tildes salían rotas («versiÃ³n»): Windows PowerShell 5.1 lee
los scripts sin BOM como ANSI. `build.ps1` se volvió a guardar como **UTF-8 con
BOM**.

### 12:42 · Primeras pruebas del ejecutable

| Prueba | Resultado |
| --- | --- |
| Información de versión | «Visor HEIC», 1.0.0 |
| Ícono | Incrustado |
| `--convert` | Salió con código 0 y creó el JPG |
| `probar-visor` | Al abrir: «IMG_4930 · 1 de 40 · 21 %». Con → : «2 de 40». Con 4 pasos de rueda: «51 %». |
| Instalación silenciosa | Archivos, acceso directo y claves correctos. La elección del usuario (`UserChoice`) seguía en la app Fotos. |

### 12:43 · Las miniaturas no aparecen

1. El primer intento usó `IMG_4945`, que no existe: la numeración tiene
   saltos.
2. Con `IMG_4973`, `probar-miniatura` devolvió `0x80040154` (clase no
   registrada).

### 12:43 · Diagnóstico

`diagnosticar-asociacion` mostró:

- Windows sí resuelve **nuestro** CLSID como proveedor de miniaturas de `.heic`.
- `CoCreateInstance` **en proceso**: `0x00000000` (funciona).
- `CoCreateInstance` **fuera de proceso**: `0x80040154`.

**Conclusión:** el Explorador genera las miniaturas en un proceso aislado
(`dllhost`), y ese proceso no ve las clases registradas por usuario en `HKCU`.

### 12:44 · Dos intentos

| Intento | Resultado |
| --- | --- |
| Registrar un `AppID` con `DllSurrogate` en `HKCU` | ❌ Sigue `0x80040154`: Windows ignora el sustituto definido por usuario. |
| `DisableProcessIsolation = 1` en el CLSID | ✅ **Miniatura de 256 × 192 en 196 ms.** |

Como la DLL pasa a correr dentro del Explorador, se agregó una protección más:
se rechazan las fotos de más de 100 MP, lo que se comprueba leyendo solo la
cabecera, antes de decodificar. Ya existían otras dos: el límite de 512 MB por
archivo y la decodificación dentro de `catch_unwind`.

### 12:45–12:46 · Recompilación y prueba con las 40 fotos

Se recompiló y reinstaló. Después se convirtieron todas las fotos con
`convert`, una por una:

```
OK=40 FALLOS=0 tiempo=17.3s
```

### 12:46–12:47 · Ciclo de desinstalación

| Paso | Resultado |
| --- | --- |
| Miniatura de una foto original | 72 × 96 en 315 ms |
| Desinstalación silenciosa | Código 0 |
| Claves del registro | Todas borradas |
| Acceso directo | Borrado |
| Carpeta del programa | Seguía unos segundos: la borra un proceso aparte cuando el visor termina |
| Reinstalación | Código 0, sin `RunOnce` pendiente |
| Miniatura después de reinstalar | 72 × 96 en 415 ms |

### 12:47–12:52 · Intentos de ser la app predeterminada

El objetivo era que el doble clic abriera Visor HEIC sin pasos manuales.

| Hora | Intento | Resultado |
| --- | --- | --- |
| 12:47 | Enlace `ms-settings:defaultapps?registeredAppUser=Visor%20HEIC` (`capturar-configuracion`) | ❌ Abre la lista general de apps predeterminadas, no la ficha de Visor HEIC |
| 12:47 | El mismo enlace con el nombre sin codificar | ❌ Igual |
| 12:48–12:49 | `--set-default` con `SHOpenWithDialog` y `OAIF_ALLOW_REGISTRATION \| REGISTER_EXT \| FORCE_REGISTRATION` (`capturar-ventana-nueva`) | ❌ Ventanas `Shell_Dialog` + `Shell_Dim`: el **aviso azul** de Windows 11 que remite a Configuración |
| 12:49 | Lo mismo sin `FORCE_REGISTRATION` | ❌ El mismo aviso |
| 12:50 | `probar-abrir-con` con banderas 4 y 5, lanzado en otra consola | ⚠️ No concluyente: la prueba capturó la ventana de la consola en vez del diálogo |
| 12:50 | `Start-Process -Verb openas` | ❌ «No hay ninguna aplicación asociada…»: ese verbo no se puede invocar así |
| 12:51 | `rundll32 shell32.dll,OpenAs_RunDLL <foto>` | ✅ Abre el «Abrir con» normal (proceso `OpenWith`), que no está bloqueado |

Los diálogos de prueba que quedaron abiertos se cerraron terminando los
procesos `OpenWith` y `rundll32`. **Algunos se vieron un momento en la
pantalla del usuario.**

**Decisión (12:52):** dejar de intentar forzar la asociación. Windows la
protege a propósito. En su lugar:

- el instalador y el menú del visor explican los pasos (*Abrir con → Elegir
  otra aplicación → Visor HEIC → Siempre*);
- el visor ofrece abrir ese diálogo para la foto actual con `OpenAs_RunDLL`.

### 12:52–12:54 · Cierre

1. Se recompiló y se capturó el cuadro de instalación (ventana `#32770`). Tenía
   estilos visuales modernos y tildes correctas.
2. Se escribió el README.
3. Prueba final del visor instalado:
   - al abrir: «IMG_4973 · 40 de 40 · 4032 × 3024 · 28 %»;
   - con → pasa a «1 de 40», porque la navegación da la vuelta;
   - con la rueda: «51 %».
4. Se entregó el resultado al usuario.

---

## Sesión 2 — Documentación y publicación

### 13:57 · La petición

El usuario pidió cuatro cosas:

1. Agregar Rust al PATH.
2. Escribir un PRD que explique cómo se hizo.
3. Documentar el uso en Windows.
4. Crear un repositorio público en GitHub.

### 13:58 · Rust en el PATH

1. Se antepuso `%USERPROFILE%\.cargo\bin` al PATH del usuario
   (`HKCU\Environment`), como `REG_EXPAND_SZ` para no expandir las demás
   entradas.
2. Se avisó del cambio a las ventanas abiertas (`WM_SETTINGCHANGE`).
3. Se verificó que `cargo 1.99.1` responde con el PATH nuevo.

### 13:58 · Comprobaciones previas

| Comprobación | Resultado |
| --- | --- |
| Sesión de `gh` | Iniciada en la cuenta del usuario |
| Nombres personales o rutas en el código | No hay |
| Licencias de las dependencias | Todas MIT o Apache-2.0; `jpeg-encoder` además lleva IJG, que exige crédito |

### 13:59–14:03 · PRD

Los tiempos y resultados se tomaron del registro de la sesión 1, no de memoria.
El diagrama Mermaid se validó antes de publicarlo.

### 14:03–14:04 · README

Se reescribió con la guía de uso en Windows. La tabla de atajos se sacó del
código (`key_command` en `viewer.rs`).

Se corrigió un detalle de Windows 11: las opciones del clic derecho
registradas de forma clásica aparecen en **«Mostrar más opciones»**.

### 14:04–14:05 · Archivos del repositorio

- `LICENSE-MIT` y `LICENSE-APACHE`.
- `.gitattributes`.
- `.gitignore`, que excluye:
  - `dist/`, porque el instalador va en las versiones (*releases*), no en git;
  - cualquier `.heic`, `.heif` o `.hif`, para no subir fotos por error.

### 14:05 · Primer commit

1. Se revisaron los 28 archivos antes de confirmarlos.
2. El primer intento de commit falló: `git commit -F -` no recibía el mensaje
   desde PowerShell. Se usó un archivo de mensaje.
3. Se creó el repositorio **público**
   [JuliansCastro/visor-heic](https://github.com/JuliansCastro/visor-heic), se
   subió `main` y se agregaron los temas.

### 14:06 · Versión bloqueada

Publicar la versión con el `.exe` fue bloqueado por los permisos del agente:
era una publicación que el usuario no había pedido de forma explícita. Se le
preguntó.

### 14:15 · Versión publicada

Con la aprobación del usuario se publicó
[v1.0.0](https://github.com/JuliansCastro/visor-heic/releases/tag/v1.0.0) con
`VisorHEIC-Instalador.exe` adjunto. Después se descargó con el enlace del README
y su SHA-256 coincidió con el archivo local
(`bc9b704a8a103d1f57350843691357fcac97cb0a1531f70086af880f5108c8f5`).

---

## Sesión 3 — Recuperación de las pruebas

### 4 dic 2026 · La pregunta

El usuario preguntó si la documentación incluía todo lo que se hizo. No
incluía:

- los scripts de prueba;
- el prototipo de evaluación;
- el detalle de los intentos fallidos.

Los archivos originales se habían borrado de la carpeta temporal; del prototipo
solo quedaban archivos compilados.

### Recuperación

**Del registro de la sesión** se extrajeron los 7 archivos tal como se
escribieron: 6 scripts de PowerShell y el `main.rs` del prototipo.

**Desde comandos de consola** se convirtieron en scripts cuatro pruebas que se
habían escrito directamente ahí:

- verificar el EXIF de un JPG;
- comprobar las exportaciones de la DLL;
- revisar el registro;
- convertir una carpeta entera (antes era un bucle de Bash).

Las rutas personales pasaron a ser parámetros. Ver
[`pruebas/README.md`](pruebas/README.md).

### Errores encontrados al revisarlos

| Error | Corrección |
| --- | --- |
| `diagnosticar-asociacion` asignaba `$pid`, de solo lectura en PowerShell. En la sesión 1 su última sección ya había fallado por eso. | Se renombró la variable. |
| `probar-visor` leía la memoria máxima después de cerrar el proceso y siempre daba 0 MB. | Ahora la lee antes de cerrar. |
| `probar-miniatura` daba errores confusos con un archivo inexistente. | Ahora comprueba que el archivo existe. |
| `probar-miniatura` devolvió `0x8004B205` en la primera ejecución: la miniatura aún se estaba generando. | Reintenta unas veces. |
| `verificar-jpg` no mostraba el nombre de las etiquetas: un diccionario ordenado indexado con un entero busca por posición, no por clave. | Se corrigió. |

### Hallazgo: dónde guarda Windows 11 la elección del usuario

`diagnosticar-asociacion` mostró que Windows ya resolvía `.heic` a Visor HEIC,
aunque `UserChoice` seguía apuntando a la app Fotos. La elección de «Abrir con →
Siempre» que hizo el usuario está en `UserChoiceLatest\ProgId`, una clave nueva
de Windows 11, mientras que `UserChoice` conserva el valor anterior. Los dos
scripts que leen la elección ahora muestran ambas claves.

### Verificación con las 40 fotos

| Prueba | Resultado |
| --- | --- |
| `comparar_decodificadores` (3 fotos) | `heic-rs` 0,13–0,16 s y `heif-oxide` 0,23–0,27 s por foto |
| `convertir-todas` | `OK=40 FALLOS=0` en 17,9 s |
| `verificar-jpg` | *Orientation* = 1, Apple, iPhone 13 Pro Max |
| `probar-dll` | Ambas funciones exportadas |
| `probar-miniatura` | 72 × 96 en 93 ms; en fotos con la miniatura en caché, 14–17 ms |
| `verificar-instalacion` | Todas las claves y archivos existen; `DisableProcessIsolation = 1` |

Los cuatro scripts que abren ventanas (`probar-visor`, `capturar-configuracion`,
`capturar-ventana-nueva` y `probar-abrir-con`) se revisaron sin errores de
sintaxis, pero **no se volvieron a ejecutar**, para no abrir ventanas en la
pantalla del usuario.
