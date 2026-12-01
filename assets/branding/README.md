# AXION Brand Assets (`assets/branding/`)

This directory is the **canonical, immutable home** for user-supplied AXION brand logos.

## Required Files

| Filename | Format & Specs | Purpose |
| --- | --- | --- |
| `logo.webp` | Opaque WebP (`2048x2048`, midnight-navy `#192136` backdrop) | OS desktop application icon source (`.ico`, `.icns`, `.png` bundle icons, dock/taskbar/installer icon) |
| `logo_nobg.webp` | Transparent WebP (`600x600`, alpha channel) | Splash screen centerpiece, Onboarding brand header, sidebar brand mark, and subtle Home canvas watermark |

## Agent Invariant

**NEVER** overwrite, re-encode destructively, or AI-regenerate `logo.webp` or `logo_nobg.webp`. Build scripts may derive resized `.png`/`.ico`/`.icns` artifacts into `target/` or `assets/generated/` without mutating these source files.
