# SYS-BOOTSTRAPPER

Herramienta de escritorio para sysadmins (macOS, Windows y Linux): configuraciones y utilidades de uso frecuente en un mismo lugar.

- **Red**: IP privada y pública, interfaces, gateway, rutas, caché ARP, puertos en escucha, consultas DNS, prueba de puertos TCP, inspección de certificados TLS y reporte en JSON.
- **Servidores HTTP**: genera configuraciones de Apache, Nginx y Caddy.
- **Bases de datos**: genera scripts de creación de base y usuario para MySQL, PostgreSQL y MongoDB.

La interfaz está en español e inglés. Los manuales de usuario están en [`docs/manual`](docs/manual).

## Stack

[Tauri 2](https://v2.tauri.app/es/) (backend en Rust) con React, TypeScript y Vite.

## Requisitos

- Node.js 18 o superior
- Rust estable ([rustup](https://rustup.rs))
- Las dependencias de sistema de Tauri para tu SO: [prerrequisitos](https://v2.tauri.app/es/start/prerequisites/)

## Desarrollo

El código está en [`sys-bootstrapper/`](sys-bootstrapper); los comandos se corren desde ahí.

```bash
cd sys-bootstrapper
npm install
npm run tauri dev
```

`npm run typecheck` revisa los tipos del frontend y `cargo test --manifest-path src-tauri/Cargo.toml` corre los tests de Rust.

## Instaladores

```bash
npm run tauri build
```

Los archivos quedan en `sys-bootstrapper/src-tauri/target/release/bundle/`. Tauri no compila para otros sistemas: cada instalador se arma en su propio SO.

| SO | Formatos |
|---|---|
| macOS | `.app`, `.dmg` |
| Windows | instalador NSIS (`.exe`) |
| Linux | `.deb`, AppImage |

### En GitHub Actions

- **CI** (`.github/workflows/ci.yml`): en cada push a `main` y en cada pull request compila el frontend, corre clippy y los tests de Rust en macOS, Windows y Linux.
- **Release** (`.github/workflows/release.yml`): al subir un tag `v*` arma los instaladores de los tres SO (el `.dmg` es universal: Intel y Apple Silicon) y los deja en un release borrador. El tag tiene que coincidir con la versión de `sys-bootstrapper/package.json`.

```bash
git tag v0.1.0 && git push origin v0.1.0
```

Los instaladores no van firmados: macOS pide abrir la app con clic derecho → Abrir la primera vez, y Windows SmartScreen avisa antes de instalar.

## Estructura

```
.github/workflows/            CI y releases
docs/manual/                  manuales de usuario (ES / EN)
sys-bootstrapper/             el código de la app
├── src/                      interfaz React
│   ├── api.ts                puente hacia los comandos de Rust
│   └── shared/               tipos compartidos por las vistas
└── src-tauri/                backend en Rust y configuración de Tauri
```

## Datos

La configuración y los registros guardados viven en:

- macOS: `~/Library/Application Support/sys-bootstrapper`
- Windows: `%APPDATA%\sys-bootstrapper`
- Linux: `~/.config/sys-bootstrapper`

Los archivos generados van a la carpeta de trabajo que se elige en Configuración. Por defecto es `~/sys-bootstrapper`, o `Documents\sys-bootstrapper` en Windows.

## Licencia

[MIT](LICENSE)
