# ferrokvm

Rust 2021 desktop viewer and loopback REST API for NanoKVM-USB.
**Normal launch opens a connection chooser.** No device is opened until you choose
it and click Connect. Explicit mock mode never enumerates or opens hardware.
Keep-awake starts disabled.

## Run safely

```sh
cargo run                         # choose USB/serial control and video in the GUI
cargo run -- --backend mock       # generated test-pattern video, no hardware
cargo run -- --backend mock --server-only --port 8081 --jiggler-interval 30
```

The API port defaults to **28080**; `--port` or `FERROKVM_PORT` changes it. The server
always binds `127.0.0.1`; port `0` selects a free port, printed in the startup log.
With `--server-only` the API opens at startup. In the desktop window it stays closed
until you press **Remote control** (see below). `RUST_LOG=ferrokvm=debug` enables
diagnostics. `--help` lists options.

In the connection chooser, click **Refresh devices**, select the **USB/serial
control** port and **video capture** device, then load that video's supported modes
and choose resolution, frame rate, and pixel format before **Connect**. Refresh enumerates
devices; loading modes opens the selected video node to query capabilities (stop
other capture clients first), but does not stream. On Linux this query does not
change the active format; other platforms may negotiate an initial format.
Connect opens the chosen devices. The remote-control port can be set under Advanced
before connecting (use `0` to choose a free port). Discovery and connection failures are
shown in the window. Explicit hardware CLI arguments still bypass the chooser.

Connect stays visible below the scrolling settings, with the exact missing
prerequisite when disabled. Changing FPS preserves a compatible encoding; choosing
a resolution retains valid choices or selects advertised dependent values. A sole
device is selected after Refresh, but mode inspection and connection remain explicit.

### Window and input modes

**Minimal view** shows only video: no app toolbar, status bar,
buttons, padding or decorative border. Use the full UI's **Minimal view** button
or **Ctrl+Alt+M** to switch; the same shortcut restores the full UI.
Native window decorations remain under your desktop/window manager's control.
Floating windows request a video-aspect size; i3 may override it. Both views scale
proportionally and center the image, with letterboxing when the assigned window
has a different aspect ratio. Input coordinates map to the image, not those bars.

**Normal input is the default, with no locking.** Click the video to type; input
is forwarded only while the window is focused and the pointer is over the video.
Move out or switch apps freely. Toolbar interactions remain local.

**Keep keyboard/mouse** is a separate, explicit opt-in. It requests cursor
confinement to the window and retained video keyboard focus, not a global keyboard
grab. **Ctrl+Alt+L** toggles retention in either view, including video-only mode.
Switching views preserves the chosen input mode. OS shortcuts and app switching
remain OS-owned; confinement support depends on the window system.
**Ctrl+Alt+Escape**, focus loss, hiding, or minimizing releases retention. These
shortcuts are handled locally rather than sent to the connected machine.

GUI mouse input uses separate down, held-motion, and up reports for dragging.
Adjacent motion updates are coalesced without reordering button transitions,
wheel events, or keyboard commands. Loss of focus releases held buttons; queue
overflow performs a safety release rather than leaving a button pressed.
Keyboard input still uses discrete press/release pulses, not sustained held keys.
Text assumes the target's **US keyboard layout**; unsupported Unicode is rejected before
sending any part of the request. Special keys and modifier chords use USB HID
usage codes.

Closing the window quits the app and shuts down the API and device services.
Minimizing uses normal window-manager behavior and releases retained input.
Keep-awake remains available in the GUI and API. For background operation without
a window, use `--server-only`. There is no system tray integration.

## Hardware boundary

Capture defaults to **1920x1080 MJPEG**, selecting the highest advertised frame rate at
that exact resolution. The connection screen offers supported resolution/FPS/format
combinations. CLI overrides are `--width`, `--height`, `--fps`, and `--video-format`
(`mjpeg`, `yuyv`, `nv12`, `rgb`, `bgr`, `gray`). For example:

```sh
cargo run -- --backend hardware --allow-hardware --serial-port /dev/ttyUSB0 \
  --camera 2 --width 1920 --height 1080 --fps 30 --video-format mjpeg --port 0
```

The dimensions above must be advertised by your selected device. The native mode
selector currently lists discrete sizes and integer FPS; continuous ranges and
fractional rates are reported as limitations instead of rounded into fake options.
Capture does not choose a smaller size or different FPS/encoding than requested.
The target computer's HDMI output resolution and the USB capture resolution are
separate settings; unsupported 1080p capture returns an error instead of silently
downscaling. The negotiated capture format is logged on connection.

**Video capture has been exercised on the NanoKVM. Keyboard/mouse delivery still
needs end-to-end validation. Do not open the device while another app uses it.**

When it is available, first inspect the candidate devices, then explicitly select
the correct serial port and video index:

```sh
cargo run -- --allow-hardware --list-devices
cargo run -- --backend hardware --allow-hardware --serial-port /dev/ttyUSB0 --camera 0
```

The selections above are examples, not discovered device identities. No device is
auto-selected. USB IDs `1a86:7523` (serial) and `345f:2131` (video) are marked as
reported candidates only; they are not unique or guaranteed identifiers. On Linux,
serial/video access normally requires `dialout`/`video` permissions. macOS camera
permission must be granted; native macOS/Windows builds still need validation.

### Correction to the supplied plan

NanoKVM-USB is **not controlled by direct host-side USB HID transfers**. The official
client sends CH9329-framed commands over a serial device at **57,600 baud**; the
device presents keyboard/mouse HID to the controlled machine. ferrokvm uses
`serialport` for this path, `nusb` for explicit discovery, and `nokhwa` for video.
The original [plan](plan.md) is preserved unchanged.

Source contracts (Sipeed commit `1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc`):

- [Serial setup and writes](https://github.com/sipeed/NanoKVM-USB/blob/1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc/browser/src/libs/device/serial-port.ts)
- [Packet layout and checksum](https://github.com/sipeed/NanoKVM-USB/blob/1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc/browser/src/libs/device/proto.ts)
- [Keyboard and mouse command dispatch](https://github.com/sipeed/NanoKVM-USB/blob/1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc/browser/src/libs/device/index.ts)
- [Mouse coordinate encoding](https://github.com/sipeed/NanoKVM-USB/blob/1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc/browser/src/libs/mouse/index.ts)
- [Reported USB IDs, not an authoritative hardware contract](https://github.com/sipeed/NanoKVM-USB/issues/82)

The official web client's [resolution menu](https://github.com/sipeed/NanoKVM-USB/blob/1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc/browser/src/components/menu/video/resolution.tsx)
offers presets (4K, 1440p, 1080p, 720p, 800x600, 640x480) and custom sizes. Its
[camera code](https://github.com/sipeed/NanoKVM-USB/blob/1d1dd5e9fd24f97e9bf4a4ed6838e04ea4e48ecc/browser/src/libs/media/camera.ts)
reopens the stream with ideal width/height and ideal 60 FPS; those are preferences,
not an enumerated list of supported modes. Ferrokvm instead queries advertised
capture modes and validates the exact selected resolution/FPS/encoding.

## API

In the desktop window, the toolbar's **Remote control** button toggles the API port for
the running session. While it is on, the toolbar shows the base URL. While it is off,
you can edit the port next to the button. An agent can start fetching `/frame` once
the port is open. The API reads captured video and writes only to the KVM device: it
never moves the local desktop mouse or keyboard. Turning the button off, disconnecting
or quitting closes the port. An occupied port shows an error and the session keeps running.

| Endpoint | Request / response |
| --- | --- |
| `GET /api/v1/frame` | Latest JPEG, or 503 before a frame is available |
| `GET /api/v1/status` | Backend, keep-awake state, frame sequence, command/packet counts, last input error |
| `POST /api/v1/mouse` | `{"x":100,"y":200,"mode":"relative","click":"left","wheel":0}` |
| `POST /api/v1/keyboard` | `{"text":"Hello World","modifiers":["Ctrl","Alt"]}` |
| `POST /api/v1/keyboard` | `{"keys":[76],"modifiers":["Ctrl","Alt"]}` for Ctrl+Alt+Delete |
| `POST /api/v1/jiggler` | `{"enabled":true}` |

```sh
curl http://127.0.0.1:28080/api/v1/status
curl -H 'Content-Type: application/json' -d '{"enabled":true}' \
  http://127.0.0.1:28080/api/v1/jiggler
curl http://127.0.0.1:28080/api/v1/frame -o frame.jpg
```

Mouse mode is `relative` or `absolute`; absolute values are **0..4095**, not video
pixels. Relative values are **-32767..32767**, split into signed 8-bit movements.
Clicks are `left`, `right`, or `middle`; wheel range is -127..127. Text is limited
to 1024 bytes. `keys` accepts up to six usages in 4..115; modifiers are `Ctrl`,
`Shift`, `Alt`, `Meta`. Send text or keys, not both.

Input returns 200 after the serialized transport write finishes, **not an
acknowledgment from the controlled OS**. Invalid input returns 400/422, overload
429, and stopped/failed transport 503. Requests are limited to 16 KiB. Input error
stops the controller rather than retrying potentially non-idempotent input.
Shutdown releases keyboard and mouse buttons on a best-effort basis.

Keep-awake waits a full interval after enabling, then sends +1 and -1 horizontal
movement separated by 100 ms as a single serialized batch. A batch already running
finishes when disabled, avoiding an unmatched movement or held key.

### Local security

This is a trusted-local-process API, **not an authenticated multi-user service**.
It rejects `Origin` headers, browser fetch metadata, and non-loopback Host values
to mitigate browser-origin requests and DNS rebinding. It does not enable CORS.
Other local processes/users can still drive it or read captured frames. Do not
reverse-proxy it, expose it on a network, or use it on an untrusted shared host.
Input payloads are not logged.

## Build and test

Building needs libjpeg-turbo's TurboJPEG library (`sudo apt install libturbojpeg0-dev`
on Ubuntu), found through pkg-config.

Ordinary `cargo run` uses optimized application/image-processing code while
retaining debug information. The first build after changing optimization settings
rebuilds dependencies. MJPEG capture reuses the camera's compressed JPEG for the API
instead of decoding then re-encoding it, copies only the JPEG out of the capture
buffer, and decodes pixels (with libjpeg-turbo, straight to RGBA) only while the
viewer window is shown. Raw-format frames encode a JPEG only when the API asks for
one. On this machine a real 1080p desktop frame decodes in about 5.2 ms. Camera
acquisition runs separately from decoding using a single latest-frame slot, so a
slow decoder skips old frames
instead of accumulating video latency. Keep-awake is skipped while a GUI mouse
button is held. Run the processing benchmark with:

```sh
cargo test --all-features benchmark_mjpeg_processing -- --ignored --nocapture
```

```sh
cargo build --locked
cargo test --locked --all-features
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo fmt --all -- --check
bash tests/http_smoke.sh
```

All tests use generated frames, pure packet encoding or in-memory transports.
The HTTP smoke test launches an ephemeral-port mock server and cleans it up.
For a small display-free build without native hardware dependencies:

```sh
cargo build --no-default-features
cargo run --no-default-features -- --backend mock --server-only
```

Default features are `desktop` and `hardware`, independently optional. Linux
builds require a C toolchain, pkg-config, libclang and X11/Wayland development
libraries. Serialport's libudev feature is disabled. Typical Ubuntu prerequisites:

```sh
sudo apt install build-essential pkg-config libclang-dev libx11-dev \
  libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

## Layout and remaining device checks

`protocol` encodes wire packets; `worker` serializes bounded command batches;
`state` holds latest frames and observable control state; `service` owns task
lifetime; `api` serves loopback requests; `desktop` owns viewer interactions;
`hardware` contains permission-gated native adapters.

Before trusting hardware operation, verify actual device identities, serial
delivery, mouse scaling/wheel direction, target keyboard layout, camera format and
unplug/replug behavior. Native camera reads are blocking and some drivers do not
honor cancellation; shutdown waits up to 15 seconds and reports a timeout, then
the runtime gets a two-second shutdown grace. Capture errors stop the service and
clear the last frame. Serial writes have a 500 ms timeout. Cross-platform source
paths exist, but only Linux has been built and tested here.

## Verification snapshot

Verified on Linux on 2026-11-05 without accessing the NanoKVM:

- Unit tests and a service integration test pass with all features enabled.
- Display-free builds/tests, full-feature builds, Clippy with warnings denied, and
  formatting checks pass.
- The live HTTP smoke test covers JPEG output, input requests, keep-awake,
  invalid input, origin/Host rejection, hardware opt-in, and graceful shutdown.
- Native Xephyr checks cover full/video-only rendering, the Minimal view button,
  both directions of Ctrl+Alt+M, normal click-to-type and pointer-exit behavior,
  opt-in cursor confinement and release, keep-awake, and window close. Subsequent
  tray removal is covered by display-free lifecycle tests.
- An `openat` trace of the full-feature mock smoke test contains no camera,
  serial, HID or USB device opens.

Windows/macOS builds remain unverified. Subsequent video-only testing on
2026-11-06 identified an
incomplete initial MJPEG frame followed by nine valid 1360x768 frames. Malformed
frames are discarded without decoder panics; 120 consecutive failures stop capture.
The mock test-pattern viewer is intentional, not a live capture.

On 2026-11-06 the native chooser was exercised on the real device in Xephyr without
a nested window manager: USB `/dev/ttyUSB0`, video index `2`, and 1920x1080 MJPEG
connected at both 50 and 30 FPS. Changing FPS retained MJPEG and kept Connect
enabled. A small relative mouse movement woke the target from its black idle
screen, confirming serial delivery and live 1080p video. No login was attempted.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

NanoKVM-USB protocol behaviour was re-implemented from the public
[sipeed/NanoKVM-USB](https://github.com/sipeed/NanoKVM-USB) sources linked above;
no Sipeed code is included.
