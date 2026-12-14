# Sikandar design system

Sikandar's interface follows Apple's approach to interface design and fluid,
physical motion (from the WWDC talks *Designing Fluid Interfaces*, *The Details
of UI Typography* and *Principles of Great Design*), translated for a Rust /
egui desktop app on Windows.

**Every UI change must follow this document.** The tokens live in
[`crates/app/src/theme.rs`](crates/app/src/theme.rs). Use them, and never use
raw numbers or colours in `ui/`. If a value you need is missing, add a token
there, with a doc comment saying what it is for, and record it here.

The through-line: an interface feels alive when motion starts from the current
on-screen value, keeps its velocity, and can be redirected at any instant. It
should feel like an extension of you, not a computer. Every rule below serves
one of four needs: **predictability, understanding, achievement, joy**.

---

## 1. Principles

These are the names we reason with when reviewing a change.

1. **Purpose.** Sikandar does one job: see what is listening and stop it
   safely. Decide what *not* to build. Each feature costs the user time,
   attention and trust.
2. **Agency.** Keep people in control, and make actions forgiving. Confirm only
   destructive, irreversible actions (Stop is a two-press confirm). Don't add
   confirmations elsewhere, because overuse trains people to click through.
3. **Responsibility.** Act in the user's interest. Never kill what would hurt
   them: Docker's engine is refused, and Stop on a container runs
   `docker stop` instead of killing the backend. Say plainly what an action
   will do ("Kill tree?", "Stop container?", "Relaunch as admin").
4. **Familiarity.** Build on what people know. Things that look the same must
   behave the same and live in the same place: the same four row actions in
   the same order (Open, Folder, Copy URL, Stop), Esc always backs out, and
   Ctrl+K always means Stop.
5. **Flexibility.** Support both a compact tray panel for a quick glance and
   full screen for deep work. Light, dark and system appearance. Keyboard
   first, with precise pointer support.
6. **Simplicity, not minimalism.** Show the common path first and put advanced
   things one level deeper (query syntax lives in chips beside the full-screen
   placeholder and in the empty state, not in a toolbar). Every element earns its place. Sometimes
   adding context simplifies, such as "2 of 10 shown".
7. **Craft.** Nothing is random. Every spacing, timing, colour and alignment is
   a token you can defend. Jitter, misalignment or a layout that breaks when
   resized reads as carelessness.
8. **Delight** is the result of getting the other seven right, not decoration.
   The emotion we want is **calm confidence**.

### Tactical rules

- **Feedback comes in four kinds:** status (refresh dot, "Stopping…"),
  completion (green check flash in the footer), warning (armed confirm pill)
  and error (inline red text on the row). Validate inline, next to the thing
  it is about.
- **Wayfinding.** Every view answers four questions: where am I, where can I
  go, what's here, how do I get out. Esc clears the search, then leaves full
  screen, then hides the panel.
- **Grouping and mapping.** A control sits next to what it affects: row
  actions are on the row, and the appearance toggle sits in the footer next
  to the other view setting. If a control needs a label to explain it, the
  mapping is weak.
- **Specific labels beat generic ones:** "Copy URL", not "Copy"; "Stop
  container?", not "Are you sure?".

---

## 2. Response: kill latency

- **Respond on pointer-down, not on release.** `widgets::press()` snaps to 1
  the moment the button is pressed, then springs back. Every pressable
  element uses it.
- **No artificial waits.** Typing filters on the same frame, and nothing on
  the input path is debounced. Scans run on the worker thread, never on the
  UI thread.
- **Feedback is continuous during an interaction,** not only at its end.
  Hover fills, revealed actions and the selection pill follow the pointer and
  keyboard every frame.

## 3. Interruptibility and springs

The most important rule: **every animation can be redirected at any moment,
and input is never locked out during a transition.**

- Animate with `motion::animate` / `View::spring` (see
  [`crates/app/src/motion.rs`](crates/app/src/motion.rs)). A spring keeps its
  current value and velocity when its target changes, so moving the selection
  mid-glide re-targets smoothly with no jump and no "brick wall".
- **Never** start an animation from the target value. Always start from the
  live, on-screen value. That is what the stored spring state is for.
- Animate independent axes with independent springs. The selection pill
  springs its top and bottom edges separately.
- Fixed-duration easing (`ease_out`) is allowed only for one-way exits that
  nobody can grab, such as a killed row fading and collapsing.

### Spring parameters

We think in Apple's two designer-friendly parameters, not
mass/stiffness/damping:

- **Response:** roughly how many seconds the spring takes to reach its target.
  Lower is snappier. It is **not** a duration.
- **Damping ratio:** `1.0` is critically damped (no overshoot). Below 1 it
  bounces.

Internally, stiffness is `(2π / response)²` and friction is
`4π · damping / response`, with sub-steps of at most 1/240 s.

**Default: critically damped (`1.0`) everywhere.** Bounce (`~0.8`) is allowed
only when the user's own gesture carried momentum (a flick or a throw).
Nothing in Sikandar is flicked today, so nothing bounces.

| Token (`theme::motion`) | Response | Used for |
| --- | --- | --- |
| `SELECT` | 0.30 s | Selection pill gliding between rows |
| `SWITCH` | 0.24 s | Switch knob |
| `APPEAR` | 0.22 s | Panel content appearing on show, expand or collapse |
| `HOVER` | 0.16 s | Hover fills, revealed row actions, press release, confirm pill |
| `PULSE` | 0.40 s | Refresh indicator pulse |
| `FADE` | 0.15 s (fixed) | Killed row fading out |
| `COLLAPSE` | 0.12 s (fixed) | Killed row collapsing after the fade |
| `CONFIRM_SECS` | 3 s | How long an armed Stop stays armed |

When a gesture needs one: hand the release velocity to the spring, project
the landing point with `current + (v/1000)·d/(1−d)` where `d ≈ 0.998`, and
rubber-band at edges with `(x·dim·0.55)/(dim + 0.55·|x|)` instead of a hard
stop.

## 4. Spatial consistency

- **Enter and exit along the same path.** Row actions slide in from the
  trailing edge and leave the same way. The confirm pill grows from the
  trailing edge where the Stop button was.
- **Anchor things to their source.** A popover or menu originates from the
  control that opened it.
- **Hint in the direction of the outcome.** In-between frames point at the
  end state.

## 5. Materials and depth

- The window is a translucent **material** (DWM Acrylic for the compact
  panel, Mica for full screen) with a tint (`palette.window`). Content
  scrolls underneath the search bar and footer. There are no opaque bars.
- **Don't stack a light translucent surface on another one.** Cards and pills
  use the low-alpha `fill`, `hover` and `selected` tokens on top of a single
  material.
- **Scroll edges, not hard dividers.** The hairline under the search bar and
  above the footer fades in only while content is actually scrolled under it
  (`ScrollEdges`).
- **Vibrancy:** text on the material uses the `text`, `secondary` and
  `tertiary` tokens (alpha-tinted, so they adapt to the background), never
  flat grey. Colour goes on solid fills (the accent button, the danger pill).
- With no material available (older Windows), `Palette::new(.., false)` makes
  the tint opaque. Legibility always wins over the effect.

## 6. Colour

One accent, used sparingly: the caret, the switch track, the primary
button and the refresh pulse. Danger red appears only on destructive
confirmation and errors.

| Token | Dark | Light |
| --- | --- | --- |
| `window` | `#1C1C1E` @ 0xB8 | `#F5F5F7` @ 0xE6 |
| `popup` | `#2C2C2E` | `#FFFFFF` |
| `hover` | white @ 0x0F | black @ 0x0A |
| `selected` | white @ 0x1C | black @ 0x14 |
| `fill` | white @ 0x14 | black @ 0x0D |
| `separator` | white @ 0x17 | black @ 0x14 |
| `frame` (window border) | `#3A3A3C` | `#D1D1D6` |
| `text` | `#F5F5F7` | `#1D1D1F` |
| `secondary` | `#EBEBF5` @ 0x9E | `#3C3C43` @ 0xA6 |
| `tertiary` | `#EBEBF5` @ 0x5C | `#3C3C43` @ 0x66 |
| `accent` | `#E8912D` | `#E8912D` |
| `danger` | `#FF453A` | `#FF3B30` |
| `on_accent` / `on_danger` | `#1C1C1E` / white | `#1D1D1F` / white |

The appearance setting has three values: System (the default), Light and
Dark. Users switch it from the footer button or the tray *Appearance*
submenu, and it is saved in `HKCU\Software\Sikandar\Appearance`. Every colour
must come from the `Palette`, so both themes work without special cases.

## 7. Typography

The system font comes first: **Segoe UI Variable** for all UI text and
numbers, and **Cascadia Mono** only for command lines and IDs. Glyphs are
Phosphor Regular.

- **Tracking depends on size and is never one fixed value.** `theme::tracking(size)`
  gives −0.02·size at 24 and up, −0.01·size at 16 and up, 0 for body text, and
  +0.012·size at 12 and below. Text helpers in `widgets.rs` apply it; don't
  set `extra_letter_spacing` by hand.
- **Build hierarchy from weight, size and colour together,** not size alone.
  Emphasise with semibold, and step down through `text`, `secondary` and
  `tertiary`.
- Display text uses the optical-size axis (opsz 32, weight 600).

| Token (`theme::type_size`) | Size | Use |
| --- | --- | --- |
| `DISPLAY` | 30 | Port heading in the detail pane |
| `SEARCH` | 19 | Search field |
| `TITLE` | 17 | Empty-state titles |
| `PRIMARY` | 15 | Row titles, values, ports |
| `SECONDARY` | 13 | Subtitles, labels |
| `SMALL` | 12 | Column headers, section titles, key caps |

## 8. Layout and sizing

| Token (`theme::metrics`) | Value | Use |
| --- | --- | --- |
| `SEARCH_HEIGHT` | 58 | Search bar |
| `FOOTER_HEIGHT` | 40 | Footer |
| `ROW_HEIGHT` | 56 | Compact list row |
| `TABLE_ROW_HEIGHT` | 46 | Full-screen table row |
| `TABLE_HEADER` | 34 | Table header |
| `PAD_X` | 16 | Horizontal content padding |
| `INSET` | 8 | Inset of pills and cards from the edge |
| `RADIUS` | 10 | Corner radius of rows, cards and buttons |
| `TILE` / `TILE_SMALL` | 36 / 28 | Kind icon tiles |
| `ICON_BUTTON` | 30 | Circular icon buttons |
| `WINDOW_BUTTON_GAP` | 8 | Gap between minimise, full screen and close |
| `CHIP` / `CHIP_PAD` / `CHIP_GAP` | 24 / 8 / 6 | Search syntax chips: height, label padding, gap |
| `DETAIL_WIDTH` | 380 | Full-screen detail pane |
| `WINDOW_SIZE` / `MIN_SIZE` | 600×720 / 460×360 | Compact panel |

Alignment: text inside rows lines up on `CONTENT_INSET`, and numbers are
right-aligned in their column. In full screen, columns drop in a fixed order
as the window narrows (CPU, Memory, Address, Process, PID, Kind), so the name
always keeps at least 200 px.

## 9. Components

- **Rows:** a tile, a semibold title (container, else project, else kind, else
  executable), and a subtitle that never repeats the title. Actions reveal on
  hover or selection; the port and uptime sit on the trailing edge.
- **Selection:** a single rounded pill that glides between rows on springs.
  It is never redrawn per row.
- **Buttons:** prominent (accent fill) for the main action, tonal for the
  rest, danger only for an armed destructive action, and disabled while work
  is pending.
- **Switch:** an accent track and a white knob with a soft shadow, sprung.
- **Search field:** the placeholder uses the same font, size and line as typed
  text. Syntax examples are chips after it, never part of the placeholder;
  only the ones that fit are shown, and they go away on the first character.
- **Window controls:** minimise, full screen and close sit at the trailing edge
  of the search bar, in the order Windows uses. Close hides to the tray and its
  tooltip says so. The bar's empty space is the title bar: drag to move,
  double-click for full screen.
- **Tray popup or window:** next to the tray the panel is a popup, above other
  windows and gone when it loses focus. Launched from outside the tray, such as
  from a shortcut, it opens centred as an ordinary window; dragged away from the
  tray, it becomes one. Either lasts until it is closed.
- **Empty states:** a 40 px glyph, a title, one line of body text, and one way
  forward (try again, key caps, or syntax chips).
- **Cards (detail pane):** an uppercase `SMALL` section title, then label and
  value rows split by separator hairlines.

## 10. Accessibility and reduced motion

- When Windows "Animation effects" is off (`SPI_GETCLIENTAREAANIMATION`),
  springs snap straight to their target. Opacity and colour changes that aid
  understanding stay; movement goes.
- No slow looping oscillations, and no full-window movement. Theme changes
  repaint once, with no flash.
- Every action has a keyboard path and a tooltip that names its shortcut.
- Text contrast: `text` and `secondary` must stay legible on both materials.
  Check both themes over a busy background before merging.

## 11. Process and review checklist

Build the interaction and the visuals together, because motion is not a
layer added afterwards. Before merging a UI change:

- [ ] All values come from `theme.rs` tokens, with no stray numbers or colours.
- [ ] It works in Light, Dark and System, over both a light and a dark desktop.
- [ ] Pressing gives feedback on pointer-down.
- [ ] Every animation is a spring, or a one-way exit, and can be interrupted.
- [ ] Nothing bounces unless a gesture threw it.
- [ ] It works with Animation effects off.
- [ ] Compact and full screen both look right at 100 % and 200 % scaling.
- [ ] Destructive actions say exactly what they will do and need two presses.
- [ ] Screenshot it, and review motion slowly with fresh eyes.
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`
      and `cargo test --workspace` pass.
