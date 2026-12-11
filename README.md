<div align="center">

<img src="assets/icon.png" width="96" alt="Icono de REM83 LED">

# REM83 LED

**Controla la iluminación RGB de tu teclado REM83 sin el software del fabricante.**

[![Release](https://img.shields.io/github/v/release/Cristianperezd/rem83-led?label=descargar&color=845eff)](https://github.com/Cristianperezd/rem83-led/releases/latest)
[![CI](https://github.com/Cristianperezd/rem83-led/actions/workflows/ci.yml/badge.svg)](https://github.com/Cristianperezd/rem83-led/actions/workflows/ci.yml)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011-0078d4)
![Rust](https://img.shields.io/badge/hecho%20con-Rust-dea584)
[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-green)](LICENSE)

<img src="docs/screenshot.png" width="760" alt="Captura de REM83 LED">

</div>

---

## ✨ Qué hace

- **21 efectos** de iluminación: estático, respiración, arcoíris, ondas, estrellas, cascada…
- **Brillo y velocidad** en 5 niveles, y elección entre **arcoíris** o **color fijo**.
- **Vista previa animada** de un teclado 75 % que imita el efecto antes de aplicarlo.
- **Copias de seguridad automáticas** de la configuración original y botón para restaurarla.
- **Línea de comandos** para scripts y atajos.
- Un solo `.exe` de unos pocos MB, sin servicios en segundo plano ni telemetría.

## 📥 Instalación

1. Ve a **[Releases](https://github.com/Cristianperezd/rem83-led/releases/latest)**.
2. Descarga una de estas dos opciones:
   - `rem83-led-setup-x.y.z.exe`: **instalador** con acceso directo en el menú Inicio, opción de icono en el escritorio y de abrirse al iniciar Windows.
   - `rem83-led-portable-x.y.z.exe`: **versión portable**, sin instalar.
3. Conecta el teclado por cable USB y abre **REM83 LED**.

> Windows SmartScreen puede avisar porque el ejecutable no está firmado. Pulsa **Más información → Ejecutar de todas formas**.

## ⌨️ Teclados compatibles

| Teclado | ID USB | Nombre que reporta | Estado |
|---|---|---|---|
| REM83 | `258A:0049` | `R83-Niemi101` | ✅ Probado |

La app solo se conecta si el teclado expone **exactamente** los reportes HID esperados. Con cualquier otro dispositivo no envía nada.

## 🖥️ Línea de comandos

```text
rem83-led                         Abre la interfaz gráfica
rem83-led dump                    Lee y muestra la configuración (solo lectura)
rem83-led modes                   Lista los efectos con su número
rem83-led set <modo> [brillo 0-4] [velocidad 0-4] [color|arcoiris]
rem83-led restore <archivo.bin>   Restaura una copia de seguridad
```

Ejemplo: arcoíris a brillo máximo y velocidad media:

```powershell
rem83-led set 3 4 2 arcoiris
```

## 🛡️ Seguridad

El protocolo no es oficial. Se basa en el controlador `SinowealthKeyboardController` de [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB), escrito para el FL Esports F11, que usa el mismo chip y el mismo ID USB. OpenRGB lo tiene desactivado porque algunos teclados **Redragon** reutilizan ese ID con otro firmware, y escribirles quedó en bloqueos. Por eso REM83 LED es conservador:

1. **Verifica los descriptores HID**: reporte de feature 5 de 5 bytes y reporte 6 de 1031 bytes.
2. **Lee, modifica y escribe.** Nunca envía una plantilla fija: lee el bloque de iluminación del teclado y cambia solo el byte del efecto y el de brillo/velocidad.
3. **Valida el firmware**: si la marca `5A A5` no está en su sitio, no escribe nada.
4. **Hace una copia de seguridad** antes de la primera escritura, en `%APPDATA%\rem83-led\`. `original.bin` no se sobrescribe nunca.

Úsala bajo tu propia responsabilidad; consulta la [licencia](LICENSE).

## 🔧 Compilar desde el código

Necesitas [Rust](https://rustup.rs) (stable).

```powershell
git clone https://github.com/Cristianperezd/rem83-led
cd rem83-led
cargo run --release
```

Para generar el instalador en local, instala [Inno Setup 6](https://jrsoftware.org/isinfo.php) y ejecuta:

```powershell
cargo build --release
iscc /DAppVersion=0.1.0 installer\rem83-led.iss   # crea dist\rem83-led-setup-0.1.0.exe
```

`cargo run --bin probe` lista las interfaces HID del teclado y vuelca sus descriptores. No envía nada al teclado.

### Publicar una versión

1. Sube la versión en `Cargo.toml`.
2. Crea y sube la etiqueta: `git tag v0.2.0 && git push --tags`.
3. GitHub Actions compila, crea el instalador y la versión portable, y los publica en Releases.

## 🧬 Protocolo

Bloque de iluminación `B6` de 1032 bytes. Se lee enviando el feature report `05 83 B6 00 00 00` y leyendo después el feature report `06`. Se escribe con el feature report `06 03 B6 …`.

| Offset | Significado |
|---|---|
| `0x00` | ID de reporte (`06`) |
| `0x01` | comando: `83` lectura / `03` escritura |
| `0x02` | bloque (`B6`) |
| `0x0E–0x0F` | marca `5A A5` |
| `0x15` | efecto activo (`00` apagado … `14`) |
| `0x25 + 2·efecto` | nibble alto = velocidad (0–4), nibble bajo = brillo (0–4) |
| `0x24 + 2·efecto` | `07` = arcoíris, `00` = color fijo |

## 🗺️ Próximamente

- [ ] Elegir el color fijo (bloque `B8`)
- [ ] Iluminación por tecla (bloque `BC`)
- [ ] Icono en la bandeja del sistema y perfiles

## 🙏 Créditos

- El protocolo se basa en el trabajo de [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB).
- Interfaz hecha con [egui](https://github.com/emilk/egui) y comunicación USB con [hidapi](https://github.com/ruabmbua/hidapi-rs).

## 📄 Licencia

[MIT](LICENSE) © Cristianperezd
