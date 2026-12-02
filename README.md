# Winviron

**Cozy procedural pixel art for your Windows desktop.**

Winviron brings four animated, angled top-down pixel-art places to your Windows desktop. Each preset has its own terrain, with walkable surfaces, solid obstacles, and foreground objects that can hide passing residents.

Weather, available supplies, and nearby residents influence what people do. Their actions leave visible changes in the world, from an empty market tray to a line of skate marks that fades in falling snow.

![Live previews of the market, forest campsite, working farm, and skating pond](docs/living-scenes.webp)

## Scenes

| Scene | What you’ll find |
| --- | --- |
| **[Lantern Town](docs/lantern-town.png)** | Shoppers carry groceries home, traders refill the market trays, and the awnings move in the breeze. |
| **[Fernwood Trail](docs/fernwood-trail.png)** | Fish drift under the reflections, casts send ripples across the pond, and firewood keeps the campfire going. |
| **[Bramble Meadow](docs/bramble-meadow.png)** | The creek turns the waterwheel while farmers water and harvest plants on the terraces. |
| **[Snowfall Hollow](docs/snowfall-hollow.png)** | Skaters make laps on the ice, visitors gather around the fire, and fresh snow covers boot prints. |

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

The Rust renderer caches each preset’s backdrop, draws activities and effects into a reusable 640 × 360 frame, and scales it with nearest-neighbor sampling. See the [artwork and navigation notes](assets/README.md) for the artwork source and how scenery is registered with the simulation. The live surface presents frames directly, and a worker thread handles the still wallpaper files.

## License

Winviron is available under the [MIT License](LICENSE).
