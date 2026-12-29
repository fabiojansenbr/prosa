[English](README.md) · [Português (Brasil)](README.pt-BR.md) · **Español**

# Prosa

Dictado por voz de código abierto para Linux, Windows y macOS. Dicta sin conexión con Whisper o usa tu clave de API.

[![Pruebas](https://github.com/fabiojansenbr/prosa/actions/workflows/testes.yml/badge.svg)](https://github.com/fabiojansenbr/prosa/actions/workflows/testes.yml)
[![Última versión](https://img.shields.io/github/v/release/fabiojansenbr/prosa)](https://github.com/fabiojansenbr/prosa/releases/latest)
[![Licencia MIT](https://img.shields.io/badge/license-MIT-blue)](https://github.com/fabiojansenbr/prosa/blob/main/LICENSE)
[![Linux, Windows y macOS](https://img.shields.io/badge/Linux%20%C2%B7%20Windows%20%C2%B7%20macOS-27344b)](https://github.com/fabiojansenbr/prosa/releases/latest)

<p align="center">
  <a href="docs/videos/prosa-en.mp4"><img src="docs/videos/prosa-en.webp" width="720" alt="En la demostración en inglés, la persona corrige el día de la cita al hablar y Prosa escribe el mensaje con la fecha correcta."></a><br>
  <a href="docs/videos/prosa-en.mp4">Ver con sonido (1:24, en inglés)</a> · <a href="#instalación">Instalar Prosa</a>
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/imagens/es/inicio-dark.png">
  <img src="docs/imagens/es/inicio-light.png" alt="Inicio con un año de actividad, textos recientes y atajos personalizados">
</picture>

## Qué puedes hacer

- **Dictar** en la aplicación que estés usando. Conserva la transcripción literal o deja que un modelo revise el texto.
- **Preguntar** y leer la respuesta en una tarjeta. Para reescribir un párrafo, selecciónalo y di «hazlo más corto».
- **Traducir** mientras dictas. Habla en un idioma y escribe en otro.
- **Buscar en el historial** por texto, aplicación o título de la ventana. Si guardaste la grabación, puedes volver a transcribirla.
- **Añadir nombres y términos** al diccionario para que Prosa sepa cómo escribirlos.
- **Elegir el estilo por aplicación.** Usa un tono informal en el chat y otro más formal en el correo.
- **Consultar el mapa de actividad.** Cada cuadrado representa un día. Cuanto más intenso sea el color, más palabras dictaste.
- **[Asistente](docs/INSTALACION.md#modo-asistente)** (experimental). Transcribe vídeos o reuniones, genera un resumen al terminar y contrasta las respuestas de la IA con la transcripción original.

## Capturas de pantalla

<p align="center">
  <img src="docs/imagens/es/faixa-traduzindo-dark.png" width="360" alt="Indicador de grabación con el inglés seleccionado como idioma de destino">
</p>
<p align="center">
  <a href="docs/imagens/es/modelos-local-dark.png"><img src="docs/imagens/es/modelos-local-dark.png" width="430" alt="Cinco modelos locales de Whisper con el tamaño de la descarga y el uso de memoria"></a>
  <a href="docs/imagens/es/cartao-light.png"><img src="docs/imagens/es/cartao-light.png" width="340" alt="Tarjeta de respuesta con una tabla que compara dos planes de alojamiento"></a>
</p>

## Instalación

Descarga los archivos solo desde la [página de versiones de Prosa](https://github.com/fabiojansenbr/prosa/releases/latest). Los nombres corresponden a la versión 0.4.0. [Consulta qué se ha probado](#pruebas). [Novedades de la versión 0.4.0](docs/novidades/0.4.0.md).

### Linux (Omarchy y Arch)

1. Descarga `prosa-0.4.0-1-x86_64.pkg.tar.zst`. En Omarchy, comprueba con `omarchy version` que tienes la versión 4.5 o posterior.
2. En la carpeta de descarga, ejecuta `sudo pacman -U ./prosa-0.4.0-1-x86_64.pkg.tar.zst`.
3. En Omarchy, ejecuta `omarchy-install-dictation-prosa` para configurar los atajos. En Arch sin Omarchy, sigue la [guía para otros escritorios](docs/INSTALACION.md#otros-escritorios-linux).
4. Ejecuta `prosa`.

### Windows (x64)

1. Descarga y abre `Prosa_0.4.0_x64-setup.exe`.
2. El instalador no tiene firma digital. Si SmartScreen muestra «Windows protegió su PC», comprueba el origen del archivo y selecciona **Más información > Ejecutar de todas formas**.
3. Termina la instalación y permite que las aplicaciones de escritorio usen el micrófono.

### macOS 13 o posterior

1. Descarga `Prosa_0.4.0_aarch64.dmg` para Apple Silicon o `Prosa_0.4.0_x64.dmg` para Intel.
2. Abre el DMG, arrastra Prosa a **Aplicaciones** e intenta abrirlo una vez.
3. Prosa no tiene un certificado de desarrollador de pago. Si macOS no puede verificar al desarrollador, comprueba el origen del archivo. En **Ajustes del Sistema > Privacidad y seguridad**, pulsa **Abrir igualmente** y confirma.
4. Concede los permisos de **Micrófono** para grabar y **Accesibilidad** para usar los atajos y pegar el texto.

## Primer dictado

1. En **Transcripción**, elige **En este equipo** y descarga el modelo recomendado de Whisper. Si lo prefieres, elige un proveedor e introduce tu clave de API.
2. Para dictar sin conexión, desactiva la revisión con IA. Para preguntar o traducir, elige un modelo de texto en **Modelos > Revisión**.
3. Haz clic en un editor. Pulsa el atajo de dictado, habla y vuelve a pulsarlo para terminar. En Omarchy también puedes mantener pulsada la tecla **Alt derecho** mientras hablas y soltarla al terminar. Pulsa **Esc** para cancelar.

- **Linux (Omarchy)** · Dictar `Alt+Espacio` · Preguntar `Alt+Shift+Espacio` · Traducir `Ctrl+Alt+Espacio`
- **Windows** · Dictar `Alt derecho` · Preguntar `Alt derecho+Espacio` · Traducir `Alt derecho+Shift`
- **macOS** · Dictar `Fn` · Preguntar `Fn+Espacio` · Traducir `Fn+Shift`

[Cambiar atajos](docs/INSTALACION.md#atajos-y-uso-diario) · [Solución de problemas](docs/INSTALACION.md#solución-de-problemas)

## Modelos

Elige un modelo para transcribir el audio y otro para revisar el texto, responder a preguntas y traducir.

| Opción | Modelos y proveedores |
| --- | --- |
| Audio · local | Whisper en la GPU o la CPU |
| Audio · [Clave de API](docs/INSTALACION.md#claves-de-api) | Groq, OpenAI, Mistral, Deepgram, ElevenLabs, Gemini, OpenRouter |
| Texto · local | Ollama |
| Texto · [Clave de API](docs/INSTALACION.md#claves-de-api) | Anthropic, OpenAI, Gemini, Groq, OpenRouter |
| Texto · [Suscripción](docs/INSTALACION.md#suscripciones) | Instala Claude Code, Codex o Antigravity en tu equipo e inicia sesión. |

La suscripción solo sirve para texto, a través de la aplicación de terminal del proveedor. Anthropic no autoriza explícitamente este uso de Claude.

## Actualizaciones

Antes de actualizar, [haz una copia del perfil](docs/INSTALACION.md#copia-de-seguridad-antes-de-actualizar). La versión 0.4.0 migra las bases de datos locales. Abre **Ajustes → Actualizaciones → Buscar ahora** y pulsa **Actualizar**.

De forma predeterminada, Prosa **te avisa** cuando sale una versión nueva. Mientras está abierto, consulta GitHub una vez al día sin enviar nada sobre ti. Cámbialo en **Ajustes > Actualizaciones**, donde también puedes elegir **No buscar**.

Prosa verifica la firma del proyecto antes de instalar la actualización. Usa el paquete de pacman en Arch u Omarchy, el instalador NSIS en Windows o Prosa en Aplicaciones en Mac. Si aparece **Descargar**, sigue las instrucciones de instalación manual que se indican a continuación.

- **Arch y Omarchy**: haz clic en **Actualizar**. Prosa descarga el paquete, comprueba la firma del proyecto, pide la contraseña del sistema y se vuelve a abrir en la versión nueva.
- **Windows**: haz clic en **Actualizar** o elige **Instalar automáticamente**.
- **macOS**: haz clic en **Actualizar**. Después, macOS puede volver a pedir los permisos de Micrófono y Accesibilidad.

Para actualizar a mano, cierra Prosa e instala la [última versión](https://github.com/fabiojansenbr/prosa/releases/latest). En Arch, ejecuta `sudo pacman -U ./prosa-0.4.0-1-x86_64.pkg.tar.zst` con el nuevo nombre del archivo y vuelve a abrir Prosa.

## Privacidad

- Prosa no requiere una cuenta ni recopila datos de uso. Con Whisper local, el audio se queda en tu equipo.
- Según los ajustes, los proveedores remotos pueden recibir audio o texto, entradas del diccionario, títulos de ventanas y texto seleccionado.
- De forma predeterminada, Prosa guarda las grabaciones y el historial indefinidamente, sin cifrar. [Elige qué guardar](docs/INSTALACION.md#privacidad).
- Nunca dictes en campos de contraseña. Los gestores del portapapeles pueden guardar el texto pegado.

## Pruebas

- El responsable del proyecto probó toda la aplicación (0.1.0-6) en un PC con **Omarchy** y una RTX 5070. Las [pruebas de extremo a extremo en Linux](docs/evidencias/e2e-linux/README.md) se ejecutan en un contenedor.
- En **macOS**, Prosa se abre y responde a comandos. Faltan pruebas manuales de grabación, atajos y pegado. En **Windows** aún no se han hecho pruebas manuales.
- Los **proveedores de API** solo se han probado con claves no válidas. Antigravity sigue sin probarse.

## Desarrollo

Prosa usa Rust, Tauri 2 y Svelte 5.

[Compilar desde el código](docs/INSTALACION.md#compilar-desde-el-código) · [Contribuir](CONTRIBUTING.md) · [Notificar un problema de seguridad en privado](SECURITY.md)

## Licencia

[MIT](LICENSE). El motor local incluye [whisper.cpp](crates/prosa-local/vendor/whisper.cpp/LICENSE), también con licencia MIT.
