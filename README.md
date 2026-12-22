# SafeTune

Optimizador y debloater **reversible y auditable** para Windows 10/11 escrito en Rust nativo con [Iced](https://github.com/iced-rs/iced) (sin Electron ni WebView2).

## Características del MVP

- **Perfiles curados y honestos:** `Privacidad`, `PC Modesta (4-8 GB)` y `Gaming Seguro` (sin tocar sistemas anti-cheat ni archivos críticos del SO).
- **Motor transaccional con Snapshots:** Antes de aplicar cualquier cambio, guarda el estado exacto previo en `%LOCALAPPDATA%\SafeTune\snapshots\snapshot_<timestamp>.json` (incluyendo si la clave no existía).
- **Simulación previa (Dry-Run):** Inspecciona qué claves del Registro cambiarán antes de aplicar nada.
- **Reversión en 1 clic:** Restaura el estado previo exacto desde cualquier snapshot guardado.
- **Inicio de Windows reversible:** Lista y desactiva/reactiva entradas de `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` moviéndolas de forma segura a `HKCU\Software\SafeTune\DisabledRun`.
- **Apps Bloatware (Appx):** Lista blanca curada de aplicaciones preinstaladas seguras de eliminar con confirmación explícita.
- **Telemetría local en vivo:** Muestra uso actual de RAM, CPU y memoria propia del proceso en la cabecera.

## Arquitectura

- `src/tweaks.rs`: Catálogo auditable de tweaks HKCU con nivel de riesgo (`Seguro`, `Afecta Xbox`, `Avanzado`) y lectura/escritura vía `winreg`.
- `src/snapshot.rs`: Planificador dry-run, persistencia JSON y rollback transaccional reversible.
- `src/startup.rs`: Gestión reversible de programas de inicio del usuario actual.
- `src/apps.rs`: Consulta y eliminación confirmada de paquetes Appx de la lista blanca.
- `src/main.rs`: Interfaz gráfica nativa oscura en `iced 0.13`.

## Compilación y ejecución (Windows)

```powershell
cargo test
cargo build --release
.\target\release\safetune.exe
```

## Licencia

MIT
