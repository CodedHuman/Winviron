# Winviron

**Cozy procedural pixel art for your Windows desktop.**

Winviron builds small animated worlds from a seed and brings them to your Windows desktop. Pick a scene, change the light, and optionally add a pixel clock and date. Everything renders locally in Rust.

![Animated Lantern Town with canal reflections, a lantern boat, and people on the quay](docs/lantern-town.webp)

[View the still image](docs/lantern-town.png)

## Scenes

| Scene | What you’ll find |
| --- | --- |
| **Lantern Town** | Shopfronts and townhouses along a canal, with pedestrians, a lantern boat, and reflections. |
| **Fernwood Trail** | A woodland boardwalk and an irregular pond with a duck, lily pads, and butterflies or fireflies. |
| **Bramble Meadow** | Planted hillsides, a barn, a turning windmill, and sheep among banks of wildflowers. |
| **Snowfall Hollow** | Alpine peaks above snow-covered lodges, a frozen pond, and an ice skater. |

<p>
  <img src="docs/fernwood-trail.png" width="31%" alt="Fernwood Trail in daylight">
  <img src="docs/bramble-meadow.png" width="31%" alt="Bramble Meadow in daylight">
  <img src="docs/snowfall-hollow.png" width="31%" alt="Snowfall Hollow at dusk">
</p>

## Use on Windows

Winviron targets Windows 10 and 11. Download the **winviron-windows-x64** artifact from a successful [Windows build on `dev`](https://github.com/CodedHuman/Winviron/actions/workflows/windows.yml?query=branch%3Adev), extract it, and open `winviron.exe`.

1. Select a scene and set the lighting to **Day**, **Dusk**, **Night**, or **Follow local time**. Enter a seed to revisit a layout or choose **Shuffle seed** to regenerate landmarks, terrain, and details.
2. Leave **Animate wallpaper** selected and click **Apply wallpaper**. You can show the clock and date, or toggle weather effects such as falling snow and drifting clouds.
3. Click **Hide to tray** to keep the wallpaper running. Double-click the tray icon to reopen Winviron, or right-click it and choose **Quit** to return to the last applied still.

The animated preview and wallpaper target 30 frames per second. The live wallpaper plays behind the desktop icons on the primary monitor on compatible Windows Explorer desktops. It pauses when a maximized or fullscreen foreground window covers that monitor. Secondary monitors use the still image. Winviron submits frames through DirectComposition, with a layered-window presenter as a fallback. The status shows when Windows starts accepting changing frames or when a fullscreen app pauses them. If presentation fails, Winviron reports the error and keeps the still wallpaper.

**Refresh still wallpaper** keeps a picture background updated when the clock, lighting, or weather changes. Use **Fill** in Windows **Settings → Personalization → Background** for the intended crop. **Save PNG** exports a still at the primary display’s aspect ratio, up to 3840 × 2160. Winviron remembers your last applied settings. Click **Apply wallpaper** after reopening to resume.

Local lighting follows your clock. Day runs from 07:00–17:59, dusk from 05:00–06:59 and 18:00–19:59, and night from 20:00–04:59.

## Build from source

Install [Rust](https://rustup.rs/) and, on Windows, the [Visual Studio C++ build tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload.

```powershell
git clone --branch dev https://github.com/CodedHuman/Winviron.git
cd Winviron
cargo build --release --locked
.\target\release\winviron.exe
```

The renderer and PNG exporter also run on Linux and macOS. The sample clock in the command-line exporter uses a fixed date and time for reproducible images.

```sh
cargo run --release --locked --example render -- town night 408 lantern-town.png 1920 1080 --clock
cargo test --locked --all-targets
```

The renderer caches the seeded backdrop, draws motion into a reusable 768 × 432 frame, and scales it with nearest-neighbor sampling. The live surface presents frames directly, and a worker thread handles the still wallpaper files.

## License

Winviron is available under the [MIT License](LICENSE).
