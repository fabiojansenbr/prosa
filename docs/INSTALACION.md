[English](INSTALL.md) · [Português (Brasil)](INSTALACAO.md) · **Español**

# Instalación y uso

**Pruebas hasta el 26 de diciembre de 2026**

- **Omarchy**. El responsable del proyecto instaló la versión 0.1.0-6 en un PC con una RTX 5070 y un micrófono USB. Funcionaron el dictado, la traducción, las preguntas, la búsqueda web, la cápsula, el brillo y la bandeja.
- **Linux**. Las [pruebas de extremo a extremo](evidencias/e2e-linux/README.md) se ejecutan en un contenedor.
- **macOS**. La aplicación se abrió y respondió a comandos. Faltan pruebas manuales de grabación, atajos, permisos y pegado. En **Windows** no se han hecho pruebas manuales.
- **Los proveedores con clave de API** devolvieron errores de autenticación con una clave falsa. Nadie ha probado una clave real ni Antigravity.

**Índice**

- [Instalar en Omarchy](#instalar-en-omarchy)
- [Windows y macOS](#windows-y-macos)
- [Otros escritorios Linux](#otros-escritorios-linux)
- [Dictado local](#dictado-local)
- [Claves de API](#claves-de-api)
- [Suscripciones](#suscripciones)
- [Atajos y uso diario](#atajos-y-uso-diario)
- [Copia de seguridad antes de actualizar](#copia-de-seguridad-antes-de-actualizar)
- [Dictado y edición](#dictado-y-edición)
- [Modo Asistente](#modo-asistente)
- [Privacidad](#privacidad)
- [Solución de problemas](#solución-de-problemas)
- [Actualizar y desinstalar](#actualizar-y-desinstalar)
- [Compilar desde el código](#compilar-desde-el-código)

## Instalar en Omarchy

Comprueba con `omarchy version` que tienes la versión 4.5 o posterior. Prosa aún no está en AUR. Descarga `prosa-0.4.1-1-x86_64.pkg.tar.zst` solo desde la [página de versiones de Prosa](https://github.com/fabiojansenbr/prosa/releases/latest) o [compílalo](#compilar-desde-el-código). Descarga también `SHA256SUMS`. Incluye los paquetes de todos los sistemas. En la carpeta de descarga, ejecuta `sha256sum --ignore-missing -c SHA256SUMS`. Antes de instalar, comprueba que aparece `OK` junto al paquete que descargaste.

En la carpeta del paquete x86_64, ejecuta estos comandos. Solo el primero necesita `sudo`.

```bash
sudo pacman -U ./prosa-0.4.1-1-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

En **Transcripción**, elige **En este equipo** y descarga el modelo recomendado. Desactiva la revisión con IA durante la configuración y espera a que termine la descarga. Después, revisa **Estilo > Revisión > Literal** y las reglas por aplicación. Haz clic en un editor, mantén pulsado **Alt derecho**, habla y suelta la tecla.

El segundo comando crea `~/.config/prosa/shortcuts.lua` si aún no existe, selecciona Prosa y recarga Hyprland. Comprueba que `omarchy default dictation` devuelve `prosa`. Al cerrar la ventana, Prosa sigue en la bandeja.

Prosa sigue el idioma del sistema. Elige español, portugués o inglés en **Ajustes > Apariencia e inicio > Idioma de Prosa**.

Cambiar el idioma de la interfaz no altera los idiomas que hablas. Los idiomas de destino de la traducción siguen el idioma de la interfaz mientras mantengas la lista predeterminada en **Ajustes**.

## Windows y macOS

Descarga el instalador y `SHA256SUMS` solo desde la [página de versiones de Prosa](https://github.com/fabiojansenbr/prosa/releases/latest). Antes de abrir el instalador, compara la suma que devuelve el comando de abajo con la del mismo archivo en la lista. Ignora las diferencias entre mayúsculas y minúsculas.

### Windows (x64)

1. Descarga `Prosa_0.4.1_x64-setup.exe`. En PowerShell, entra en la carpeta de descarga y ejecuta `(Get-FileHash .\Prosa_0.4.1_x64-setup.exe -Algorithm SHA256).Hash`. Si la suma coincide, abre el instalador.
2. El instalador no tiene firma digital. Si SmartScreen muestra «Windows protegió su PC», comprueba el origen del archivo y selecciona **Más información > Ejecutar de todas formas**.
3. Instala [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) si falta. Termina la instalación y permite que las aplicaciones de escritorio usen el micrófono. Prueba en un editor sin privilegios de administrador.

### macOS 13 o posterior

1. Descarga `Prosa_0.4.1_aarch64.dmg` para Apple Silicon o `Prosa_0.4.1_x64.dmg` para Intel. En Terminal, entra en la carpeta de descarga y ejecuta `shasum -a 256 Prosa_0.4.1_aarch64.dmg`. En Intel, cambia `aarch64` por `x64`.
2. Abre el DMG, arrastra Prosa a **Aplicaciones** e intenta abrirlo una vez.
3. Prosa no tiene un certificado de desarrollador de pago ni está notarizado por Apple. Si macOS no puede verificar al desarrollador, comprueba el origen del archivo. En **Ajustes del Sistema > Privacidad y seguridad**, pulsa **Abrir igualmente** y confirma.
4. Concede los permisos de **Micrófono** para grabar y **Accesibilidad** para usar los atajos y pegar el texto.

Busca Prosa en la barra de menús. Si Fn abre los emojis, cambia su función en Teclado.

[Avisos de SmartScreen](https://learn.microsoft.com/es-es/windows/apps/package-and-deploy/publish-first-app) · [Guía de Apple para abrir apps de desarrolladores desconocidos](https://support.apple.com/es-es/guide/mac-help/mh40616/mac)

Después, [descarga un modelo](#dictado-local) y prueba los [atajos](#atajos-y-uso-diario).

## Otros escritorios Linux

En Arch con Hyprland 0.57+ **sin Omarchy**, instala el paquete y añade esta línea a `~/.config/hypr/hyprland.lua`.

```lua
dofile("/usr/share/prosa/omarchy/hyprland.lua")
```

En Sway o X11, asigna teclas a los [comandos](#atajos-y-uso-diario), incluido el de cancelar. Para pegar necesitas `wtype` en Sway o `xclip` y `xdotool` en X11. En X11, **Preguntar** ignora la selección y muestra las respuestas en una tarjeta. Los comandos para abrir sitios web siguen funcionando. En GNOME y KDE con Wayland, copia el texto de la tarjeta.

## Dictado local

1. En **Modelos > Transcripción > En este equipo**, descarga un modelo de Whisper. Reserva alrededor de 1 GB para el mayor y espacio para grabaciones. Prosa verifica el archivo de Hugging Face. Si se interrumpe, inicia la descarga de nuevo para reanudarla.
2. Selecciona el modelo descargado. En **Estilo > Revisión**, elige **Literal** para dictar sin conexión. Las reglas por aplicación tienen prioridad. Revisa cada una. **Ligera** y **Completa** pueden enviar texto para revisión.
3. Las consultas habituales en **Preguntar** y las traducciones en **Traducir** requieren un modelo de texto. Para procesar también el texto en tu equipo, instala Ollama y selecciónalo en **Modelos > Revisión**. Mantén la dirección local. Estos comandos instalan e inician el servicio en Arch y descargan varios GB.

```bash
sudo pacman -S ollama
sudo systemctl enable --now ollama
ollama pull gemma4:e4b
```

Para empezar, descarga solo el modelo recomendado. Si el dictado tarda mucho, prueba uno más pequeño. Los cinco tamaños son 874, 574, 264, 190 y 82 MB. Por defecto, Prosa libera la memoria tras 30 minutos de inactividad. El siguiente dictado vuelve a cargar el modelo. Para ver el texto mientras hablas, activa la vista previa y elige la barra en **Ajustes > Apariencia e inicio**.

**Hardware**. El motor local requiere AVX2, FMA, F16C y BMI2 en x86_64 o dotprod y FP16 en Linux aarch64. Apple Silicon usa Metal. Los Mac Intel usan el procesador. En Windows, Vulkan viene con el controlador gráfico. En Arch, la aceleración gráfica requiere `vulkan-icd-loader` y el controlador correspondiente.

| AMD | Intel | NVIDIA |
| --- | --- | --- |
| `vulkan-radeon` | `vulkan-intel` | `nvidia-utils` |

## Claves de API

Elige cada etapa por separado en **Modelos**. Por ejemplo, puedes transcribir en tu equipo y enviar solo texto para la revisión.

- **Transcripción**
  (Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter).
- **Revisión**
  (Anthropic, OpenAI, Gemini, Groq, OpenRouter).

Para guardar claves en Linux, instala y desbloquea un gestor compatible con Secret Service, como GNOME Keyring. Crea una clave con el proveedor, pégala en Prosa, guárdala y haz la prueba. La prueba de transcripción usa una grabación incluida en la aplicación. El proveedor puede cobrar por las llamadas a la API, incluso en las pruebas. [ChatGPT y la API se cobran por separado](https://help.openai.com/en/articles/8156019).

**Servidor propio** acepta una dirección compatible con la API de OpenAI. Usa HTTPS para servidores remotos. Con HTTP, el audio, el texto y las claves viajan sin cifrar.

## Suscripciones

**Ninguna de estas suscripciones cubre la transcripción en Prosa.** Solo para el texto, Prosa usa la aplicación oficial de terminal del proveedor con tu sesión. Revisa las condiciones y los límites del plan antes de instalarla. Inicia sesión con el comando indicado, selecciona la aplicación en **Modelos > Revisión** y pruébala.

- **Claude** · [Claude Code](https://code.claude.com/docs/en/setup) · `claude`
  - Anthropic no autoriza explícitamente este uso. Sus [reglas](https://code.claude.com/docs/en/legal-and-compliance) restringen el uso de credenciales de suscripción por terceros. Usar la aplicación oficial no garantiza el permiso. Tu cuenta podría sufrir restricciones. Si tienes dudas, usa una clave de API.
- **ChatGPT** · [Codex](https://learn.chatgpt.com/docs/codex/cli) · `codex login`
  - Codex admite el inicio de sesión de ChatGPT. OpenAI [recomienda claves de API](https://learn.chatgpt.com/docs/auth) para el uso automatizado.
- **Google AI** · [Antigravity](https://antigravity.google) · `agy`
  - Sin probar. Lee las [condiciones de Google](https://antigravity.google/terms). Los datos pueden usarse para mejorar productos y ser revisados por personas. Revisa la configuración de datos y evita el material confidencial. Prosa puede pedir a Antigravity que evite las búsquedas web, pero no puede desactivarlas. Borrar el historial de Prosa no elimina copias en Antigravity.

## Atajos y uso diario

| | Omarchy | Windows | macOS |
| --- | --- | --- | --- |
| Dictar | Mantén pulsado Alt derecho o pulsa Alt+Espacio | Alt derecho | Fn |
| Preguntar | Alt+Shift+Espacio | Alt derecho+Espacio | Fn+Espacio |
| Traducir | Ctrl+Alt+Espacio | Alt derecho+Shift | Fn+Shift |
| Cancelar | Esc | Esc | Esc |

Pulsa una vez para empezar y otra para terminar. En Omarchy, mantener pulsado y soltar solo funciona para dictar. Si usas AltGr, mantenlo pulsado solo un instante. Cambia las teclas en **Ajustes > Atajos**. Omarchy controla los dos atajos predeterminados de dictado.

**AltGr más rápido en Omarchy (opcional)**. Si tu teclado usa AltGr (`ISO_Level3_Shift`), añade `dofile("/usr/share/prosa/omarchy/altgr.lua")(180)` al final de `~/.config/prosa/shortcuts.lua` y ejecuta `hyprctl reload config-only`. Esto sustituye el atajo de esa tecla y desactiva la animación de la cápsula. Pulsar otra tecla durante los 180 ms cancela el inicio del dictado. Si el dictado se activa al escribir símbolos, aumenta el tiempo a 250 ms. Para volver al ajuste inicial, quita la línea y vuelve a cargar la configuración. El retardo de repetición del teclado se mantiene.

- En **Preguntar**, selecciona texto y di «hazlo más formal» para sustituirlo. Pregunta «¿qué significa esto?» para recibir una tarjeta. La búsqueda web depende del proveedor y de la configuración.
- **Traducir** usa el primer idioma de destino de **Ajustes**. Usa la barra o pasa el cursor sobre la cápsula para cambiarlo mientras grabas.
- Para mover la cápsula, elige **Libre** en **Ajustes > Apariencia e inicio > Posición de la cápsula** y arrástrala mientras grabas. En Wayland sin layer-shell, puedes mover la cápsula, pero no se guarda su posición. En Hyprland también puedes usar el brillo en los bordes de la pantalla.
- Añade nombres al **Diccionario**. Usa el **Historial** para recuperar texto o repetir una grabación si conservaste el audio. El límite de grabación predeterminado es de 15 minutos y puedes ampliarlo a 60.

**Terminal en Linux**. Usa un comando a la vez y repítelo para terminar.

```bash
prosa toggle dictar
prosa toggle preguntar
prosa toggle traducir en
```

El código debe estar entre los idiomas de destino en **Ajustes**; sin él, se usa el primero. Cambiar el idioma de Prosa también cambia los idiomas de destino, salvo que ya los hayas modificado. Usa `prosa stop` para finalizar la grabación, `prosa cancel` para descartarla, `prosa status --json` para ver el estado y `prosa show` para abrir la ventana.

## Copia de seguridad antes de actualizar

Antes de instalar la [versión 0.4.0](novidades/0.4.0.md), cierra Prosa y copia las carpetas de preferencias y datos indicadas en [Privacidad](#privacidad). Protege la copia, que puede incluir audio, transcripciones, atajos y la biblioteca del Asistente. La migración es automática. Para volver a la versión 0.3.1, cierra la aplicación, guarda el perfil de la versión 0.4.0 por separado y restaura la copia anterior a la migración.

## Correcciones por aplicación

Prosa da prioridad a los términos del diccionario presentes en el título de la ventana cuando el contexto está habilitado y a los que corriges con frecuencia en esa aplicación. Solo se incluyen palabras registradas. Si el sistema tarda en identificar la ventana, la transcripción en vivo usa el diccionario general.

Con **Aprender de mis correcciones** y el historial activos, el diccionario guarda localmente la grafía anterior, la palabra corregida, la aplicación y el recuento. Tras la misma corrección en dos dictados en la misma aplicación, Prosa puede aplicarla antes de la revisión. Las grafías contradictorias impiden la sustitución. El modo literal y los dictados breves que omiten la IA no aplican estas sustituciones. Si la revisión altera datos protegidos, como los ceros iniciales de un código, Prosa puede entregar la transcripción original. Comprueba los datos importantes antes de enviar.

Desactivar el aprendizaje o elegir **Nunca** en el historial suspende la creación y el uso de estas asociaciones. Los términos del diccionario siguen disponibles. Las asociaciones pertenecen al diccionario y no caducan con el historial. Edita o elimina una palabra para borrar sus asociaciones. Puedes deshacer la incorporación desde el aviso. En terminales y aplicaciones sin acceso al campo, añade palabras manualmente.

## Rendimiento del dictado

En **Inicio → Diagnóstico**, consulta los últimos 100 dictados pegados en esta sesión. La mediana es el valor central. El p95 indica el tiempo que no supera el 95 % de las mediciones. El total va desde la solicitud de parada hasta que termina el pegado. La revisión solo cuenta si se usa. Las correcciones dependen del aprendizaje de palabras y de si se pudo observar la edición. Borrar las medidas conserva el historial y el diccionario.

En **Modelos**, el modelo ligero de Whisper usa Base y el equilibrado usa Small. El **Perfil de transcripción** es independiente. Rápido dedica menos tiempo a pasajes dudosos, Equilibrado mantiene el comportamiento anterior y Máxima precisión permite más intentos. Repetir sigue leyendo la grabación completa.

Usa **Calibrar** con el motor libre. Compara los modelos instalados o tu archivo, la CPU, las GPU disponibles y los hilos con audio sintético local. El primer resultado fue el más rápido en esta prueba. Comprueba la precisión antes de aplicar los cambios. Cancelar puede esperar a que termine la operación actual. La liberación anticipada de memoria respeta el límite manual y se desactiva con cero.

En **Estilo**, **Omitir la IA en frases completas** se aplica a la revisión ligera de frases sencillas ya puntuadas. En **Ajustes**, **Adaptar a mi voz** usa el ritmo y las pausas y solo sube el volumen si está activo el refuerzo. Elige cada micrófono por nombre para separar los perfiles. La entrada predeterminada cuenta como una sola. Restablecer, desactivar o salir borra las medidas de voz. Ambas opciones empiezan desactivadas.

## Vocabulario del proyecto

1. En **Diccionario → Vocabulario del proyecto**, haz clic en **Elegir carpeta**. Prosa lee la carpeta una sola vez en tu equipo, sin mantener un vínculo ni guardar el nombre o la ruta en la base de datos.
2. Busca sugerencias o filtra por identificadores y bibliotecas. Marca cada término o usa **Seleccionar términos visibles**. Revisa también los términos seleccionados que oculten los filtros.
3. Desmarca los datos sensibles que hayan pasado los filtros. Los términos importados se añaden al diccionario general y, según tus ajustes, pueden enviarse a los proveedores de transcripción y revisión. Haz clic en **Importar selección** para añadir los términos o en **Cancelar** para salir sin guardar.

Para editar una palabra, filtra por **De proyectos** y haz clic en ella. Para deshacer una importación, despliega la lista de importaciones de carpetas, haz clic en **Quitar** y confirma. Prosa conserva las palabras anteriores y las que hayas editado.

## Modo desarrollador

Activa **Estilo → Código → Modo desarrollador** y dicta un fragmento a la vez. La opción comienza desactivada. Con revisión Ligera o Completa, di «código camel case nombre del cliente» para escribir `nombreDelCliente`. También puedes usar snake case y Pascal case. Siguen vigentes el modo Literal y las reglas por aplicación. Para probar todos los ejemplos, elige **ningún dictado** en **Entregar sin IA**. De lo contrario, los dictados cortos quedan sin formato. Quitar el límite también permite la revisión normal con IA de frases cortas comunes.

Prueba «código ruta src barra main punto rs» para `src/main.rs`, «código URL ejemplo punto com» para `https://ejemplo.com`, «código símbolo flecha» para `=>` o «código biblioteca react» para `React`. Guarda la grafía de tus bibliotecas en el diccionario. Comprueba si hay errores de transcripción.

Prosa escribe texto sin abrir enlaces, consultar carpetas ni ejecutar código. El formato se aplica en el equipo después de la transcripción, también al repetir desde el historial. Si reconoce el prefijo y la categoría, omite la revisión con IA incluso si la instrucción está incompleta. Las frases no reconocidas siguen la revisión habitual. El proveedor de transcripción de audio sigue siendo el mismo.

## Dictado y edición

**Diccionario → Paquetes de vocabulario**. Elige portugués, inglés o español independientemente del idioma de la interfaz. Despliega Tecnología, Medicina, Derecho o Ingeniería para revisar los términos antes de pulsar **Instalar**. Los paquetes vienen desactivados. Los proveedores de transcripción y revisión pueden recibir los términos activos. **Desinstalar** conserva tus palabras y correcciones. El CSV excluye los paquetes.

**Estilo → Edición por voz**. Selecciona una frase en un campo editable, usa **Preguntar** y di «Prosa editar sustituir viernes por lunes». Mantén la misma selección y ventana hasta que Prosa pegue el resultado. Indica un fragmento que aparezca una sola vez, como en «Prosa editar borrar ayer» o «Prosa editar nuevo párrafo antes de después». Para «Prosa editar crear lista», separa los elementos con punto y coma o saltos de línea. Consulta los ejemplos en **Ver comandos de edición**. Para deshacer, selecciona **todo el resultado** en la misma posición, en el mismo campo y en la misma ventana en menos de dos minutos y usa **Preguntar** con «Prosa editar deshacer».

**Dictar** escribe las palabras del comando. Si la transcripción falla al reconocer el prefijo, **Preguntar** puede enviar la selección a la IA como parte de una petición normal.

**Estilo → Atajos de texto**. Usa **Nuevo atajo de texto** para guardar tu texto con el nombre «firma». Usa **Dictar** y di solo «insertar mi atajo de texto firma». Elige revisión **Ligera** o **Completa** para la aplicación de destino y supera el límite de **Entregar sin IA**. Mantén el foco en un campo fuera de terminales. El atajo inserta texto sin formato y no abre enlaces. **Eliminar** borra el atajo y conserva los dictados anteriores.

En Linux, Windows y macOS, la edición y los atajos requieren que los servicios de accesibilidad identifiquen el campo y la posición del cursor o el intervalo de selección. En Mac, concede el permiso de Accesibilidad. Estos comandos no funcionan en terminales ni con **Reintentar**. Prosa los procesa localmente tras la transcripción. El proveedor de audio sigue siendo el mismo. El plazo del historial también se aplica a la selección y al texto insertado.

**Historial**. Abre un dictado de Whisper local y elige **Revisado** si aparecen dos versiones. Pulsa una palabra subrayada. Para cambiar solo la copia del historial, desmarca **Aprender esta corrección en el diccionario**. Luego elige una sugerencia o escribe de 2 a 40 letras y pulsa **Corregir**. La transcripción original y el texto ya pegado quedan intactos. Usa **Deshacer corrección** antes de que se guarden otros cambios. Los elementos sin datos de confianza o con palabras ambiguas pueden aparecer sin subrayado.

## Modo Asistente

1. Elige Whisper local en **Modelos** e instala un modelo. Para notas, resúmenes y sugerencias, elige **Ollama local** o la IA configurada en **Modelos**. Selecciona **Sin IA de texto** para usar solo transcripción, marcadores y búsqueda local.
2. Abre **Asistente** en la ventana o en la bandeja. Elige **Vídeo o clase** o **Reunión** y la salida que reproduce el sonido. Linux usa el monitor de PipeWire/PulseAudio, Windows usa WASAPI en modo compartido y macOS 13+ pide permiso de ScreenCaptureKit para capturar el audio del sistema. En Mac puedes [seleccionar una aplicación](#captura-y-fuentes).
3. Para consultar un proyecto, elige la carpeta, revisa la lista y confirma los archivos. Evita datos sensibles. El filtro no detecta todos los secretos. Vuelve a seleccionar la carpeta antes de la sesión para actualizar los archivos.
   Si eliges otro proveedor, autoriza el envío de la transcripción, el resumen y las preguntas durante esta sesión. Compartir fragmentos y rutas de archivos requiere otra autorización. Sin ese permiso, la consulta al proyecto se queda en este ordenador. Durante la escucha, si la IA de texto no está habilitada para el proyecto, Prosa busca una respuesta directa en la documentación y los comentarios del código. Abre **Ver fuentes** para consultar los fragmentos. El proveedor puede guardar el texto y cobrar por consulta. Pausar no revierte los envíos anteriores.
4. Avisa a los participantes y pide permiso. Se pueden oír otras aplicaciones y notificaciones. El micrófono opcional funciona independientemente del silencio de la llamada. Usa auriculares. El modo discreto oculta el texto del indicador, pero la ventana principal puede aparecer al compartir la pantalla.
5. Pulsa **Empezar a escuchar**. El atajo configurable en Ajustes o `prosa assistant` abre el panel o pausa y reanuda la sesión. Pausa antes de dictar. Cerrar el panel mantiene la escucha. Detén la sesión desde el indicador o la bandeja.
6. En **Resumen y conversación**, **Resumen y conversación locales** usa Gemma 3 4B si está instalado o el primer modelo local disponible. Al terminar, el Asistente analiza secciones consecutivas y combina los resultados. En reuniones, revisa las decisiones, tareas y dudas pendientes. En clases, repasa conceptos y tarjetas. Pulsa la hora para comprobar la intervención original. Sin IA puedes usar la transcripción, las notas manuales y la búsqueda local.

**Mejorar precisión** descarga un modelo de Whisper para el Asistente. La selección de GPU es automática e independiente del dictado y de Ollama. Tras la primera frase, revisa el dispositivo usado en **Transcripción**. En **Opciones avanzadas** puedes indicar el idioma original y los nombres esperados. Para traducir, abre **Traducción y sugerencias**.

Para volver a transcribir, activa el guardado del audio antes de empezar. En **Transcripción**, elige **Volver a transcribir el audio guardado**. La copia conserva las notas y el plazo original. El audio, el resumen y la conversación quedan en la sesión anterior. Sin audio, usa **Corregir texto**. Vuelve a generar el análisis para incluir las correcciones.

La próxima escucha empieza con las opciones de la última: tipo, salida, idiomas, modelos, micrófono, voces, modo discreto, sugerencias, plazo y audio. Revisa el micrófono antes de empezar. El título, los términos esperados y las autorizaciones de envío valen solo para una sesión. Si la salida se desconectó, se usa **Automático**. En Mac, **Escuchar solo una aplicación** también sigue activado. Si la aplicación se cerró, vuelve a elegirla.

### Captura y fuentes

- En macOS 13+, marca **Escuchar solo una aplicación** y elige una aplicación abierta antes de empezar. La captura incluye todas sus pestañas y ventanas. Si la aplicación se cierra o reinicia, la escucha se interrumpe sin pasar al audio de todo el sistema. Vuelve a seleccionarla. Linux y Windows capturan toda la salida elegida.
- En **Reunión**, **Incluir mi micrófono** activa la reducción local de eco con el audio de salida como referencia. Puede quedar eco o perderse parte de las voces simultáneas. La grabación opcional conserva el audio original.
- Tras confirmar la carpeta, escribe una pregunta y usa **Buscar en la base** o **Sugerir respuesta**. La búsqueda local combina términos exactos y algunas equivalencias en español, inglés y portugués, como «plazo» y «deadline». Abre **Ver fuentes** en la tarjeta. En **Conversación**, verifica cada afirmación por archivo y líneas o por sesión y hora. Si faltan fuentes o se contradicen, consulta los originales. Incluso una cita literal puede interpretarse mal.

### Biblioteca y revisión

**Nueva escucha** guarda el texto localmente hasta que lo elimines. También puedes elegir 7, 30 o 90 días o una **Sesión temporal**. El plazo cuenta desde el inicio y se aplica al consultar la biblioteca o iniciar otra sesión guardada. La base de datos del Asistente es independiente del dictado y no está cifrada. El audio es opcional y empieza desactivado. Es necesario para reproducir fragmentos. La agrupación experimental puede confundir voces simultáneas. Corrige las etiquetas en la transcripción. Las características acústicas se mantienen en memoria.

En **Biblioteca**, busca títulos, proyectos, notas o intervenciones. **Abrir** recupera lo guardado incluso tras interrupciones sin iniciar la escucha. **Abrir con IA** permite volver a elegir modelos y autorizar una carpeta. En **Conversación**, las fuentes indican horas o archivos y líneas. Marca hasta cuatro sesiones más del mismo proyecto por pregunta. La búsqueda selecciona fragmentos y puede omitir contexto. Las respuestas y referencias quedan en la conversación actual aunque se elimine otra sesión. Comprueba las fuentes. Prosa no envía respuestas a los participantes.

Para traducir después, elige **Resumen y conversación locales** y deja la traducción en directo desactivada. En **Transcripción**, elige un idioma y pulsa **Traducir transcripción**. Esto usa la IA de traducción elegida y puede sustituir traducciones anteriores. Puedes detener el proceso y reanudarlo. El original sigue visible.

Exporta Markdown, TXT, PDF (páginas de imagen) o SRT (subtítulos con horas aproximadas). Las exportaciones y copias de otros perfiles tienen una conservación independiente.

### Revisión

- Antes de empezar, activa **Voces y privacidad → Agrupar voces del sistema (experimental)**. En **Transcripción → Corregir voz**, cambia o quita la etiqueta de un fragmento. **Nombre para esta voz** se aplica a todo el grupo en la sesión. Guarda el campo vacío para quitar el nombre. La agrupación no identifica personas.
- Guarda sesiones con el mismo **Proyecto**. En **Conversación → Comparar con otras sesiones**, marca hasta cuatro y usa **Comparar decisiones en este dispositivo** para revisar posibles discrepancias. **Guardar selección** conserva solo referencias durante 7, 30 o 90 días, hasta el vencimiento de cada sesión como máximo. Usa **Marcar sesiones de la memoria** para reutilizarlas. Al preguntar, la IA elegida puede recibir fragmentos de esas sesiones. **Borrar memoria del proyecto** conserva las sesiones y conversaciones.
- En reuniones con **Notas y resúmenes**, abre **Resumen → Próximos pasos → Revisar tarea**. Comprueba las intervenciones por su hora, ajusta el título e incluye responsable y plazo solo si están confirmados. Tras corregir la transcripción, usa **Repetir análisis**. Revisa la vista previa antes de pulsar **Confirmar y guardar .ics**. Cada archivo contiene una tarea para importación manual. Prosa no envía invitaciones ni importa tareas automáticamente.

### Salida automática, subtítulos y traducción

En Omarchy, elige **Automático**. Con el panel abierto, Prosa revisa las salidas cada tres segundos. Si solo una está en uso, como **Soundcore P30i (Bluetooth)**, tiene prioridad. Con varias en uso, tiene preferencia la predeterminada si está activa. Sin reproducción o sin `pactl`, se usa la predeterminada. Si hay dudas, elige la salida manualmente. La fuente queda fija durante la sesión. Para cambiarla, finaliza y cierra la sesión antes de empezar otra.

La barra muestra la última frase y el avance de la siguiente. Pulsa **CC** para ocultar o mostrar el texto y **Sugerencia** para revisar una respuesta. Activa **Modo discreto** antes de compartir la pantalla. La ventana principal sigue mostrando el contenido.

Elige una IA de texto y selecciona **Traducir subtítulos a** antes o durante la sesión. Whisper detecta el idioma y la IA traduce cada frase confirmada. En el indicador, la frase actual queda en un espacio fijo y cambia una vez por frase, y la línea de abajo muestra lo que se está diciendo. La latencia y el coste dependen del modelo. Al exportar la transcripción se incluyen las traducciones terminadas.

### IA por tarea

Antes de empezar, elige por separado traducción, notas y resúmenes, y sugerencias. Puedes desactivar cada tarea. **Solo traducción local** selecciona Gemma 3 4B si está instalado o el primer modelo local disponible y desactiva las otras dos tareas. Elige el idioma y usa **Probar** en la fila de traducción para traducir una frase de ejemplo y cargar el modelo antes de la reunión.

Para usar Claude, elige Claude Code con tu suscripción o Anthropic con una clave de API en Modelos. **Ollama + Sonnet** traduce localmente y usa Sonnet para notas, resúmenes y sugerencias. **Haiku + Sonnet** usa Haiku para los subtítulos. Incluso con traducción local, los resúmenes remotos envían la transcripción y las sugerencias remotas envían la pregunta y las últimas frases. Compartir fragmentos del proyecto exige otra autorización. Si ocurre un error, el proveedor no cambia.

En Omarchy, **Instalar o iniciar Ollama** abre una terminal. Si hace falta, confirma la instalación con pacman (CUDA si funciona el controlador NVIDIA), el inicio del servicio y la descarga de varios GB de Gemma 3 4B por separado. Si el servicio ya funciona, usa **Descargar Gemma 3 4B**. Luego pulsa **Actualizar modelos**.

### Versión de prueba independiente en Omarchy x86_64

Si recibiste el actualizador experimental, ejecuta estos comandos en la carpeta de descarga, sin `sudo`. El primero verifica la descarga con la suma incluida.

```bash
sha256sum -c atualizar-prosa-omarchy.sh.sha256 &&
bash atualizar-prosa-omarchy.sh
```

Abre **Prosa Assistente (teste)** desde el menú o ejecuta `~/.local/bin/prosa-assistente`. La versión de prueba tiene su propio perfil, empieza sin IA de texto e incluye el modelo ligero de Whisper. Los atajos de Hyprland siguen controlando tu instalación habitual. Las claves de API de prueba se conservan hasta que se cierre el proceso. Las suscripciones por CLI usan la sesión existente de tu cuenta.

Para volver, guarda y cierra la sesión o exporta el trabajo temporal. Ejecuta `~/.local/bin/prosa-assistente voltar` para cerrar la prueba y abrir Prosa con la configuración y el historial originales. El actualizador conserva el paquete del sistema. Cuando haya dos versiones de prueba, `~/.local/bin/prosa-assistente anterior` alterna entre ellas y recupera cada perfil.

## Privacidad

Prosa no tiene cuenta, servidor intermediario ni telemetría de uso. Los servicios remotos aplican sus propias políticas de conservación.

- **Transcripción**. Whisper local mantiene el audio en tu equipo. Un proveedor remoto recibe el audio y puede recibir los idiomas elegidos y hasta 100 palabras del diccionario, incluidas las aprendidas.
- **Revisión**. Un modelo remoto puede recibir la transcripción, el diccionario, el perfil de estilo, el nombre de la aplicación y el título de la ventana. Desactiva el envío del contexto en **Ajustes > Privacidad**. El aprendizaje de estilo está activo por defecto y puede enviar al modelo hasta 20 transcripciones recientes aptas por vez. Desactívalo en **Estilo**.
- **Preguntar** también puede enviar el texto seleccionado al modelo. En la búsqueda separada con selección, Prosa envía tu petición oral sin el fragmento. Los buscadores y sitios que abres reciben los términos de búsqueda. Consulta la [limitación de Antigravity](#suscripciones).
- **Aprender palabras**. Hasta dos minutos después de un dictado, Prosa puede leer el campo en el que escribió, incluida una selección hecha allí, para detectar nombres que corregiste. Esto se queda en tu equipo, pero las palabras aprendidas entran en el diccionario. Desactívalo en **Diccionario**.

El **Historial** guarda texto y audio indefinidamente por defecto. Prosa no los cifra. Acortar el plazo elimina de inmediato los elementos vencidos. Desactiva el almacenamiento de audio o elige no guardar nunca el historial si puedes prescindir de los reintentos. Las claves se guardan en el almacén de credenciales del sistema.

| | Preferencias | Datos y modelos |
| --- | --- | --- |
| Linux | `~/.config/prosa` | `~/.local/share/prosa` |
| macOS | `~/Library/Application Support/prosa` | `~/Library/Application Support/prosa` |
| Windows | `%APPDATA%\prosa` | `%LOCALAPPDATA%\prosa` |

**Nunca dictes en un campo de contraseña.** Algunas aplicaciones y terminales no identifican estos campos. El texto pasa por el portapapeles y puede quedar en su historial.

## Solución de problemas

- **El atajo no responde**. En Omarchy, abre Prosa y prueba `prosa toggle dictar` dos veces. Si graba, comprueba `omarchy default dictation` y repite la [configuración](#instalar-en-omarchy). Si hay un conflicto, cambia el atajo en **Ajustes**.
- **Sin audio**. Comprueba los permisos del micrófono y prueba la entrada en **Ajustes**. Espera a que se active antes de hablar, sobre todo con Bluetooth.
- **Transcripción lenta o fallida**. Comprueba el espacio libre, prueba un modelo menor y usa el procesador si falla la tarjeta gráfica. Revisa los [controladores](#dictado-local). Si se rechaza la clave, desbloquea el almacén de credenciales, verifica la clave y consulta los límites del proveedor.
- **Falta el texto**. Mantén la misma ventana activa. Prosa puede enviar el atajo de pegado sin que la aplicación lo acepte. Revisa el **Historial**. Cambiar de ventana o dictar varias líneas en una terminal puede enviar el texto a una tarjeta. Mantén desactivado el pegado de varias líneas en la terminal para evitar ejecutar comandos. Prosa no reconoce las terminales dentro de editores como VS Code: evita dictar varias líneas allí.

En Linux, ejecuta `prosa quit`, luego `prosa 2>&1 | tee ~/prosa.log` y reproduce el problema. Revisa el registro en tu equipo. Nunca publiques secretos, grabaciones ni texto dictado.

## Actualizar y desinstalar

Antes de actualizar, [haz una copia del perfil](#copia-de-seguridad-antes-de-actualizar). La versión 0.4.0 migra las bases de datos locales. Abre **Ajustes → Actualizaciones → Buscar ahora** y pulsa **Actualizar**.

De forma predeterminada, Prosa **te avisa** cuando sale una versión nueva. Mientras está abierto, consulta GitHub una vez al día sin enviar nada sobre ti. Cámbialo en **Ajustes > Actualizaciones**, donde también puedes elegir **No buscar**.

Prosa verifica la firma del proyecto antes de instalar la actualización. Usa el paquete de pacman en Arch u Omarchy, el instalador NSIS en Windows o Prosa en Aplicaciones en Mac. Si aparece **Descargar**, sigue las instrucciones de instalación manual que se indican a continuación.

- **Arch y Omarchy**: haz clic en **Actualizar**. Prosa descarga el paquete, comprueba la firma del proyecto y usa polkit para pedir la contraseña del sistema. Prosa se vuelve a abrir tras la instalación. Si no aparece la ventana de contraseña, ejecuta en el terminal el comando que muestra Prosa y vuelve a abrir la aplicación.
- **Windows**: haz clic en **Actualizar** o elige **Instalar automáticamente**.
- **macOS**: haz clic en **Actualizar**. Después, macOS puede volver a pedir los permisos de Micrófono y Accesibilidad.

Para actualizar a mano, cierra Prosa y descarga la [última versión](https://github.com/fabiojansenbr/prosa/releases/latest). En Windows, ejecuta el instalador. En macOS, sustituye Prosa en Aplicaciones. En Arch u Omarchy, ejecuta estos comandos en la carpeta de descarga con el nuevo nombre del archivo. Se conservan tus preferencias y el historial.

```bash
prosa quit
sudo pacman -U ./prosa-0.4.1-1-x86_64.pkg.tar.zst
prosa
```

Antes de quitar Prosa, elige otra herramienta de dictado en Omarchy, desactiva el inicio automático en **Ajustes** y borra las claves que no quieras conservar en **Modelos**. Estos comandos conservan tus [archivos locales](#privacidad).

```bash
prosa quit
sudo pacman -R prosa
```

## Compilar desde el código

**Omarchy / Arch**. Instala `base-devel`. Desde la raíz del proyecto, ejecuta como usuario normal. Esto compila tu copia de trabajo, ejecuta las pruebas de Rust e instala el paquete. Usa `makepkg -s` para generar el paquete sin instalarlo.

```bash
cd packaging/aur
makepkg -si
```

**Windows / macOS**. Instala [Rust](https://rustup.rs), Node.js 24 y CMake. En macOS ejecuta `xcode-select --install`. En Windows instala las herramientas de compilación de C++ de Visual Studio y el [Vulkan SDK 1.4 para x64](https://vulkan.lunarg.com/sdk/home). Abre un nuevo PowerShell y define `$env:CARGO_TARGET_DIR = 'C:\t'` para acortar las rutas.

Desde la raíz, ejecuta las dos primeras líneas y la de tu sistema.

```bash
npm --prefix ui ci
cd crates/prosa
npx @tauri-apps/cli@2.13.1 build --ci --bundles nsis -- --locked           # Windows
CI=true npx @tauri-apps/cli@2.13.1 build --ci --bundles dmg -- --locked    # macOS
```

Encontrarás el instalador en `C:\t\release\bundle` en Windows o `target/release/bundle` en macOS. Consulta [desarrollo y pruebas](../CONTRIBUTING.md).
