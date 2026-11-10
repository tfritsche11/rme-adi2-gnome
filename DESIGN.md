# RME ADI-2 DAC FS — GNOME Shell Extension Popup UI Design

## 1. Overview

The extension contributes a panel indicator to the GNOME top panel. The indicator displays an audio-related symbolic icon. When clicked, it opens a compact popup menu positioned below the panel, similar in footprint to the built-in volume menu. The popup provides quick access to the most frequently changed RME ADI-2 DAC FS controls: master volume, output source, balance, bass/treble EQ, and loudness.

The design prioritizes:

- **Compactness**: fits comfortably on a 1366×768 laptop screen.
- **GNOME-native feel**: uses Adwaita-like spacing, symbolic icons, and standard `St` / `PopupMenu` widgets.
- **Progressive disclosure**: advanced controls (bass/treble gains) appear only when the feature is enabled.
- **Accessibility**: keyboard navigable, with clear labels and `aria-label` equivalents via Clutter accessible metadata.

---

## 2. Panel Indicator

- **Widget**: `PanelMenu.Button` (or `PanelMenu.ButtonBox`)
- **Icon**: `audio-speakers-symbolic` from the GNOME icon theme
- **Accessible name**: "RME ADI-2 DAC FS"
- **Tooltip / panel label** (optional): device nickname, e.g. "ADI-2 DAC"
- **Behavior**:
  - Left click toggles the popup.
  - The icon changes subtly when the device is muted or disconnected, if that state becomes available.

---

## 3. Popup Layout

The popup is a single `PopupMenu.PopupMenu` attached to the panel indicator. It is organized into logical sections separated by `PopupMenu.PopupSeparatorMenuItem`.

### Section order

1. **Header / Device title**  
   A non-interactive label showing the device name.
2. **Volume**  
   Mute button + horizontal dB slider + numeric dB readout.
3. **Output Source**  
   Segmented button group (preferred) or compact dropdown.
4. **Balance**  
   "L" label + horizontal slider + "R" label.
5. **Bass / Treble**  
   Toggle switch; when enabled, two additional slider rows slide in below it.
6. **Loudness**  
   Toggle switch.

### Visual structure

```text
┌─────────────────────────────────────┐
│  🎧  RME ADI-2 DAC FS               │  ← Header label
├─────────────────────────────────────┤
│  🔇  ───────────────●────   -12.5 dB│  ← Mute + Volume slider + value
├─────────────────────────────────────┤
│  Output  [Auto] [SPDIF] [Opt] [USB] │  ← Output source segmented buttons
│          [Rec coax] [Rec opt]       │
├─────────────────────────────────────┤
│  L   ───────────●───────   R        │  ← Balance slider
├─────────────────────────────────────┤
│  Bass/Treble        [━━━━━●━━━━]    │  ← Toggle switch
│  Bass Gain          ──────●───  +3 dB│  ← shown when enabled
│  Treble Gain        ───●──────  -2 dB│  ← shown when enabled
├─────────────────────────────────────┤
│  Loudness           [━━━━●━━━━━]    │  ← Toggle switch
└─────────────────────────────────────┘
```

*(Icon glyphs are illustrative; the real UI uses GNOME symbolic icons.)*

---

## 4. Widget Mapping

| Control | GNOME St / PopupMenu widget | Notes |
|---|---|---|
| **Panel indicator icon** | `St.Icon` with `icon_name: 'audio-speakers-symbolic'` inside a `PanelMenu.Button` | Symbolic, automatically themed. |
| **Popup shell** | `PopupMenu.PopupMenu` | Attached to the indicator. |
| **Header label** | `PopupMenu.PopupMenuItem` with `reactive: false`, containing a `St.Label` | Or a plain `St.Label` inside a custom menu section. |
| **Horizontal separator** | `PopupMenu.PopupSeparatorMenuItem` | Between sections. |
| **Volume row** | Custom `St.BoxLayout` inside `PopupMenu.PopupMenuItem` (reactive disabled) | Holds icon, slider, and value label. |
| **Mute button** | `St.Button` with `St.Icon` (`audio-volume-muted-symbolic` / `audio-volume-high-symbolic`) | Toggles mute; updates icon. |
| **Volume slider** | `PopupMenu.PopupSliderMenuItem` or `St.Slider` wrapped in a menu item | Range mapped internally from -114.5 to +6 dB. |
| **Volume value label** | `St.Label` | Shows e.g. "-45.0 dB"; monospace numeric tabular nums preferred. |
| **Output source selector** | Group of `St.Button` widgets inside a `St.BoxLayout` (segmented) | Each button is a `St.Button` with `toggle_mode: true`, grouped so only one is active. |
| **Balance row** | `St.BoxLayout` inside a `PopupMenu.PopupMenuItem` | Contains "L" `St.Label`, `PopupMenu.PopupSliderMenuItem`/`St.Slider`, and "R" `St.Label`. |
| **Bass/Treble toggle** | `PopupMenu.PopupSwitchMenuItem` | Text label "Bass/Treble". |
| **Bass Gain row** | `St.BoxLayout` inside `PopupMenu.PopupMenuItem` | Label + `St.Slider` + value label. Shown only when switch is ON. |
| **Treble Gain row** | Same as Bass Gain row | Shown only when switch is ON. |
| **Loudness toggle** | `PopupMenu.PopupSwitchMenuItem` | Text label "Loudness". |

### Why these widgets?

- `PopupMenu.PopupSliderMenuItem` is the closest GNOME provides to a native menu slider and handles keyboard left/right out of the box.
- `PopupMenu.PopupSwitchMenuItem` is the canonical on/off control in GNOME popup menus.
- `St.Button` in segmented/dropdown form avoids a heavyweight GTK dropdown inside a Shell popup, keeping the menu compact and keyboard friendly.

---

## 5. Dimensions, Padding & Typography

### Popup

- **Width**: fixed at **320 px** on all displays.
- **Max-height**: **520 px** (scrolls with `St.ScrollView` if exceeded; unlikely for this control set).
- **Border radius**: inherited from GNOME Shell theme (do not hard-code; rely on Adwaita `-shell-popup-menu` style).
- **Padding inside popup**: **12 px** top/bottom, **0 px** left/right (menu items supply their own padding).

### Menu items / rows

- **Row height**: **32 px** minimum for touch and keyboard comfort.
- **Horizontal padding inside each row**: **16 px** left/right.
- **Spacing between icon and slider**: **12 px**.
- **Spacing between slider and value label**: **12 px**.
- **Section vertical gap** (after separator): **4 px**.

### Sliders

- **Height**: **18 px** track, **20 px** draggable area.
- **Length**: fill remaining width of the popup minus icons/labels/padding.
- **Step**: fine-grained continuous; keys move in reasonable increments (see §7).

### Labels

- **Header / section labels**: `font-size: 1.0em`, `font-weight: 600` (slightly heavier).
- **Control labels**: `font-size: 0.95em`, normal weight.
- **Value labels**: `font-size: 0.9em`, `font-family: monospace` (for dB values), neutral color.
- **L / R labels**: `font-size: 0.85em`, `font-weight: 600`, `min-width: 18 px`, centered.

### Segmented output source buttons

- **Button height**: **28 px**.
- **Horizontal padding inside button**: **10 px**.
- **Spacing between buttons**: **4 px**.
- **Font size**: `0.85em`.
- Layout wraps to two rows on the 320 px width:
  - Row 1: Auto | SPDIF coax | Optical | USB
  - Row 2: USB (Rec coax) | USB (Rec opt.)

### Icons

- **Symbolic icon size**: **16 px**.
- Used icons:
  - Panel: `audio-speakers-symbolic`
  - Mute state: `audio-volume-muted-symbolic`
  - Unmuted: `audio-volume-high-symbolic`

---

## 6. Control Details

### 6.1 Volume

- **Range**: -114.5 dB to +6.0 dB.
- **Default**: 0.0 dB or last saved value.
- **Display format**: one decimal place, e.g. "-45.0 dB".
- **Mute**: clicking the mute button sets volume to the minimum represented value (-114.5 dB, or a separate mute state if the device supports it) and updates the icon.
- **Keyboard**: Left/Right arrow nudges by **0.5 dB**; Page Up/Page Down by **5 dB**; Home/End to min/max.

### 6.2 Output Source

Options presented as segmented/toggle buttons, only one active at a time:

1. Auto
2. SPDIF coax
3. Optical
4. USB
5. USB (Rec coax)
6. USB (Rec opt.)

- **Selection visual**: active button uses the GNOME Shell "selected" background color.
- **Keyboard**: arrow keys move focus between segments; Space/Enter selects.

### 6.3 Balance

- **Range**: -1.0 (full Left) to +1.0 (full Right), centered at 0.
- **Display**: slider knob is visually centered at 0; numeric value shown only optionally to keep the row compact.
- **Labels**: "L" on the left, "R" on the right of the slider.
- **Keyboard**: Left/Right arrow nudges by **0.05**; Home/End to extremes.

### 6.4 Bass / Treble

- **Master toggle**: `PopupMenu.PopupSwitchMenuItem` labelled "Bass/Treble".
- When **OFF**: bass and treble gain rows are hidden; device bass/treble processing is bypassed.
- When **ON**: two rows appear immediately below the toggle with a small left indent (**16 px**) to indicate grouping.
- **Bass Gain** and **Treble Gain**:
  - Range: -12 dB to +12 dB.
  - Display: integer or one decimal place, e.g. "+3 dB" / "-2 dB".
  - Centered at 0 dB.
  - Keyboard: arrow keys by **0.5 dB**.

### 6.5 Loudness

- Single `PopupMenu.PopupSwitchMenuItem` labelled "Loudness".
- Independent of Bass/Treble.

---

## 7. Keyboard Navigation & Accessibility

### Focus order

Follows visual order top-to-bottom:

1. Header (non-focusable)
2. Mute button
3. Volume slider
4. Output source button group
5. Balance slider
6. Bass/Treble toggle
7. Bass Gain slider (when visible)
8. Treble Gain slider (when visible)
9. Loudness toggle

### Key bindings

- **Tab / Shift+Tab**: move focus to next/previous focusable widget.
- **Arrow keys**: adjust focused slider or move within segmented button group.
- **Space / Enter**: activate focused button or toggle switch.
- **Esc**: close the popup.

### Accessible labels

All interactive widgets set `accessible-name` (via Clutter `AtkObject` / `St.Widget` accessibility support):

- Mute button: "Mute" / "Unmute" depending on state.
- Volume slider: "Volume, -45.0 decibels".
- Output source buttons: "Output source, Auto" etc.
- Balance slider: "Balance, centered" / "Balance, 0.4 right".
- Bass/Treble toggle: "Bass and treble, on" / "off".
- Bass/Treble sliders: "Bass gain, plus 3 decibels"; "Treble gain, minus 2 decibels".
- Loudness toggle: "Loudness, on" / "off".

### Visual focus

- Use the GNOME Shell default focus ring (`-st-focus-outline`) or `St.Widget` `:focus` pseudo-class.
- Ensure focus indicator has at least **3:1** contrast against adjacent background.

### Motion & reduced motion

- Respect `St.Settings.unscaled_font` / GNOME accessibility settings where possible.
- When Bass/Treble rows expand/collapse, animate height with a short duration (**150 ms**) and respect the system reduced-motion preference by disabling the animation if requested.

---

## 8. Text Mockup

```text
┌──────────────────────────────────────┐
│                                      │
│   RME ADI-2 DAC FS                   │
│                                      │
├──────────────────────────────────────┤
│  ┌──┐  ════════════════●════  -12.5 │
│  │🔇│  ─────────────────────   dB   │
│  └──┘                              │
├──────────────────────────────────────┤
│  Output                              │
│  ┌────┐┌────────┐┌──────┐┌────┐    │
│  │Auto││SPDIF   ││Optical││USB │    │
│  │    ││coax    ││      ││    │    │
│  └────┘└────────┘└──────┘└────┘    │
│  ┌───────────┐┌────────────┐        │
│  │USB (Rec   ││USB (Rec    │        │
│  │ coax)     ││ opt.)      │        │
│  └───────────┘└────────────┘        │
├──────────────────────────────────────┤
│  L  ═══════════════●═══════  R      │
│     ─────────────────────            │
├──────────────────────────────────────┤
│  Bass/Treble                [●━━━━━] │
│    Bass Gain    ════════════●══  +3  │
│    Treble Gain  ═══════●═══════  -2  │
├──────────────────────────────────────┤
│  Loudness                   [━━━━━●] │
│                                      │
└──────────────────────────────────────┘
```

*(Width ≈ 320 px; `●` marks the slider thumb; `[━━━━━●━━━━]` denotes an ON switch, `[━━━━●━━━━━]` an OFF switch.)*

---

## 9. Theming Notes

- Do not hard-code colors. Rely on the GNOME Shell theme classes and `-st-*` variables.
- The popup should look native under both light and dark Adwaita variants.
- Symbolic icons are recolored automatically by the shell theme.
- Avoid custom shadows or borders; let `PopupMenu.PopupMenu` provide the container styling.

---

## 10. Future Considerations (out of scope for this document)

- Preset quick-select (e.g., "Reference", "Bass boost").
- Peak-meter / level visualization (would require a custom `St.DrawingArea`).
- Device disconnect state with reconnect hint.
