# Desktop Chooser Design System

## 1. Atmosphere & Identity
Preserve the existing quiet, dark native console. Device access is deliberate:
enumeration, mode inspection and connection are separate, explicit actions.

## 2. Color
All colors come from `theme.rs`: SURFACE for panels, RAISED for controls,
HOVER for hovered controls, ACTIVE for selections, TEXT for primary text,
MUTED for instructions, WARNING for unavailable choices and ERROR for failures.
ACCENT marks console status; BORDER and CANVAS retain their existing uses.

## 3. Typography
Use egui's existing proportional and monospace fonts. HEADING (22), BODY (14)
and SMALL (12) are the existing scale; controls inherit BODY. SETUP_TITLE (32)
adds a restrained setup title, with a small mint monospace ferrokvm wordmark.

## 4. Spacing & Layout
Use UNIT (4), GAP (8), INSET (16), CONTROL_HEIGHT (32), WINDOW and MIN_WINDOW
from `theme.rs`. Adopt the [scroll-body-shell pattern](https://github.com/changeroa/StyleGallery/blob/main/patterns/viewport-shell/scroll-body-shell.md):
the central form owns vertical scrolling; a bottom panel keeps Connect, Demo,
readiness and failures visible at MIN_WINDOW. Center the form and footer within
SETUP_WIDTH (1008). The form has SETUP_TOP (64) headroom on tall windows, GAP on
short ones. At SETUP_COLUMNS (880) available width, Devices and Video mode are
two equal columns separated by SECTION_GAP (24); below this they stack.
Labels precede equally wide selectors within each column. Each section uses a
SURFACE tonal frame over CANVAS with INSET padding, without borders or shadows.
The footer shares the form's alignment, with selected mode summary beside the
actions when wide and below them when narrow. Footer errors have a bounded, scrollable detail
region (two CONTROL_HEIGHT units) so long failures cannot displace the actions.

## 5. Components
Use existing egui Button, ComboBox, Label and Spinner primitives, styled by
`theme::apply`, inside `theme::panel`. Buttons inherit hover, active, focus and
disabled states. ComboBox selections use the existing tonal selection wash.
The Connect primary uses ACCENT fill and CANVAS text; Demo remains secondary.
Section controls use RAISED fill, with section headings above their action rows.
Mode selectors form a resolution / FPS / encoding cascade. A changed parent
preserves valid child choices; otherwise select highest MJPEG FPS (or highest
advertised FPS), then MJPEG or the sole encoding. Ambiguous non-MJPEG encodings
require a choice. Only advertised combinations can enable Connect.
One readiness result supplies both Connect configuration and the blocking reason.
Inspection has idle, loading, ready, empty and error states; notes use disclosure.
Advanced disclosure contains the unchanged API port and automatic-port guidance.
Demo remains independent of available devices and supported modes.

## 6. Motion & Interaction
Retain egui's built-in interactions and loading spinner; add no animation.
Never query devices on startup or selection. Load video modes explicitly opens
the selected device to inspect modes; users must stop other capture clients.
Device changes and refresh invalidate all previous mode results, including
late responses for the same camera. Default only to advertised 1920x1080 MJPEG
at its highest FPS; otherwise require explicit resolution. Never choose a lower
resolution automatically. Sole device entries may be selected after explicit
Refresh; this never starts mode inspection. Connect alone authorizes capture/input.

## 7. Depth & Surface
Retain the existing tonal-shift surfaces and RADIUS (6). No custom shadows,
accent borders, new palette or one-off dimensions.

## 8. Accessibility Constraints & Accepted Debt
Use native egui keyboard/focus behavior and text labels on all actions/selectors.
Show loading and errors in text, not color alone. Do not hide supported choices.
Headless egui input/render tests are the verification surface for this task:
native windows, browser access and hardware access are explicitly prohibited.
Native screen-reader and visual screenshot validation remain unverified.
