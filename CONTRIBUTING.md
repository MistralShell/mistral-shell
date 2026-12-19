# Contributing to Mistral Shell

## Workflow
1. Create a branch: `git checkout -b feature/my-thing`
2. Commit your changes and push the branch.
3. Open a Pull Request. GitHub Actions builds the app automatically.
4. After review the PR is merged into `main`.

Releases are built by GitHub Actions when a tag like `v0.2.0` is pushed. Nobody uploads zips by hand:
the same installer works on Windows 10 and 11.

## Testing on both systems
Features that differ between Windows 10 and 11 (glass material, rounded corners, tray) must be tested on both.
Use `crate::system::is_win11()` in Rust to branch.

## Style rules (important!)
Mistral Shell must look like **one product**:
- Use only the tokens from `ui/styles/tokens.css` (colours, radii, fonts, motion). No new random colours.
- Reuse the components in `ui/styles/components.css` and `ui/src/components.rs`.
- Motion: smooth tweens (`--ms-ease`), no bouncing, no flashy effects.
- No Apple logos, icons, fonts (SF Pro) or wallpapers. Draw original assets.

## Safety rules
- Never modify system files or the registry outside our own keys.
- Anything you change in Windows must be restorable by `taskbar::restore()` / the emergency shortcut.
