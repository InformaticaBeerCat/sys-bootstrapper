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

```bash
npm install
npm run tauri dev
```

`npm run typecheck` revisa los tipos del frontend y `cargo test --manifest-path src-tauri/Cargo.toml` corre los tests de Rust.

## Instaladores

```bash
npm run tauri build
```

Los archivos quedan en `src-tauri/target/release/bundle/`. Tauri no compila para otros sistemas: cada instalador se arma en su propio SO.

| SO | Formatos |
|---|---|
| macOS | `.app`, `.dmg` |
| Windows | instalador NSIS (`.exe`) |
| Linux | `.deb`, AppImage |

## Estructura

```
src/            interfaz React
src/api.ts      puente hacia los comandos de Rust
src/shared/     tipos compartidos por las vistas
src-tauri/      backend en Rust y configuración de Tauri
docs/manual/    manuales de usuario (ES / EN)
```

## Datos

La configuración y los registros guardados viven en:

- macOS: `~/Library/Application Support/sys-bootstrapper`
- Windows: `%APPDATA%\sys-bootstrapper`
- Linux: `~/.config/sys-bootstrapper`

Los archivos generados van a la carpeta de trabajo que se elige en Configuración. Por defecto es `~/sys-bootstrapper`, o `Documents\sys-bootstrapper` en Windows.

## Licencia

[MIT](LICENSE)
