# r83-led

Control de iluminación para el teclado **R83-Niemi101** (chip Sinowealth, USB `258A:0049`), en Rust, con interfaz gráfica (egui) y línea de comandos.

## Estado

**Experimental.** No hay protocolo oficial. Esta app usa el protocolo del controlador `SinowealthKeyboardController` de [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB), escrito para el FL Esports F11 (mismo VID:PID). OpenRGB lo tiene **desactivado**, porque ese VID:PID también lo usan teclados Redragon con otro firmware, y algunos quedaron inutilizados.

Los descriptores HID del R83 coinciden exactamente con los de ese protocolo: reporte de feature 5 de 5 bytes y reporte 6 de 1031 bytes.

## Medidas de seguridad

- Solo se abre el teclado si los descriptores HID coinciden exactamente.
- **Nunca se envía una plantilla fija.** Se lee el bloque de iluminación del teclado (`05 83 B6`), se cambian solo el byte de modo y el byte de brillo/velocidad del modo elegido, y se escribe de vuelta (`06 03 B6 …`).
- Antes de escribir se valida la marca `5A A5` en el offset `0x0E`. Si no está, no se escribe nada.
- Antes de la primera escritura se guarda una copia en `%APPDATA%\r83-led\` (`original.bin` nunca se sobrescribe).

## Uso

```sh
cargo build --release
target\release\r83-led.exe            # interfaz gráfica
target\release\r83-led.exe dump       # solo lectura: muestra el bloque y los parámetros
target\release\r83-led.exe modes      # lista de efectos
target\release\r83-led.exe set 3 4 2 arcoiris   # modo 3, brillo 4, velocidad 2
target\release\r83-led.exe restore "%APPDATA%\r83-led\original.bin"
```

Herramienta de diagnóstico que no envía nada al teclado: `cargo run --bin probe` (lista las interfaces y vuelca los descriptores).

## Formato conocido del bloque `B6` (1032 bytes)

| Offset | Significado |
|---|---|
| `0x00` | ID de reporte (`06`) |
| `0x01` | comando (`83` lectura / `03` escritura) |
| `0x02` | bloque (`B6`) |
| `0x0E–0x0F` | marca `5A A5` |
| `0x15` | modo activo (0 = apagado … `0x14`) |
| `0x25 + 2·modo` | nibble alto = velocidad (0–4), nibble bajo = brillo (0–4) |
| `0x24 + 2·modo` | `07` = colores arcoíris, `00` = color fijo |

## Pendiente

- Elegir el color fijo (bloque `B8`, aún sin verificar en este teclado).
- Control por tecla (bloque `BC`).
