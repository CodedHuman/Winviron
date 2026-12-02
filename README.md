# Winviron

**Cozy procedural pixel art for your Windows desktop.**

Winviron brings small animated, angled top-down pixel-art scenes to your Windows desktop. Each scene has a designed layout. Residents walk stone lanes, woodland trails, farm tracks, and snow-packed footways, stopping for activities and occasional events. The camera looks down over curved banks, rocky shelves, and planted rows. The renderer traces directional light through the terrain, tree canopies, and buildings so their shadows continue across paths and water. At night, windows and lanterns light nearby surfaces, and the optional clock sits directly over the scene. Everything renders locally in Rust.

![Lantern Town at dusk with amber lights, canal reflections, and the optional clock](docs/lantern-town.webp)

[View the still image](docs/lantern-town.png)

## Scenes

| Scene | What you’ll find |
| --- | --- |
| **Lantern Town** | An arched canal bridge, flower boxes, a café terrace, and an occasional paper lantern release. |
| **Fernwood Trail** | A wooded campsite with a spring-fed lily pond, fishing spots, and ducks. |
| **Bramble Meadow** | A creekside orchard, stone mill, raised crop beds, and a pasture with grazing sheep. |
| **Snowfall Hollow** | Snowy lodges, a frozen creek crossing, and gusts over the skating pond. |

<p>
  <img src="docs/fernwood-trail.png" width="31%" alt="Fernwood Trail in daylight">
  <img src="docs/bramble-meadow.png" width="31%" alt="Bramble Meadow in daylight">
  <img src="docs/snowfall-hollow.png" width="31%" alt="Snowfall Hollow at dusk">
</p>

## Use on Windows

Winviron targets Windows 10 and 11. Download the **winviron-windows-x64** artifact from a successful [Windows build on `dev`](https://github.com/CodedHuman/Winviron/actions/workflows/windows.yml?query=branch%3Adev), extract it, and open `winviron.exe`.

1. Pick a preset from the **Scenes** strip below the preview. In the **Wallpaper** panel, use **Lighting** to preview **Local**, **Day**, **Dusk**, or **Night**. The **Weather** and **Clock** switches update the preview.
2. Turn on **Live wallpaper** and click **Apply wallpaper**.
3. Click **Hide to tray** to keep the wallpaper running. Double-click the tray icon to reopen Winviron, or right-click it and choose **Quit** to return to the last applied still.

The animated preview and wallpaper target 30 frames per second. The live wallpaper plays behind the desktop icons on the primary monitor on compatible Windows Explorer desktops. It pauses when a maximized or fullscreen foreground window covers that monitor. Secondary monitors use the still image. Winviron submits frames through DirectComposition, with a layered-window presenter as a fallback. The status shows when Windows starts accepting changing frames or when a fullscreen app pauses them. If presentation fails, Winviron reports the error and keeps the still wallpaper.

**Refresh still** keeps a picture background updated when the clock, lighting, or weather changes. Use **Fill** in Windows **Settings → Personalization → Background** for the intended crop. **Save PNG** exports a still at the primary display’s aspect ratio, up to 3840 × 2160. Winviron remembers your last applied settings. Click **Apply wallpaper** after reopening to resume.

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
cargo run --release --locked --example render -- town night lantern-town.png 1920 1080 --clock
cargo test --locked --all-targets
```

The renderer caches each preset’s backdrop, draws activities and effects into a reusable 640 × 360 frame, and scales it with nearest-neighbor sampling. The live surface presents frames directly, and a worker thread handles the still wallpaper files.

## License

Winviron is available under the [MIT License](LICENSE).
