# PRD — Visor HEIC

| | |
| --- | --- |
| **Producto** | Visor HEIC 1.0.0 |
| **Plataforma** | Windows 10 / 11 (x64) |
| **Stack** | Rust · Win32 · COM |
| **Estado** | Publicado (v1.0.0) |
| **Fecha** | 3 de noviembre de 2026 |

Este documento describe qué problema resuelve Visor HEIC, qué se le exigió y
cómo se construyó: decisiones técnicas, arquitectura, problemas encontrados y
cómo se verificó. Otros documentos relacionados:

- La guía de uso para el usuario final está en el
  [README](README.md#cómo-usarlo-en-windows).
- El registro minuto a minuto, con los comandos, los resultados y los intentos
  que no funcionaron, está en [BITACORA.md](BITACORA.md).
- Los scripts de prueba están en [pruebas/](pruebas/README.md).

---

## 1. Resumen

Visor HEIC es una aplicación de escritorio para Windows que **abre, muestra y
convierte a JPG las fotos HEIC/HEIF del iPhone** sin la extensión de pago
«Extensiones de video HEVC» de Microsoft Store. Se distribuye como **un único
`.exe` de 2,9 MB** que se instala por usuario, sin permisos de administrador.
Además, el instalador agrega miniaturas en el Explorador y opciones al menú del
clic derecho.

El decodificador está escrito íntegramente en Rust, así que no usa el códec
HEVC de Windows ni bibliotecas en C.

## 2. Problema

- El iPhone guarda las fotos por defecto en **HEIC**: imágenes comprimidas con
  HEVC (H.265) dentro de un contenedor HEIF.
- Windows trae las «Extensiones de imagen HEIF», pero el **códec HEVC se vende
  aparte** en Microsoft Store ($2.900). Sin él, la app Fotos muestra un error y
  el Explorador no genera miniaturas.
- **Caso que originó el proyecto:** un usuario recibió una carpeta con 40 fotos
  HEIC y 4 videos MOV tomados con un iPhone 13 Pro Max y no podía verlas en su
  PC.

## 3. Objetivos y alcance

### Objetivos

| ID | Objetivo |
| --- | --- |
| O1 | Ver fotos HEIC en Windows gratis, sin depender de códecs del sistema. |
| O2 | Convertirlas a JPG para compartirlas, sin perder fecha, cámara ni GPS. |
| O3 | Integrarse con Windows: miniaturas, clic derecho, menú Inicio y desinstalación estándar. |
| O4 | Instalación en un solo archivo, sin administrador ni dependencias. |
| O5 | Usar Rust como stack (pedido explícito del usuario). |

### Fuera de alcance

- Reproducir los videos `.MOV` del iPhone (también usan HEVC).
- Editar fotos.
- Versiones para macOS o Linux.
- HDR con *gain maps*, fotos en vivo (*Live Photos*) e imágenes AVIF.
- Publicación en Microsoft Store.

## 4. Usuarios y casos de uso

**Usuario principal:** alguien no técnico con Windows que recibe fotos de un
iPhone por WhatsApp, correo, USB o una nube.

| ID | Caso de uso |
| --- | --- |
| CU1 | Abrir una foto (doble clic o clic derecho) y verla ajustada a la ventana. |
| CU2 | Recorrer todas las fotos de la carpeta con las flechas. |
| CU3 | Ver miniaturas en el Explorador para encontrar una foto. |
| CU4 | Convertir una foto, o la carpeta entera, a JPG para enviarla. |
| CU5 | Copiar la foto y pegarla en Word, WhatsApp Web o un correo. |
| CU6 | Desinstalar sin dejar rastros. |

## 5. Requisitos funcionales

| ID | Requisito | Prioridad | Estado |
| --- | --- | --- | --- |
| RF-01 | Decodificar HEIC/HEIF (`.heic`, `.heif`, `.hif`) de 8 bits, con cuadrícula de teselas, rotación y espejo | Imprescindible | ✅ |
| RF-02 | Convertir el color Display P3 del iPhone a sRGB usando el perfil ICC | Imprescindible | ✅ |
| RF-03 | Visor con ajuste a ventana, 100 %, zoom con la rueda centrado en el cursor, arrastre y pantalla completa | Imprescindible | ✅ |
| RF-04 | Navegar por la carpeta en orden natural (`IMG_2` antes que `IMG_10`), precargando la foto anterior y la siguiente | Imprescindible | ✅ |
| RF-05 | Guardar como JPG (calidad 92) conservando el EXIF, con la orientación corregida | Imprescindible | ✅ |
| RF-06 | Convertir la carpeta completa a una subcarpeta `JPG`, en paralelo y sin sobrescribir archivos | Deseable | ✅ |
| RF-07 | Copiar la imagen al portapapeles | Deseable | ✅ |
| RF-08 | Miniaturas de las fotos HEIC en el Explorador | Deseable | ✅ |
| RF-09 | Clic derecho → «Ver con Visor HEIC» y «Convertir a JPG» | Imprescindible | ✅ |
| RF-10 | Instalador por usuario, acceso en el menú Inicio y desinstalación desde Configuración | Imprescindible | ✅ |
| RF-11 | Arrastrar y soltar fotos sobre la ventana | Opcional | ✅ |
| RF-12 | Quedar como aplicación predeterminada para `.heic` | Deseable | ⚠️ Parcial: Windows exige que el usuario la elija (ver §10) |
| RF-13 | Línea de comandos: `--convert`, `--install`, `--uninstall` | Opcional | ✅ |

## 6. Requisitos no funcionales

| Requisito | Meta | Medido |
| --- | --- | --- |
| Tiempo para decodificar una foto de 12 MP | < 0,5 s | 0,11 – 0,16 s |
| Conversión completa a JPG (decodificar + color + codificar) | < 1 s | ≈ 0,4 s |
| Generación de una miniatura | < 0,5 s | 0,2 – 0,4 s |
| Tamaño del instalador | < 5 MB | 2,9 MB |
| Dependencias en tiempo de ejecución | Ninguna (ni .NET, ni Visual C++, ni códecs) | Ninguna |
| Permisos | Sin administrador (sin UAC) | Cumple |
| Robustez | Un archivo dañado no debe cerrar el visor ni el Explorador | `catch_unwind` y límites de 512 MB y 100 MP |
| Pantallas de alta resolución | Nitidez en cualquier escala | DPI por monitor (PerMonitorV2) |
| Privacidad | Todo se procesa en el equipo, sin conexión a internet | Cumple |
| Idioma | Español | Cumple |

## 7. Decisiones técnicas

| Decisión | Alternativas descartadas | Motivo |
| --- | --- | --- |
| **Rust** | C++, C#/.NET | Lo pidió el usuario. Da seguridad de memoria al leer archivos no confiables y produce un binario nativo sin *runtime*. |
| **Toolchain GNU** (`x86_64-pc-windows-gnu`) | MSVC | No obliga a instalar Visual Studio Build Tools (varios GB). |
| **Decodificador 100 % Rust:** [`heic-rs`](https://crates.io/crates/heic-rs), con [`heif-oxide`](https://crates.io/crates/heif-oxide) de respaldo | libheif + libde265 (C), WIC con el códec de Windows | No hay bibliotecas en C que compilar ni empaquetar, y no depende del códec de pago. Con las fotos reales, `heic-rs` fue más rápido (0,11–0,15 s frente a 0,20–0,23 s por foto) y da acceso al EXIF y al ICC. |
| **Win32 directo** (`windows-sys`) con GDI | egui, Tauri, WinUI | Ejecutable pequeño y arranque inmediato, sin WebView. El menú contextual, los diálogos y la barra de título oscura son los nativos. |
| **Pirámide de *mipmaps*** + `StretchBlt` en modo `HALFTONE` | Direct2D | Zoom fluido y buena calidad sin usar la GPU. |
| **Un solo `.exe`** que incrusta la DLL de miniaturas (`include_bytes!`) y se instala a sí mismo | MSI, MSIX, Inno Setup | No hace falta instalar ni firmar nada más: el mismo archivo es instalador, visor y desinstalador. |
| **Instalación por usuario** (`HKCU`, `%LOCALAPPDATA%\Programs`) | `HKLM`, `Program Files` | No pide permisos de administrador. |
| **Recursos incrustados con una herramienta propia** (`tools/winres`, API `UpdateResourceW`) | `rc.exe`, crates `embed-resource`/`winres` | La toolchain GNU no trae `rc.exe`. El ícono se dibuja por código, así que el repositorio no necesita archivos de diseño. |
| **JPG con [`jpeg-encoder`](https://crates.io/crates/jpeg-encoder)** (SIMD, tablas Huffman optimizadas) | crate `image` | Es liviano y rápido, y permite escribir el segmento APP1 con el EXIF. |
| **Compilación fuera de OneDrive** (`CARGO_TARGET_DIR`) | `target/` dentro del proyecto | Evita sincronizar cientos de MB de archivos intermedios. |

## 8. Arquitectura

### 8.1 Componentes

```mermaid
flowchart LR
  subgraph exe["visor-heic.exe (también es el instalador)"]
    main["main.rs<br/>argumentos"] --> viewer["viewer.rs<br/>ventana Win32"]
    main --> install["install.rs<br/>registro HKCU"]
    viewer --> loader["loader.rs<br/>hilo de carga y precarga"]
  end
  dll["heic-thumb.dll<br/>IThumbnailProvider (COM)"]
  core["heic-core<br/>decodificar · color · EXIF · JPG"]
  loader --> core
  viewer --> core
  dll --> core
  install -- "extrae y registra" --> dll
  explorer["Explorador de Windows"] -- "pide miniaturas" --> dll
  explorer -- "doble clic / clic derecho" --> main
```

| Crate | Tipo | Líneas | Responsabilidad |
| --- | --- | ---: | --- |
| `crates/heic-core` | biblioteca | ≈ 310 | Decodificación, conversión P3 → sRGB, parche EXIF, reducción de tamaño y escritura de JPG. |
| `crates/visor` | binario `visor-heic.exe` | ≈ 1 590 | Ventana del visor, carga en segundo plano, conversión de carpetas, instalador y desinstalador. |
| `crates/heic-thumb` | `cdylib` `heic-thumb.dll` | ≈ 140 | Servidor COM en proceso con `IThumbnailProvider`, `IInitializeWithStream` e `IClassFactory`. |
| `tools/winres` | binario de compilación | ≈ 240 | Dibuja el ícono e incrusta ícono, manifiesto y versión en el `.exe` y la `.dll`. |

### 8.2 Flujo de una foto

1. **Leer** el archivo completo en memoria.
2. **Decodificar** con `heic_rs::decode` a RGB de 8 bits. El decodificador une
   las teselas de la cuadrícula (6 × 8 teselas de 512 px en un iPhone) y aplica
   la rotación (`irot`) y el espejo (`imir`) del contenedor. Si falla, se
   intenta con `heif_oxide`. Todo va dentro de `catch_unwind`, así que un
   archivo malformado produce un error y no un cierre.
3. **Leer metadatos** del ítem principal: el perfil ICC y el bloque EXIF.
4. **Convertir el color.** Si el ICC es de matriz y no es sRGB (el iPhone usa
   Display P3), cada píxel se linealiza con la curva TRC del perfil, se
   transforma con la matriz RGB → XYZ (D50) → sRGB y se vuelve a codificar con
   una tabla de 16 384 entradas. El trabajo se reparte por filas con `rayon`.
5. **Corregir el EXIF:** la etiqueta *Orientation* (0x0112) se pone en 1,
   porque los píxeles ya salen girados. Si no, otros programas girarían la foto
   una segunda vez.
6. **Salida**, según quién la pidió:
   - **Visor:** RGB → BGRA → sección DIB más una pirámide de reducciones hasta
     256 px, dibujada con doble búfer.
   - **JPG:** `jpeg-encoder` con calidad 92 y el EXIF en un segmento APP1. La
     escritura es atómica: se escribe un `.jpg.tmp` y luego se renombra.
   - **Miniatura:** reducción por mitades (filtro de caja 2 × 2) y luego
     bilineal al tamaño que pide el Explorador.

### 8.3 Integración con Windows

Todo se escribe en `HKCU`, así que no hace falta ser administrador:

| Clave del registro | Para qué sirve |
| --- | --- |
| `Software\Classes\VisorHEIC.Image` y `.heic\OpenWithProgids` (también `.heif` y `.hif`) | Que Visor HEIC aparezca en «Abrir con». |
| `Software\Classes\SystemFileAssociations\.heic\shell\VisorHEIC.Ver` y `VisorHEIC.Convertir` | Las opciones del clic derecho. |
| `Software\Classes\Applications\visor-heic.exe`, `Software\VisorHEIC\Capabilities` y `RegisteredApplications` | Que figure en *Aplicaciones predeterminadas*. |
| `Software\Classes\CLSID\{CDE9C3A0-D01D-4F04-8D91-77E2BA0487E9}` y `ShellEx\{e357fccd-a995-4576-b01f-234630154e96}` | El proveedor de miniaturas (con `DisableProcessIsolation = 1`, ver §10). |
| `Software\Microsoft\Windows\CurrentVersion\Uninstall\VisorHEIC` | La entrada en *Configuración → Aplicaciones*. |
| `%APPDATA%\Microsoft\Windows\Start Menu\Programs\Visor HEIC.lnk` | El acceso directo en el menú Inicio, creado con `IShellLinkW`. |

Los archivos se instalan en `%LOCALAPPDATA%\Programs\Visor HEIC\`
(`visor-heic.exe` y `heic-thumb.dll`).

## 9. Cómo se construyó

El proyecto se desarrolló en una sesión con **Claude Code** (el agente de
programación de Anthropic), trabajando directamente en el PC del usuario y con
sus fotos reales como datos de prueba. El orden fue este:

1. **Diagnóstico.** La app Fotos pedía la extensión HEVC. Se inspeccionaron las
   fotos: 40 HEIC de 4032 × 3024 con cuadrícula de teselas, rotación de 270°,
   EXIF y perfil ICC Display P3, más 4 videos MOV.
2. **Entorno.** Se instaló Rust con `rustup` (verificando el SHA-256 del
   instalador) y la toolchain GNU, sin Visual Studio.
3. **Evaluación de decodificadores.** Un prototipo (`heic-eval`) decodificó las
   fotos reales con `heic-rs` y con `heif-oxide` y midió los tiempos. Con esos
   resultados se eligió `heic-rs` como principal y `heif-oxide` como respaldo.
4. **Núcleo (`heic-core`).** Se implementaron la decodificación, la conversión de
   color, el parche EXIF y la escritura de JPG, con pruebas unitarias (ida y
   vuelta de la matriz de color y parche de la orientación). El ejemplo
   `convert` sirvió para medir tiempos con las fotos reales.
5. **Visor (`crates/visor`).** Ventana Win32 con zoom, arrastre, navegación,
   precarga en un hilo aparte, menú contextual, pantalla completa,
   portapapeles, arrastrar y soltar, y conversión de carpetas en paralelo.
6. **Instalador.** El mismo `.exe` se copia a la carpeta de instalación,
   registra las claves, crea el acceso directo y sabe desinstalarse.
7. **Miniaturas (`crates/heic-thumb`).** Servidor COM en una DLL que el
   instalador lleva incrustada.
8. **Recursos (`tools/winres`).** Ícono dibujado por código (cuadro azul a
   turquesa con montañas y sol), manifiesto (sin elevación, PerMonitorV2,
   controles comunes v6 y página de códigos UTF-8) e información de versión.
9. **Script de compilación (`build.ps1`).** Compila todo en orden y deja el
   instalador en `dist\`.
10. **Pruebas de punta a punta** con las fotos reales (ver §11) y los scripts
    de [`pruebas/`](pruebas/README.md).

El detalle con horas, comandos y resultados está en [BITACORA.md](BITACORA.md).

## 10. Problemas encontrados y soluciones

| Problema | Causa | Solución |
| --- | --- | --- |
| Las miniaturas fallaban con `0x80040154` (clase no registrada). | El Explorador crea los proveedores de miniaturas en un proceso aislado que no lee las clases COM registradas en `HKCU`. Un `DllSurrogate` en `HKCU` también se ignora. | Se puso `DisableProcessIsolation = 1` en el CLSID, de modo que la DLL corre dentro del Explorador. Para protegerlo, se rechazan archivos de más de 512 MB o de más de 100 MP y todo va dentro de `catch_unwind`. |
| El programa no puede convertirse solo en la app predeterminada. | Windows 10/11 protege la elección del usuario (`UserChoice`, y en Windows 11 `UserChoiceLatest`, con *hash*). `SHOpenWithDialog` con `OAIF_FORCE_REGISTRATION` muestra un aviso de «ve a Configuración», y el enlace `ms-settings:` con `registeredAppUser` solo abre la página genérica. | La app se registra como candidata, de modo que aparece en «Abrir con», y le indica al usuario los pasos. La opción del menú «Abrir siempre las fotos HEIC con Visor HEIC…» abre «Abrir con» para la foto actual (`rundll32 shell32.dll,OpenAs_RunDLL`). |
| Fotos giradas dos veces en otros programas. | El decodificador ya aplica la rotación, pero el EXIF conservaba *Orientation* = 6. | La orientación del EXIF se reescribe a 1 al guardar el JPG. |
| Colores distintos a los del iPhone. | El iPhone usa el espacio Display P3, y mostrarlo como sRGB altera los tonos. | Conversión con el perfil ICC a sRGB. |
| No se podían incrustar el ícono ni el manifiesto. | La toolchain GNU no trae `rc.exe`. | Herramienta propia `tools/winres`, basada en `UpdateResourceW`. |
| Errores de compilación con `windows-sys`. | Funciones repartidas en *features*: `RegCreateKeyExW` necesita `Win32_Security` y `GlobalFree` está en `Foundation`. | Se activaron las *features* correctas. |
| Tildes corruptas en los mensajes de `build.ps1`. | Windows PowerShell 5.1 lee los scripts sin BOM como ANSI. | El script se guarda como UTF-8 con BOM. |
| Reinstalar mientras el visor está abierto. | Windows no deja sobrescribir un `.exe` en uso. | Se renombra a `.old<marca>`, se escribe el nuevo y el sobrante se borra en la próxima instalación. |
| Desinstalar desde el propio `.exe`. | Un programa no puede borrar su propia carpeta mientras corre. | Un `cmd` oculto espera unos segundos y la borra. Queda además una entrada `RunOnce` de respaldo. |
| Compilación lenta y sincronización masiva. | El proyecto está dentro de OneDrive. | `CARGO_TARGET_DIR` apunta a `%LOCALAPPDATA%\visor-heic-build`. |

## 11. Verificación

| Criterio de aceptación | Resultado |
| --- | --- |
| Las 40 fotos de prueba se decodifican y convierten a JPG sin errores | ✅ Unos 17 s en total (≈ 0,4 s por foto) |
| El JPG conserva el EXIF (marca, modelo, fecha) con *Orientation* = 1 | ✅ «Apple · iPhone 13 Pro Max» y la fecha original |
| El visor abre, navega y hace zoom; el título se actualiza (p. ej. «IMG_4973.HEIC · 40 de 40 · 4032 × 3024 · 28 %») | ✅ Comprobado con capturas de la ventana |
| El Explorador obtiene miniaturas a través de la API del shell (`IShellItemImageFactory`) | ✅ 0,2 – 0,4 s por miniatura |
| Instalar y desinstalar no deja claves del registro ni accesos directos | ✅ Comprobado clave por clave |
| Pruebas unitarias de `heic-core` | ✅ 2 de 2 |
| El cuadro de instalación se ve con estilos visuales modernos | ✅ |
| El doble clic abre Visor HEIC sin intervención del usuario | ❌ Windows lo impide a propósito; el usuario lo elige una vez en «Abrir con» |

## 12. Limitaciones conocidas

- No reproduce los videos `.MOV` del iPhone. [VLC](https://www.videolan.org/)
  los abre gratis.
- Al instalarse por usuario, el proveedor de miniaturas corre dentro del
  Explorador (ver §10).
- En Windows 11, «Ver con Visor HEIC» y «Convertir a JPG» aparecen en
  «Mostrar más opciones», no en el menú corto: ese menú solo admite
  extensiones `IExplorerCommand` de apps empaquetadas.
- No soporta HDR con *gain maps*, fotos en vivo ni imágenes AVIF dentro de HEIF.
- El ejecutable no tiene firma digital, así que Windows SmartScreen puede
  advertir la primera vez que se abre.
- Solo hay versión x64.

## 13. Trabajo futuro

- Firmar el ejecutable (Authenticode) para evitar el aviso de SmartScreen.
- Integración continua en GitHub Actions que compile y publique el instalador
  en cada versión.
- Instalación opcional para todos los usuarios (`HKLM`), para que el Explorador
  aísle las miniaturas en su propio proceso.
- Paquete MSIX disperso con `IExplorerCommand` para que las opciones salgan en
  el menú corto de Windows 11.
- Publicación en `winget`.
- Versión ARM64.
- Girar la foto, imprimir y ver los metadatos EXIF desde el visor.
- Soporte de HDR (*gain maps*).

## 14. Licencias

- **Visor HEIC:** MIT o Apache-2.0, a elección
  ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).
- **Dependencias principales:**
  - `heic-rs`, `heif-oxide`, `rayon`, `windows` y `windows-sys`: MIT o
    Apache-2.0.
  - `jpeg-encoder`: (MIT o Apache-2.0) e IJG. Este software se basa en parte en
    el trabajo del Independent JPEG Group.
- **HEVC** está cubierto por patentes en algunos países. El proyecto se publica
  como código abierto para uso personal y educativo. Quien quiera
  redistribuirlo comercialmente debe revisar la normativa que le aplica.
