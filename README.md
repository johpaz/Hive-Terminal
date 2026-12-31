# Terminal GPUI

Aplicación local para Linux, macOS y Windows con Rust, GPUI y Alacritty. El navegador usa el motor de cada sistema: WebKitGTK, WKWebView o WebView2, y se crea al abrir la primera URL. En Linux la ventana usa XWayland.

## Instalación

Descarga el archivo de tu sistema desde [Releases](https://github.com/johpaz/Hive-Terminal/releases).

| Sistema | Archivo | Primera vez |
| --- | --- | --- |
| Linux x64 y arm64 | `.AppImage` | Márcalo como ejecutable con `chmod +x` y ábrelo. Necesita GTK 3, WebKitGTK 4.1 y Zenity de tu distribución; si falta una biblioteca, al abrirlo indica qué instalar. |
| macOS 12 o posterior, Intel y Apple Silicon | `.dmg` | Arrastra **Terminal GPUI** a Aplicaciones. La aplicación no está notarizada por Apple: si macOS la bloquea, ve a **Ajustes del Sistema › Privacidad y seguridad** y pulsa **Abrir igualmente**. |
| Windows x64 | `-setup.exe` o `.msi` | Se instala solo para tu usuario. No está firmada: si aparece SmartScreen, pulsa **Más información › Ejecutar de todas formas**. El navegador necesita WebView2, que Windows 11 ya incluye. |

`SHA256SUMS` permite comprobar las descargas.

## Inicio

Busca **Terminal GPUI** en tu sistema o ejecuta `terminal-gpui /ruta/al/proyecto`. El lanzador de escritorio recupera las carpetas que tenías abiertas o, la primera vez, abre tu carpeta personal, o la del código si usaste `install.sh`.

**Abrir carpeta** añade otro proyecto a la misma ventana. Con más de uno aparece arriba una pestaña por carpeta, y cada una conserva sus shells, agentes, archivos, Git, navegador y paneles. Al cambiar de pestaña, los procesos de las demás siguen en marcha. **●** indica que la carpeta tiene un agente abierto. **×** cierra la carpeta y termina sus sesiones; si hay algún programa en marcha, pide un segundo clic. Al recuperar varias carpetas, cada una abre su shell cuando la muestras por primera vez.

**↗ Ventana** abre una carpeta en una ventana independiente. Las ventanas abiertas así, o con una ruta en la línea de comandos, no se recuerdan al volver a iniciar.

En Linux, para compilar e instalar el binario y el icono en tu cuenta, ejecuta `./install.sh`. El instalador usa Cargo, ImageMagick, desktop-file-utils y gtk-update-icon-cache.

## Desarrollo

Desde la carpeta del proyecto ejecuta `cargo run --locked -- .`. Para trabajar en otro repositorio, reemplaza el punto por su ruta o usa **Abrir carpeta**. En Linux la compilación usa las bibliotecas de desarrollo GTK 3, WebKitGTK 4.1 y las dependencias gráficas de GPUI, y el selector requiere Zenity. En macOS necesita Xcode, y en Windows, Visual Studio con el SDK de Windows.

## Publicar una versión

El workflow **Instaladores** construye los cinco paquetes con los scripts de `packaging/`. En cada pull request los construye y los deja como artefactos, sin publicarlos. `scripts/publicar.sh probar` sube la rama y abre ese pull request. Con él fusionado, `scripts/publicar.sh 0.1.0` desde `master` cambia la versión, crea el tag y publica el release.

## Paneles

- Arrastra los separadores para cambiar los tamaños. Arrastra una pestaña hasta el encabezado de otro panel para moverla.
- **◫** y **⊟** separan la pestaña activa hacia la derecha o hacia abajo. Cuando está sola, abren una shell en el nuevo espacio.
- **−** oculta el grupo completo. Pulsa su nombre en la barra inferior para recuperarlo. **□** maximiza y **❐** restaura.
- **↗** abre el panel en otra ventana. Ciérrala para devolverlo al proyecto. Al cambiar de ventana el navegador vuelve a cargar la URL. Al minimizar y restaurar conserva la página, salvo que pase 5 minutos oculta sin reproducir sonido: entonces se cierra para liberar memoria y vuelve a cargarse al mostrarla.
- **×** termina una sesión. El número de cada una es su posición entre las abiertas del mismo tipo, así que cambia al cerrar una anterior. Los botones superiores abren procesos independientes en la carpeta del proyecto. Los agentes usan la configuración y autenticación de sus propias CLI.
- Pulsa **+ Nuevo archivo** en **Archivos**, escribe un nombre o una ruta como `src/ejemplo.rs` y pulsa **Enter**. La carpeta debe existir. Si el editor tiene cambios pendientes, el archivo se crea y la edición actual sigue abierta.
- En **Archivos**, la flecha inserta la ruta en la última terminal seleccionada. El editor abre un archivo de texto a la vez y admite hasta 2 MB.
- **Git** se actualiza cada tres segundos cuando está visible. Pulsa **Ver ›** para revisar las líneas añadidas y eliminadas. **Ampliar** muestra la comparación en dos columnas si hay espacio. Pulsa **‹ Cambios** para volver a la lista. La vista muestra hasta 500 líneas de 500 caracteres cada una. Arrastra para seleccionar, o haz doble clic para una palabra y triple clic para una línea, y pulsa **Ctrl+C** o **Copiar selección**; los números de línea no se copian. **Copiar todo** copia la comparación completa. En la lista, el clic derecho sobre un archivo copia su ruta y el clic en el historial copia esa línea.
- Arriba a la derecha se muestran la CPU y la memoria que usa la aplicación, incluido el panel Navegador. Las cifras suman todas las carpetas de la ventana. Mientras haya un agente de código abierto en ella, desde su botón o desde una shell, aparece otro medidor con su consumo y el de los procesos que abre, como los servidores MCP. La CPU se mide sobre la capacidad total del equipo. No se incluyen otras ventanas ni Ollama.
- Si la carpeta contiene varios repositorios, **Git** muestra un botón por cada uno con su rama y sus cambios. Busca hasta tres niveles de subcarpetas y omite las ocultas, `node_modules`, `target` y `vendor`. Todas las acciones se aplican solo al repositorio elegido. Cada uno conserva su propio mensaje de commit mientras la aplicación está abierta.
- **+** prepara un archivo y **−** lo retira del índice. **Preparar todos** incluye los archivos nuevos y modificados de la lista, también las eliminaciones. Revisa los archivos antes de usarlo. **Crear commit** incluye el índice completo del repositorio. **Push ↑** abre el asistente de publicación. Sin remoto, el panel propone el nombre de la carpeta y lo busca en tu cuenta de GitHub al abrir o editar el campo. Puedes conectar un repositorio por nombre, usuario/repositorio o URL. Para crear uno nuevo, escribe solo el nombre y elige Privado o Público. Confirma el destino con **Push a origin/rama** para enviar los commits y configurar el seguimiento.
- **Sugerir con IA** propone un mensaje de commit a partir de los archivos preparados, con un modelo local. Puedes editarlo antes de crear el commit y cancelar mientras se genera. No reemplaza un mensaje que hayas escrito. Los archivos de bloqueo y los diffs largos se resumen.
- En HiveCode, la rueda, el clic izquierdo y el arrastre se envían al programa cuando solicita el ratón. Usa **Mayús + arrastrar** para seleccionar texto. **PgUp** y **PgDn** en la barra de la terminal permiten navegar por páginas.
- En **Navegador**, escribe una URL o pulsa uno de los puertos para abrir un servidor que ya esté ejecutándose.
- **Agente: no / Agente: sí**, en **Navegador**, decide si los agentes de la carpeta pueden usar ese mismo navegador. Está apagado hasta que lo actives y se recuerda por carpeta. Encendido, el agente puede abrir páginas, leer su texto, ver los errores de la consola y tomar capturas de lo que tú ves. No puede hacer clic ni escribir. En macOS las capturas muestran solo la parte visible de la página. Las páginas de este equipo (`localhost`) no piden más permiso; para cualquier otro sitio aparece una pregunta y el permiso dura hasta cerrar la carpeta. El botón dice **● Agente mirando** mientras lo usa.
- **Actividad** muestra qué hizo cada agente de la carpeta y a qué hora. Está apagado hasta que pulses **Registro: no**, y se recuerda por carpeta. Consulta [Actividad de los agentes](#actividad-de-los-agentes).

En macOS usa **⌘** en lugar de **Ctrl** en los atajos de la aplicación, salvo **Ctrl+Tab**. Así **Ctrl+C** y **Ctrl+V** llegan siempre al programa de la terminal.

| Atajo | Acción |
| --- | --- |
| Ctrl+Mayús+O | Abrir carpeta |
| Ctrl+Mayús+RePág y Ctrl+Mayús+AvPág | Carpeta anterior y siguiente |
| Ctrl+B | Archivos |
| Ctrl+Mayús+B | Navegador |
| Ctrl+Mayús+G | Git |
| Ctrl+Mayús+A | Actividad |
| Ctrl+Mayús+Enter | Maximizar o restaurar |
| Ctrl+Mayús+D | Dividir con una shell |
| Ctrl+Mayús+T | Nueva shell |
| Tab y Mayús+Tab | Navegar hacia delante y atrás en HiveCode y otras aplicaciones de terminal con el foco activo |
| Ctrl+Tab | Siguiente pestaña del grupo |
| Ctrl+C | Copiar selección, también en la comparación de Git, o interrumpir el proceso si no hay selección |
| Ctrl+Mayús+C | Copiar selección |
| Ctrl+V o Ctrl+Mayús+V | Pegar en la terminal; si copiaste una imagen, el agente abierto la recibe |
| Ctrl+S | Guardar archivo |
| F11 | Pantalla completa |

Los atajos de GPUI funcionan con el foco en la interfaz principal. Al escribir dentro de una página, el motor web recibe el teclado.

## Configuración

En la terminal, arrastra para seleccionar, haz doble clic para seleccionar una palabra o triple clic para seleccionar una línea. Haz clic en una URL subrayada para abrirla en el navegador predeterminado. Con el clic derecho puedes copiar, pegar o copiar el enlace completo.

La aplicación guarda la distribución y la URL por proyecto en `$XDG_CONFIG_HOME/terminal-gpui` o `~/.config/terminal-gpui`, y en Windows en `%APPDATA%\terminal-gpui`. Al reiniciar se inicia la shell principal. Las demás sesiones muestran un botón para volver a iniciar el programa.

Para añadir botones crea `profiles.json` en ese directorio con un mapa de nombres a listas de ejecutable y argumentos. Por ejemplo, `{"Python":["python3","-i"]}`. Los comandos deben estar en el PATH de la aplicación o usar rutas absolutas.

Las sugerencias de commit usan `curl` y, por defecto, `qwen3.5:4b` en Ollama (`ollama pull qwen3.5:4b`). Para usar otro modelo o `llama-server`, crea `ai.json` en ese directorio con la URL base compatible con OpenAI. Por ejemplo, `{"url":"http://127.0.0.1:8080/v1","model":"gemma"}`. El diff se envía a esa URL. Con un servidor remoto o un modelo `:cloud` de Ollama, el código sale de tu equipo.

Claude, Codex y OpenCode reciben el navegador al iniciarlos con su botón, solo para esa sesión y sin cambiar su configuración. Para otros agentes, o para los que escribas en una shell, registra un servidor MCP con el comando `terminal-gpui --mcp`. En Antigravity, por ejemplo, `agy mcp add navegador terminal-gpui -- --mcp` lo guarda en su configuración global. Funciona solo dentro de la aplicación: usa la variable `TERMINAL_GPUI_SOCKET`, que señala un socket privado de la carpeta.

## Actividad de los agentes

| Agente | Inicio y fin | Navegador integrado | Archivos, comandos y demás herramientas |
| --- | --- | --- | --- |
| Claude, con su botón | Sí | Sí | Sí |
| Codex, con su botón | Sí | Sí | Sí en Linux y macOS, sin indicar si fallaron |
| OpenCode, con su botón | Sí | Sí | No |
| HiveCode, Kimi, Antigravity (`agy`) y cualquiera escrito en una shell | Sí | Si registraste el servidor MCP | No |

El inicio y el fin tienen una precisión de unos dos segundos. Una ejecución más corta puede no aparecer, y la última acción puede faltar si el agente se cierra justo después. Un agente abierto por otro cuenta como parte del primero. Claude informa desde que activas el registro, aunque ya estuviera abierto. Codex hay que reiniciarlo si lo abriste antes, y el panel te avisa. También avisa si escribiste Claude o Codex en una shell: para ver sus acciones, ábrelo con su botón y usa `/resume` para retomar la conversación. Codex pide aprobar el hook de la aplicación la primera vez; hasta entonces no informa de sus acciones. Si tu perfil de Claude ya usa `--settings`, solo se anotan sus sesiones y el navegador.

La aplicación no cambia la configuración de los agentes. Por eso no registra los archivos ni los comandos de los que solo admiten hooks en su configuración, en el proyecto o en un plugin, como Kimi y Antigravity.

Con el registro apagado, Claude sigue informando a la aplicación, que lo descarta sin guardarlo. Con el registro activo se guardan la hora, el agente, la sesión, la herramienta, su resultado y duración, y un detalle corto: la ruta, la primera línea del comando o la dirección sin parámetros. No se guardan lo que le pides al agente, sus respuestas, el contenido de los archivos ni la salida de los comandos. Si un comando lleva una clave escrita en su primera línea, esa clave queda guardada.

El historial está en `activity`, dentro del directorio de configuración, y la aplicación no lo envía a ningún sitio. Ocupa como máximo unos 4 MB por carpeta. **Borrar** lo elimina.

Las versiones anteriores a este panel no reconocen la distribución que guarda esta: si vuelves a una de ellas, las carpetas se abren con la distribución inicial.

## Verificación

Ejecuta `cargo test --locked` para comprobar la distribución y las operaciones Git en un repositorio temporal dentro de target. El paquete de compatibilidad de xattr reexporta la versión actual para resolver una dependencia antigua de GPUI en Linux.
