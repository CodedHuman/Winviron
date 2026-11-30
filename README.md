# Winviron

**Cozy procedural pixel art for your Windows desktop.**

Winviron builds small worlds from a seed and turns them into wallpapers. Pick a scene, change the light, and optionally add a pixel clock and date. Everything renders locally in Rust.

![Lantern Town at night, with glowing shop windows and a pixel clock](docs/lantern-town.png)

## Scenes

| Scene | What you’ll find |
| --- | --- |
| **Lantern Town** | A cobbled main street, little cottages, and warm lanterns under a crescent moon. |
| **Fernwood Trail** | A winding trail through layered pines, mossy rocks, and mushrooms. |
| **Bramble Meadow** | A cottage by a wildflower field, with grazing sheep and a breeze. |
| **Snowfall Hollow** | Snow-covered evergreens, warm cabin windows, and falling snow. |

<p>
  <img src="docs/fernwood-trail.png" width="31%" alt="Fernwood Trail in daylight">
  <img src="docs/bramble-meadow.png" width="31%" alt="Bramble Meadow in daylight">
  <img src="docs/snowfall-hollow.png" width="31%" alt="Snowfall Hollow at dusk">
</p>

## Use on Windows

Winviron targets Windows 10 and 11. Download the **winviron-windows-x64** artifact from a successful [Windows build on `dev`](https://github.com/CodedHuman/Winviron/actions/workflows/windows.yml?query=branch%3Adev), extract it, and open `winviron.exe`.

1. Select a scene and set the lighting to **Day**, **Dusk**, **Night**, or **Follow local time**. Enter a seed to revisit a layout or choose **Shuffle seed** for a new one.
2. Turn on the clock, date, or weather as desired, then click **Apply wallpaper**. In Windows **Settings → Personalization → Background**, use **Fill** for the intended crop.
3. With **Keep wallpaper up to date** selected, click **Hide to tray** to keep refreshing after you close the preview. Double-click the tray icon to reopen Winviron. Right-click it and choose **Quit** to stop refreshing. Windows keeps the last applied image.

**Save PNG** exports a full-size still using the same crop as the wallpaper. Your last applied preferences are saved locally. Click **Apply wallpaper** after reopening Winviron to resume updates.

Dynamic wallpaper updates use the Windows picture background. Weather advances once a minute instead of playing continuously. Local lighting uses day from 07:00–17:59, dusk from 05:00–06:59 and 18:00–19:59, and night from 20:00–04:59. Winviron sends the same image to all monitors, cropped for the primary display and sized up to 3840 × 2160. Monitors with different aspect ratios may crop it differently.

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

The renderer draws a 256 × 144 canvas and scales it with nearest-neighbor sampling. Winviron writes compressed PNGs and applies the wallpaper on a worker thread. The tray process uses no graphics loop. It only generates a new wallpaper when an enabled feature or the primary display size changes.

## License

Winviron is available under the [MIT License](LICENSE).
