[English](README.md) · [Português (Brasil)](README.pt-BR.md) · **Español**

# Prosa

Prosa convierte tu voz en texto en la aplicación donde escribes. Está pensado para quienes usan Omarchy con Hyprland. Tras descargar un modelo, puedes dictar sin conexión.

![Barra de grabación sobre un terminal en Hyprland](docs/evidencias/hyprland-1-gravando.png)

- **Dictar** con Alt derecho. Conserva la transcripción o deja que un modelo la revise.
- **Preguntar** con Alt+Shift+Espacio. Selecciona un texto y di «acórtalo» o haz una pregunta para ver la respuesta en una tarjeta.
- **Traducir** con Ctrl+Alt+Espacio. Habla en un idioma e inserta el texto en otro.

**Pruebas hasta el 26 de diciembre de 2026**

- **Omarchy**. El responsable del proyecto instaló la versión 0.1.0-6 en un PC con una RTX 5070 y un micrófono USB. Funcionaron el dictado, la traducción, las preguntas, la búsqueda web, la cápsula, el brillo y la bandeja.
- **macOS**. La aplicación se abrió y respondió a comandos. Nadie ha probado manualmente los atajos, los permisos ni el pegado. En **Windows** no se han hecho pruebas manuales.
- **Los proveedores con clave de API** devolvieron errores de autenticación con una clave falsa. Nadie ha probado una clave real ni Antigravity.

## Instalar en Omarchy

Comprueba con `omarchy version` que tienes la versión 4.5 o posterior. Consigue el paquete de una fuente de confianza o [compílalo tú](docs/INSTALACION.md#compilar-desde-el-código).

En la carpeta del paquete x86_64, ejecuta estos comandos. Solo el primero necesita `sudo`.

```bash
sudo pacman -U ./prosa-0.1.0-6-x86_64.pkg.tar.zst
omarchy-install-dictation-prosa
prosa
```

En **Transcripción**, elige **En este equipo** y descarga el modelo recomendado. Desactiva la revisión con IA durante la configuración y espera a que termine la descarga. Después, revisa **Estilo > Revisión > Literal** y las reglas por aplicación. Haz clic en un editor, mantén pulsado **Alt derecho**, habla y suelta la tecla.

Prosa sigue el idioma del sistema. Elige español, portugués o inglés en **Ajustes > Apariencia e inicio > Idioma de Prosa**.

[Guía completa](docs/INSTALACION.md) · [Windows y macOS](docs/INSTALACION.md#windows-y-macos) · [Otros escritorios Linux](docs/INSTALACION.md#otros-escritorios-linux) · [Solución de problemas](docs/INSTALACION.md#solución-de-problemas)

## Antes de dictar

En **Modelos** hay dos opciones independientes. La transcripción recibe audio. La revisión recibe texto y también puede responder y traducir. Usa [modelos locales](docs/INSTALACION.md#dictado-local) o una API que se cobra aparte. Las [suscripciones](docs/INSTALACION.md#suscripciones) solo sirven para la etapa de texto. Anthropic no autoriza explícitamente este uso de Claude.

Por defecto, Prosa guarda el audio y el historial en tu equipo sin cifrar y sin fecha de caducidad. Los servicios en la nube pueden recibir palabras del diccionario, títulos de ventanas y texto seleccionado. [Revisa la privacidad](docs/INSTALACION.md#privacidad). Nunca dictes en un campo de contraseña.

[Cómo contribuir](CONTRIBUTING.md) · [Seguridad](SECURITY.md)
