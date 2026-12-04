# Pruebas y diagnóstico

Estos son los scripts con los que se probó Visor HEIC mientras se construía. La
[bitácora](../BITACORA.md) cuenta en qué momento se usó cada uno y qué se
decidió con su resultado.

Todos son para **Windows PowerShell 5.1** (el que trae Windows) y reciben las
rutas como parámetros. Se ejecutan así:

```
powershell -ExecutionPolicy Bypass -File pruebas\<script>.ps1 [parámetros]
```

## Scripts

| Script | Qué prueba | ¿Abre ventanas? | Resultado con las fotos de prueba |
| --- | --- | --- | --- |
| [`convertir-todas.ps1`](convertir-todas.ps1) | Convierte todas las fotos HEIC de una carpeta con el ejemplo `convert` de `heic-core` y cuenta aciertos, fallos y tiempo. | No | `OK=40 FALLOS=0` en 17–18 s |
| [`verificar-jpg.ps1`](verificar-jpg.ps1) | Abre un JPG con el decodificador de Windows y muestra *Orientation*, marca, modelo y fecha del EXIF. | No | 4032 × 3024, *Orientation* = 1, Apple, iPhone 13 Pro Max |
| [`probar-dll.ps1`](probar-dll.ps1) | Carga `heic-thumb.dll` y comprueba que exporta `DllGetClassObject` y `DllCanUnloadNow`. | No | Ambas exportadas |
| [`probar-miniatura.ps1`](probar-miniatura.ps1) | Pide al shell la miniatura de un archivo, como el Explorador, y la guarda en PNG. | No | 72 × 96 en 93–415 ms |
| [`diagnosticar-asociacion.ps1`](diagnosticar-asociacion.ps1) | Muestra qué app y qué proveedor de miniaturas resuelve Windows para `.heic`, e intenta crear la clase COM dentro y fuera del proceso. | No | Encontró la causa del error de miniaturas |
| [`verificar-instalacion.ps1`](verificar-instalacion.ps1) | Lista los archivos y las claves del registro del instalador, y si existen. Sirve después de instalar y después de desinstalar. | No | Todo «existe» tras instalar y todo «no está» tras desinstalar |
| [`probar-visor.ps1`](probar-visor.ps1) | Abre el visor con una foto, pasa a la siguiente, hace zoom y captura cada paso. | **Sí**, el visor | «1 de 40 · 21 %» → «2 de 40» → «51 %» |
| [`capturar-configuracion.ps1`](capturar-configuracion.ps1) | Abre un enlace `ms-settings:` y captura la ventana de Configuración. | **Sí**, Configuración | El enlace con `registeredAppUser` abre la lista general |
| [`capturar-ventana-nueva.ps1`](capturar-ventana-nueva.ps1) | Ejecuta un programa, detecta las ventanas nuevas, captura la primera y las cierra. | **Sí** | Reveló el aviso azul de «ve a Configuración» (`Shell_Dialog`) |
| [`probar-abrir-con.ps1`](probar-abrir-con.ps1) | Llama a `SHOpenWithDialog` con las banderas OAIF indicadas. | **Sí**, «Abrir con» | Windows 11 bloquea las variantes que piden registrar la asociación |

Además, en Rust:

| Programa | Qué prueba | Resultado |
| --- | --- | --- |
| [`crates/heic-core/examples/comparar_decodificadores.rs`](../crates/heic-core/examples/comparar_decodificadores.rs) | El prototipo con el que se eligió el decodificador: decodifica con `heic-rs` y con `heif-oxide`, mide ambos y guarda una versión reducida de las dos primeras fotos para comparar a ojo. | `heic-rs` 0,11–0,16 s y `heif-oxide` 0,17–0,27 s por foto de 12 MP |
| [`crates/heic-core/examples/convert.rs`](../crates/heic-core/examples/convert.rs) | Convierte una foto a JPG e imprime los tiempos. | Decodificar 0,16 s y total 0,40 s |

```
cargo run --release -p heic-core --example comparar_decodificadores -- <carpeta> <salida> 6
cargo run --release -p heic-core --example convert -- foto.heic foto.jpg
cargo test -p heic-core
```

## Secuencia recomendada

1. `cargo test -p heic-core`: las dos pruebas unitarias.
2. `cargo build --release -p heic-core --example convert`, luego
   `convertir-todas.ps1 -Carpeta <fotos> -Salida <temporal>`, y
   `verificar-jpg.ps1` sobre uno de los JPG.
3. `build.ps1` e instalar con `dist\VisorHEIC-Instalador.exe --install-silent`.
4. `verificar-instalacion.ps1`, `probar-dll.ps1` y `probar-miniatura.ps1`.
5. Con la pantalla libre: `probar-visor.ps1`.
6. Desinstalar con `--uninstall-silent` y volver a correr
   `verificar-instalacion.ps1`.

## Códigos que aparecen

| Código | Significado | Dónde salió |
| --- | --- | --- |
| `0x80040154` | `REGDB_E_CLASSNOTREG`: la clase COM no está registrada para quien la pide | Miniaturas, antes de `DisableProcessIsolation` |
| `0x8004B205` | `WTS_E_EXTRACTIONPENDING`: la miniatura aún se está generando | `probar-miniatura.ps1` reintenta solo |
| `Shell_Dialog` + `Shell_Dim` | El aviso azul de Windows 11 que remite a Configuración | `SHOpenWithDialog` con registro forzado |

## Origen

Los scripts originales vivían en una carpeta temporal de la sesión de desarrollo
y se borraron con la limpieza de Windows. El 4 de diciembre de 2026 se
recuperaron del registro de la sesión, sin cambiar la lógica. Durante la
recuperación:

- **Se renombraron** al español:

  | Original | Ahora |
  | --- | --- |
  | `gui-test.ps1` | `probar-visor.ps1` |
  | `thumb-test.ps1` | `probar-miniatura.ps1` |
  | `assoc-diag.ps1` | `diagnosticar-asociacion.ps1` |
  | `settings-test.ps1` | `capturar-configuracion.ps1` |
  | `newwin-test.ps1` | `capturar-ventana-nueva.ps1` |
  | `openwith-variant.ps1` | `probar-abrir-con.ps1` |
  | `heic-eval` | `comparar_decodificadores.rs` |

- **Se convirtieron en scripts** cuatro comandos que se habían escrito
  directamente en la consola: `verificar-jpg`, `probar-dll`,
  `verificar-instalacion` y `convertir-todas` (este último era un bucle de
  Bash).
- **Se quitaron las rutas personales**, que pasaron a ser parámetros, y se
  agregó una ayuda al inicio de cada script.
- **Se corrigieron errores que había en los originales:**
  - `diagnosticar-asociacion` asignaba `$pid`, que es de solo lectura en
    PowerShell, así que fallaba en la última sección.
  - `probar-visor` leía la memoria después de cerrar el proceso y siempre
    mostraba 0 MB.
  - `probar-miniatura` daba errores confusos si el archivo no existía y no
    reintentaba con `0x8004B205`.
- **Se actualizó la lectura de la elección del usuario.** Windows 11 guarda
  «Abrir con → Siempre» en `UserChoiceLatest\ProgId` y deja `UserChoice` con el
  valor anterior. `diagnosticar-asociacion` y `verificar-instalacion` muestran
  ahora ambas claves.

**Verificación tras la recuperación (4 dic 2026).** Se volvieron a ejecutar,
con las 40 fotos reales, los seis scripts que no abren ventanas y los dos
ejemplos en Rust, y todos funcionaron. Los cuatro que abren ventanas se
revisaron sin errores de sintaxis, pero no se volvieron a ejecutar. Sus
resultados en la tabla son los de la sesión original del 3 de noviembre.
