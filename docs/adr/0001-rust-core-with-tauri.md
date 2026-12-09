# 1. Rust core with a Tauri desktop app

- Status: accepted
- Date: 2026-12-08

## Context

Transferry must run on macOS first and Windows second, feel native, transfer files fast and be easy to contribute to.
The options were:

- **Fully native UIs** (SwiftUI on macOS, WinUI on Windows): best platform feel, but two UIs to build and maintain.
- **Rust GUI toolkits** (egui, iced, Slint, gpui): one language, but text input, accessibility and platform conventions
  are noticeably weaker on macOS.
- **Tauri 2**: a Rust backend with the system WebView (WKWebView, WebView2) rendering a web UI. Small binaries,
  one UI, and the largest pool of potential contributors (React/TypeScript).

## Decision

All protocol and transfer logic lives in Rust library crates. The desktop app is a Tauri 2 app whose React +
TypeScript + Tailwind frontend only renders state and calls Tauri commands. A CLI uses the same crates.

We do not use Next.js: Tauri serves static files, so server rendering and API routes would be dead weight.

## Consequences

- The UI is a WebView, not native controls. We compensate with native window chrome, system fonts and keyboard
  conventions.
- Because the core is a plain library, native frontends (e.g. a SwiftUI app or a Finder File Provider extension via
  UniFFI) can be added later without touching protocol code.
- Performance-critical work (transfers, hashing, large listings) stays in Rust; the frontend must virtualize long
  lists.
