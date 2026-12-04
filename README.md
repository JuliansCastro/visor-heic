# Visor HEIC

Abre y convierte las fotos HEIC/HEIF del iPhone en Windows **sin comprar la
extensión HEVC**. El decodificador está escrito 100 % en Rust
([`heic-rs`](https://crates.io/crates/heic-rs), con
[`heif-oxide`](https://crates.io/crates/heif-oxide) de respaldo), así que no usa
el códec HEVC de Windows ni necesita conexión a internet.

- Visor rápido con zoom, pantalla completa y navegación por la carpeta.
- Conversión a JPG de una foto o de una carpeta entera, conservando fecha,
  cámara y GPS.
- Miniaturas de las fotos HEIC en el Explorador.
- Un solo archivo de 3 MB que se instala sin permisos de administrador.

**[⬇ Descargar VisorHEIC-Instalador.exe](https://github.com/JuliansCastro/visor-heic/releases/latest/download/VisorHEIC-Instalador.exe)**
· Windows 10/11 de 64 bits · [Todas las versiones](https://github.com/JuliansCastro/visor-heic/releases)

Cómo se diseñó y construyó: [PRD.md](PRD.md) (decisiones y arquitectura),
[BITACORA.md](BITACORA.md) (paso a paso, con los intentos fallidos) y
[pruebas/](pruebas/README.md) (scripts de prueba).

---

## Cómo usarlo en Windows

### 1. Instalar

1. Descarga **VisorHEIC-Instalador.exe** con el enlace de arriba.
2. Ábrelo con doble clic y responde **Sí** a «¿Instalar Visor HEIC en este
   equipo?».
3. Listo. Se instala solo para tu usuario en
   `%LOCALAPPDATA%\Programs\Visor HEIC` y no pide permisos de administrador.

Al terminar tendrás:

- **Miniaturas** de las fotos HEIC en el Explorador.
- Clic derecho en una foto → **Ver con Visor HEIC** y **Convertir a JPG**.
  En Windows 11 están en **Mostrar más opciones** (o con **Mayús + clic
  derecho**).
- **Visor HEIC** en el menú Inicio.

> **¿Aparece «Windows protegió su PC»?** El instalador no tiene firma digital
> (cuesta dinero), así que SmartScreen avisa la primera vez. Pulsa **Más
> información** → **Ejecutar de todas formas**. Si es el navegador el que
> advierte al descargar, elige **Conservar**. El código fuente completo está en
> este repositorio.

Si abres de nuevo el instalador con Visor HEIC ya instalado, te ofrece
**Sí: reinstalar o actualizar** o **No: abrir el visor**.

### 2. Hacer que el doble clic abra Visor HEIC (una sola vez)

Windows no deja que un programa se nombre a sí mismo aplicación predeterminada:
la elección la tienes que hacer tú. Hasta entonces, el doble clic sigue abriendo
la app Fotos.

1. Clic derecho en cualquier foto `.HEIC`.
2. **Abrir con** → **Elegir otra aplicación**.
3. Selecciona **Visor HEIC** y pulsa **Siempre**.

Desde el visor también puedes ir a esa ventana: clic derecho → **Abrir siempre
las fotos HEIC con Visor HEIC…**.

### 3. Ver las fotos

Para abrir una foto puedes:

- hacer doble clic en ella (después del paso 2),
- hacer clic derecho → (*Mostrar más opciones* →) **Ver con Visor HEIC**,
- arrastrarla a la ventana del visor, o
- abrir Visor HEIC desde el menú Inicio y pulsar **Ctrl+O**.

La barra de título muestra el nombre, la posición en la carpeta, la resolución
y el zoom: `IMG_4973.HEIC · 40 de 40 · 4032 × 3024 · 28 %`.

| Acción | Teclado / ratón |
| --- | --- |
| Foto siguiente | → · Espacio · Av Pág · botón lateral «adelante» del ratón |
| Foto anterior | ← · Retroceso · Re Pág · botón lateral «atrás» del ratón |
| Primera / última foto de la carpeta | Inicio / Fin |
| Acercar / alejar (hacia donde apunta el ratón) | Rueda del ratón · + / − |
| Alternar entre 100 % y ajustar a la ventana | Doble clic |
| Ajustar a la ventana | 0 |
| Tamaño real (100 %) | 1 |
| Mover la foto ampliada | Arrastrar con el botón izquierdo |
| Pantalla completa | F11 o Entrar |
| Salir de pantalla completa / cerrar el visor | Esc |
| Abrir otra foto | Ctrl+O |
| Cerrar | Ctrl+W |
| Ayuda y versión | F1 |
| **Todas las opciones** | **Clic derecho** |

Las fotos se ordenan como en el Explorador (`IMG_2` antes que `IMG_10`), y la
anterior y la siguiente se precargan para que pasar de una a otra sea
inmediato.

### 4. Convertir a JPG

Sirve para enviar las fotos por WhatsApp o correo, o abrirlas en cualquier
programa. Las fotos originales nunca se modifican.

| Qué quieres convertir | Cómo hacerlo | Dónde queda el JPG |
| --- | --- | --- |
| Una foto, desde el Explorador | Clic derecho → (*Mostrar más opciones* →) **Convertir a JPG** | Al lado de la original, con el mismo nombre |
| La foto que estás viendo | **Ctrl+S** (eliges nombre y carpeta) | Donde elijas |
| **Toda la carpeta** | En el visor, **Ctrl+Mayús+S** → **Sí** | En una subcarpeta `JPG` dentro de la carpeta de las fotos |

La conversión de carpeta trabaja en paralelo (unos 0,4 s por foto) y en segundo
plano: puedes seguir viendo fotos mientras la barra de título muestra
«Convirtiendo a JPG 12 de 40…». Salta los JPG que ya existen, así que puedes
repetirla sin duplicar nada.

Los JPG conservan el EXIF original (fecha, cámara y GPS) con la orientación ya
corregida. Además, los colores Display P3 del iPhone se convierten a sRGB para
que se vean igual en cualquier pantalla.

### 5. Copiar y pegar

**Ctrl+C** copia la foto que estás viendo. Luego pégala con **Ctrl+V** en Word,
PowerPoint, Paint, WhatsApp Web o un correo.

### 6. Miniaturas en el Explorador

Después de instalar, las carpetas con fotos HEIC muestran miniaturas en las
vistas *Iconos medianos*, *Iconos grandes* o *Iconos muy grandes* (menú **Ver**
del Explorador).

### 7. Desinstalar

Ve a **Configuración → Aplicaciones → Aplicaciones instaladas**, busca
**Visor HEIC** y elige **⋯ → Desinstalar**. Se borran el programa, las
entradas del registro y el acceso directo. Tus fotos y los JPG que hayas creado
no se tocan.

### Problemas frecuentes

| Problema | Solución |
| --- | --- |
| El doble clic sigue abriendo Fotos | Haz el [paso 2](#2-hacer-que-el-doble-clic-abra-visor-heic-una-sola-vez). |
| No veo las miniaturas | Cambia la vista a *Iconos grandes*. Si siguen en blanco, borra la caché: **Liberador de espacio en disco** → marca **Miniaturas** → **Aceptar**. También ayuda cerrar sesión y volver a entrar. |
| No aparecen las opciones del clic derecho | Windows 11 las guarda en el menú clásico: pulsa **Mostrar más opciones**, o haz **Mayús + clic derecho**. |
| Los videos `.MOV` del iPhone no abren | También usan HEVC y Visor HEIC solo maneja fotos. [VLC](https://www.videolan.org/) los reproduce gratis. |
| Una foto muestra un error | Puede estar dañada o usar algo no soportado (HDR con *gain maps*, AVIF o fotos de más de 100 MP en las miniaturas). Abre un *issue* con el archivo si puedes compartirlo. |

---

## Línea de comandos

```
visor-heic.exe <foto.heic>             abrir una foto
visor-heic.exe --convert <foto.heic>…  convertir a JPG junto al original
visor-heic.exe --install[-silent]      instalar
visor-heic.exe --uninstall[-silent]    desinstalar
visor-heic.exe --set-default           mostrar cómo elegirlo como predeterminado
```

Una vez instalado, el ejecutable está en
`%LOCALAPPDATA%\Programs\Visor HEIC\visor-heic.exe`.

## Compilar desde el código

Requiere [Rust](https://rustup.rs/) con la toolchain `x86_64-pc-windows-gnu`.
No hace falta Visual Studio.

```
rustup toolchain install stable-x86_64-pc-windows-gnu
rustup default stable-x86_64-pc-windows-gnu
powershell -ExecutionPolicy Bypass -File build.ps1
```

El script genera `dist\VisorHEIC-Instalador.exe`. Los archivos intermedios van a
`%LOCALAPPDATA%\visor-heic-build`, para que no se sincronicen si el proyecto
está en OneDrive. Para probar el núcleo:

```
cargo test -p heic-core
cargo run --release -p heic-core --example convert -- foto.heic foto.jpg
cargo run --release -p heic-core --example comparar_decodificadores -- <carpeta> <salida> 6
```

En [`pruebas/`](pruebas/README.md) están los scripts de PowerShell para probar
la conversión, las miniaturas, el registro y el visor.

| Carpeta | Contenido |
| --- | --- |
| `crates/heic-core` | Decodificación, color P3 → sRGB, EXIF y JPG |
| `crates/visor` | Visor Win32, instalador y conversión (`visor-heic.exe`) |
| `crates/heic-thumb` | Proveedor de miniaturas del Explorador (COM, `heic-thumb.dll`) |
| `tools/winres` | Dibuja el ícono e incrusta ícono, manifiesto y versión |
| `pruebas` | Scripts de prueba y diagnóstico |

La arquitectura, las decisiones técnicas y los problemas resueltos se explican
en [PRD.md](PRD.md). El paso a paso, con los intentos fallidos, está en
[BITACORA.md](BITACORA.md).

## Limitaciones

- Los videos `.MOV` del iPhone también usan HEVC y este visor no los reproduce.
  [VLC](https://www.videolan.org/) los abre gratis.
- Al estar registrado por usuario, el proveedor de miniaturas corre dentro del
  Explorador (Windows solo lo aísla si se registra con administrador). Rechaza
  fotos de más de 100 MP para no comprometer su memoria.
- No decodifica imágenes HEIF con AVIF, fotos en vivo como video, ni HDR con
  *gain maps*.
- Solo para Windows de 64 bits (x64).

## Licencia y créditos

Visor HEIC se distribuye bajo **MIT o Apache-2.0**, a tu elección
([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)).

- Decodificación HEIC: [`heic-rs`](https://github.com/tbraun96/heic-rs) y
  [`heif-oxide`](https://github.com/dan335/heif-oxide).
- Codificación JPG: [`jpeg-encoder`](https://github.com/vstroebel/jpeg-encoder).
  Este software se basa en parte en el trabajo del Independent JPEG Group.
- API de Windows: [`windows-rs`](https://github.com/microsoft/windows-rs).
  Paralelismo: [`rayon`](https://github.com/rayon-rs/rayon).

HEVC está cubierto por patentes en algunos países. Este proyecto es de código
abierto para uso personal y educativo. Si vas a redistribuirlo comercialmente,
revisa la normativa que te aplica.
