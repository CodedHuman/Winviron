# Winviron

**Cozy procedural pixel art for your Windows desktop.**

Winviron runs four small worlds behind your desktop icons. Terrain, raised scenery, residents, and usable objects are drawn in layers. Residents open doors, move supplies, and change their plans when the weather turns. Each visited scene keeps its own simulation state during the session.

![Residents tend lamps and carry lanterns at the Fernwood campsite](docs/lantern-watch.webp)

*Fernwood Trail after dark. A resident lights the lamps and someone brings wood to the fire. Recorded from Winviron at 3.4× speed.*

<p align="center">
  <img src="docs/market-rain.webp" width="640" alt="A shower crosses Lantern Town. Shoppers open umbrellas, the striped market blind comes down, and the stall reopens after the rain.">
  <br>
  <em>Lantern Town through a passing shower. Recorded from the renderer, cropped and played at 8× speed.</em>
</p>

## Scenes

| Scene | What you’ll find |
| --- | --- |
| **[Lantern Town](docs/lantern-town.png)** | Shoppers take groceries home. When heavy rain rolls in, a resident pulls the striped blind down over the produce. Trading resumes once someone opens the stall. |
| **[Fernwood Trail](docs/fernwood-trail.png)** | Fish swim toward the bobber. A successful angler carries the catch to camp. Rain can put the fire out, leaving dinner on the spit until someone brings wood. |
| **[Bramble Meadow](docs/bramble-meadow.png)** | Rain fills a barrel and soaks the terraces. Farmers draw water when the soil dries, deliver produce to the farmhouse, and sow depleted beds. Crops grow while the soil is damp. |
| **[Snowfall Hollow](docs/snowfall-hollow.png)** | Skaters leave tracks that disappear under fresh snow. A squall sends residents indoors and builds a drift on the ramp that someone can shovel clear. |

| Water in Fernwood Trail | Evening in Lantern Town |
| --- | --- |
| ![Water flows over the falls and ripples across the pond](docs/living-scenes.webp) | ![Sunlight fades and lamps come on beside the river](docs/evening.webp) |
| A real-time crop of the pond. | Local lighting from 17:15 to 20:45, accelerated. |

<p>
  <img src="docs/fernwood-trail.png" width="31%" alt="Fernwood Trail in daylight">
  <img src="docs/bramble-meadow.png" width="31%" alt="Bramble Meadow in daylight">
  <img src="docs/snowfall-hollow.png" width="31%" alt="Snowfall Hollow at dusk">
</p>

## Use on Windows

Winviron targets Windows 10 and 11. Download the **winviron-windows-x64** artifact from a successful [Windows build on `dev`](https://github.com/CodedHuman/Winviron/actions/workflows/windows.yml?query=branch%3Adev), extract it, and open `winviron.exe`.

The preview keeps its 16:9 composition as you resize the window. In tall windows the Wallpaper panel moves below the scene strip.

Click a path lantern in the preview to ask a resident to light or extinguish it. They do the job when they are free and the weather allows it. Switch to **Night** to see the light spread across the path and cast shadows. **Apply wallpaper** carries the preview's current world state to the desktop.

1. Pick a preset from the **Scenes** strip below the preview. In the **Wallpaper** panel, use **Lighting** to preview **Local**, **Day**, **Dusk**, or **Night**. The **Weather** and **Clock** switches update the preview.
2. Turn on **Live wallpaper** and click **Apply wallpaper**.
3. Click **Hide to tray** to keep the wallpaper running. Double-click the tray icon to reopen Winviron, or right-click it and choose **Quit** to return to the last applied still.

**Weather** runs locally. With it enabled from launch, the first shower starts about 20–45 seconds in. Snowfall Hollow gets flurries and heavier squalls instead. Watch the paths after a shower ends. Puddles linger and shrink as the ground dries. Switch Weather off for clear skies.

The animated preview and wallpaper target 30 frames per second. The live wallpaper plays behind the desktop icons on the primary monitor on compatible Windows Explorer desktops. It pauses when a maximized or fullscreen foreground window covers that monitor. Secondary monitors use the still image. Winviron submits frames through DirectComposition, with a layered-window presenter as a fallback. The status shows when Windows starts accepting changing frames or when a fullscreen app pauses them. If presentation fails, Winviron reports the error and keeps the still wallpaper.

**Refresh still** keeps a picture background updated when the clock, lighting, or weather changes. Use **Fill** in Windows **Settings → Personalization → Background** for the intended crop. **Save PNG** exports a still at the primary display’s aspect ratio, up to 3840 × 2160. Winviron remembers your last applied settings. The simulation starts fresh when you relaunch the app. Click **Apply wallpaper** after reopening to resume.

**Local** lighting follows your clock. Dawn blends into daylight from 04:30 to 07:30. Evening fades into night from 17:30 to 20:30. These times are fixed year-round. **Day**, **Dusk**, and **Night** hold the time of day steady. Moving patches of light, flowing water, and firelight continue even with Weather off.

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

The simulation advances eight times per second and interpolates movement between ticks. The Rust renderer caches each preset’s backdrop, draws activities and effects into a reusable 640 × 360 frame, and scales it with nearest-neighbor sampling. See the [artwork and navigation notes](assets/README.md) for the artwork source and how scenery is registered with the simulation. The live surface presents frames directly, and a worker thread handles the still wallpaper files.

## License

Winviron is available under the [MIT License](LICENSE).
