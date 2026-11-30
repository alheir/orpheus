# orpheus

<img src="assets/preview.png" width="64" align="right">

Tiny Volume2 replacement for Windows 11. A single ~270 KB tray exe, no runtime.

- **Scroll over the taskbar** (any monitor): volume ±2% with the native flyout.
- **Left-click the tray icon**: switch back to the previous output (headphones ↔ speakers).
- **Right-click**: pick any output/input device, toggle "start with Windows", quit.

## Build

Needs Rust and the Windows SDK (`rc.exe`, for the exe icon).

```
cargo build --release   # -> target\release\orpheus.exe
```

Tip: disable outputs you never use (e.g. a monitor's HDMI audio) in
Settings > System > Sound > device > *Don't allow*, so they don't show up.
