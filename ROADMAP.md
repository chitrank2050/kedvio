# Kedvio Post-Public Roadmap & Backlog

This document tracks planned visual assets, presentation improvements, and ecosystem integrations parked for implementation after the repository is public.

---

## 🎨 Visual Branding & Media (High Priority)

### 1. Logo & Header Banner
- [ ] **Design Kedvio Brand Identity**:
  - Dark-mode optimized vector/SVG logo combining Apple Silicon and AI control plane motifs.
  - High-resolution SVG banner (`assets/banner.svg` or `assets/banner.png`) for `README.md` header.
- [ ] **Social Preview Image (Open Graph)**:
  - 1280x640 preview image for GitHub social cards and link unfurling (`assets/social-card.png`).

### 2. Interactive Terminal Demo Recording
- [ ] **Setup Charm VHS**:
  - Install VHS toolchain via `brew install vhs ttyd ffmpeg`.
  - Create reproducible tape script: `docs/demo.tape`.
- [ ] **Record Core Workflow**:
  - Step 1: `kedvio setup --client claude` (interactive/clean configuration).
  - Step 2: `kedvio doctor` (fast health checks and client detection).
  - Step 3: `kedvio savings` (local savings metrics and token accounting).
- [ ] **Render & Embed**:
  - Generate lightweight animated GIF/WebP (`assets/demo.gif` or `assets/demo.webp`).
  - Embed directly below the hero section in `README.md`.

---

## 📦 Distribution & Packaging (Post-Public)

### 3. Homebrew Tap & Formula
- [ ] Create `homebrew-kedvio` tap or submit to homebrew-core once repository meets star/maturity criteria.
- [ ] Automate formula updates in the GitHub Actions release workflow.

### 4. Cargo Ecosystem Distribution
- [ ] Publish crate to [crates.io](https://crates.io) (`cargo publish`).
- [ ] Support `cargo binstall kedvio` for fast binary installation without local compilation.

---

## 🔍 Future Client & Addon Expansions

### 5. Client Integrations
- [ ] Track official Claude Desktop MCP configuration APIs if/when standardized.
- [ ] Evaluate native VS Code / Cursor agent hooks if extension points become available.

### 6. Documentation Enhancements
- [ ] Add interactive asciinema player to docs site.
- [ ] Create visual architecture diagrams (`docs/assets/architecture.png`).
