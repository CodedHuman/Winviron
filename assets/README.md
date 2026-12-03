# Scenery artwork

Each 640 × 360 PNG was made as an original whole-scene background using built-in image generation, then resized and converted to a 192-color palette without dithering. Residents, paths, activity selection, weather, water effects, and time-of-day lighting are implemented in Rust. The artwork depicts no residents or animals. No artwork from another game was included.

The hand-authored coordinates in [layouts.rs](../src/art/layouts.rs) define walkable surfaces, solid footprints, and the foreground silhouettes that cover actors at ground level. Bridge and dock railings use sloped depth so their projected height follows the artwork. [surfaces.rs](../src/art/surfaces.rs) places moving fabric, market stock, water, the mill wheel, crop patches, and tracks in the same coordinate system.

[life.rs](../src/art/life.rs) advances the world at eight ticks per second. Residents reserve destinations, move along clear routes, and carry items between jobs. The same state drives what appears on the stall, the cooking spit, the farm terraces, and the ice. Applying the wallpaper copies the simulation so each display surface can render its own crop.

[weather.rs](../src/art/weather.rs) supplies the same conditions to the simulation and renderer. Each 165-second interval has a locally determined onset, duration and intensity. The ground mask combines walkable terrain with the underlying palette. Shallow basins collect water, catch raindrops, and react to footsteps. In the winter scene, snowfall changes travel speed on the ramp and how quickly tracks disappear.

[water.rs](../src/art/water.rs) caches surface pixels and wave directions for each scene. The current displaces the underlying colors, breaks up bank reflections, and sends expanding ripples out from waterfall landings. Sampling stays inside the water mask. Snowfall Hollow keeps its frozen surface.

[lighting.rs](../src/art/lighting.rs) shades the assembled scene, including residents and moving water, with a drifting light field. Local time blends the sky colors minute by minute. Nearby lights steer resident shadows. Windows, lamps, and fires add warm light after the sky pass. The original artwork still contains painted shadows and highlights, so large scenery shadows retain their original shapes.

The landscape and interaction sites are fixed. To add a usable object, register its approach point and facing direction, give residents a reason to visit, and draw its changing state. Simulation history lives in memory. Switching scenes or seeking far ahead reconstructs recent activity with a bounded warm-up.

When revising the art, review the walkable surface, the footprint of each obstacle, and the projected silhouette separately at 640 × 360. The tests check reachable destinations, resident spacing, known obstacle footprints and foreground edges, and changes to scene state.

## Generation prompts

The four backgrounds shared this brief.

> Use case: stylized-concept. Create a full finished original pixel-art background for an animated Windows wallpaper, 16:9 horizontal, edge to edge, no text, no UI, no borders, no visible characters or animals. Designed as a cohesive landscape, seen from a high orthographic overhead game camera looking 72 degrees downward, no horizon, sky, perspective vanishing point, or isometric 45-degree diamond grid. Show the tops of trees and roofs and short side surfaces. A clear path system is important: give adults space to walk, keep visibly traversable lanes generous with empty ground around doors, and allow a few destination bays. No props obscure the walkways. Strong natural pixel-art craftsmanship, with deliberately grouped visible square pixels, readable clustered colour ramps, shaped tree branches, rocky soil transitions from one material to another, natural warm filtered daylight and blue-green shadows in a consistent light direction from upper-left. Use texture only to describe real forms. Ground dips, roots and retaining ledges join together. Trees in groves merge at edges and their shadow travels over everything beneath. Moderate visual detail, the size of readable pixel clusters should resemble an enlarged 640-by-360 game background, rich and human-authored feeling, no vector look, no noisy dithering, no soft blur, no thin repetitive grid, no heavy black outlines, no faux screenshot. Design original, do not copy any existing game or art.

### Lantern Town

> Lantern Town, an intimate riverside village built to fit a stream flowing diagonally across the LEFT third from top-left to bottom-center; include one small traversable arched bridge continuing into a natural broad lane that winds through the right two thirds. The village clusters on river terraces, with two or three old varied plaster-and-timber cottages tucked into one connected upper bank, shutters and steps leading into the lane. A small cloth-awning market and walled kitchen garden connect to a broad clear fork on the lower right. Mellow honey sunlight, rust, moss and slate. Let the scene extend outside the frame. The two sides of the river should be connected by the bridge and ramps, not a uniform ground plane.

### Fernwood Trail

> Fernwood Trail, a layered mossy woodland ravine. A connected substantial woodland trail enters near the left bottom, passes a small clearing and simple canvas campsite, then winds northward along the LEFT shore of an irregular stream-fed pool occupying the right half of the frame. The pool spills from a small rock lip at its upper edge and curves behind trees toward the right. Include one small accessible fishing platform joined to the trail, large rough outcrops half-buried in the banks, lush foliage masses with deep broken shadows, and scattered golden sunlight dapple breaking through. This is a place deep in woodland, no wide vacant uniform lawns, continuous natural sandy trail with bypass room.

### Bramble Meadow

> Bramble Meadow, a shaded working orchard and valley farm. Rolling uneven slopes with small groups of fruit trees, two different-sized patches of planted crops growing in dark curved ground furrows, a modest timber farmhouse and small attached stone mill, a little creek through the lower LEFT corner, and winding grassy tracks across the center that connect the cultivated terraces, farm door, and an orchard clearing. Keep the paths open with room to walk behind plants. Allow the plants and fruit clusters to give shape without repeating identical rectangular plots. Late afternoon sun gives individual boughs soft light, green gold hills and cool deep shadow. No animals or people.

### Snowfall Hollow

> Snowfall Hollow, a compact alpine settlement gathered around a frozen skating pond in the RIGHT half. A continuous irregular packed-snow trail curves from the lower left past a small accessible common clearing and around the near edge of the pond, with one branch reaching the upper-left low timber lodge. The shore has one gentle ramp onto the ice; pond surface is blue with fine natural ice texture, open enough for skating. Another cabin can be tucked against the upper-right trees, away from the pond. Pines cluster on the steep sides of the scene, intricately layered with snow on distinct boughs and exposed brown trunks rooted in banks. A simple empty stone fire ring at the clear left-center gathering place. Warm muted light coming through gaps between pines, cool blue shadows on the hills, warm visible windows. Snow is pale luminous cream under slanting low winter daylight, no dark nighttime filter, no falling flakes baked into the art.
