# Voidrinth for Windows

Voidrinth 0.1.0 is a Windows x64 launcher for modded Minecraft, forked from
[Modrinth App](https://github.com/modrinth/code/tree/main/apps/app).

Install Node.js 24.15 or newer, pnpm 12.11.2, Rust via rustup (MSVC host),
a JDK 17 with `JAVA_HOME` pointing to it, and the
[Windows prerequisites for Tauri](https://v2.tauri.app/start/prerequisites/#windows):
Visual Studio C++ Build Tools with a Windows SDK and WebView2.
Run these commands from the repository root in PowerShell:

```powershell
rustup target add x86_64-pc-windows-msvc
pnpm install --frozen-lockfile
pnpm app:dev
```

Build the per-user installer with `pnpm app:build`. Look for
`target/x86_64-pc-windows-msvc/release/bundle/nsis/Voidrinth_0.1.0_x64-setup.exe`.
Local installers do not have GitHub auto-updates enabled. For GitHub builds, see the [release guide](RELEASING.md).
If the installed pnpm version differs, use
`npm exec --yes --package=pnpm@12.11.2 -- pnpm app:dev` to run with the pinned version.

The app commands create `packages/app-lib/.env` from the production API template
if it does not exist. The launcher stores settings and instances in
`%APPDATA%\io.voidrinth.launcher` by default; set `VOIDRINTH_CONFIG_DIR` to use
a different directory. It registers `voidrinth://` for its own links and opens
`.mrpack` files. New installations use the Void theme. Change it under
**Settings → Appearance**. The startup screen uses a GLSL glyph shader for the
Voidrinth emblem, with a static emblem when advanced rendering is unavailable.

Under **Playing as → Add account**, choose Microsoft, Ely.by, or an offline
profile. Ely.by supports two-factor codes and works with servers configured for
Ely.by. The launcher verifies the checksum of the authlib injector when
downloading it for the first Ely.by launch. Use a Microsoft account for Realms
and servers that verify Microsoft Minecraft accounts.

**Browse** searches Modrinth. Pick an instance to see compatible versions before
installing content. News displayed in the launcher is sourced from Modrinth.

In **Settings → Resources → Import from Modrinth**, use the detected
folder or choose the Modrinth settings folder containing `app.db` or the old
`settings.json`. Close Modrinth and Minecraft, then confirm. Voidrinth copies
the launcher data to a new folder, verifies it, and restarts into the copy.
A separate game data folder, if configured in Modrinth, is included.

The copy includes instances, worlds, mods, groups, local settings and saved
account records. WebView sessions are excluded; some accounts may ask you to
sign in again. The copy needs its own disk space. The source is kept, and the
previous Voidrinth library is kept separately. To switch back to that library,
close Voidrinth and rename `active-modrinth-profile` in the base Voidrinth
settings directory. Restore that filename to reopen the imported copy. Keep
`imported-modrinth` if you want to keep the copy, including changes made in it.

In **Settings → MCP**, enable the local server, choose a port,
and copy the connection JSON into a client that supports MCP Streamable HTTP
with a bearer header. The default address is `http://127.0.0.1:32198/mcp`. Reset
the token there if you need to revoke the previous connection. The panel shows
recent tool calls for the current launcher session. File changes, game controls,
and reading log contents require confirmation in Voidrinth. Available tools
cover instance groups and memberships, Modrinth mods, resource packs and shaders,
mod enable/disable, version freezes and removal, Minecraft options, world backups,
`.mrpack` import/export, and crash reports.

**Danger Mode** skips launcher confirmations for MCP calls.
It defaults to off and resets to off when upgrading from a build with a tool allowlist. The server
still requires its connection token. Import and export in this mode take a
`filename` inside the MCP pack folder shown in Settings; exports leave any
existing file with that name intact.

Discord Rich Presence requires a Discord application ID in
`VOIDRINTH_DISCORD_CLIENT_ID`. Crash reporting needs a fork-owned DSN configured
at build time via `VITE_VOIDRINTH_SENTRY_DSN`.
