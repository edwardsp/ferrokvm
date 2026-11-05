# ferrokvm

Rust 2021 desktop viewer, tray controller and loopback REST API for NanoKVM-USB.
**Mock mode is the default. No USB enumeration, serial port opening or camera access
occurs in mock mode.** Keep-awake starts disabled.

## Run safely

```sh
cargo run                         # desktop + tray + API, generated test-pattern video
cargo run -- --headless           # initially hidden, tray + API; needs a desktop session
cargo run -- --server-only        # API only, no display or tray required
cargo run -- --server-only --port 8081 --jiggler-interval 30
```

`FERROKVM_PORT` also sets the port. The server always binds `127.0.0.1`; port `0`
selects a free port, printed in the startup log. `RUST_LOG=ferrokvm=debug` enables
diagnostics. `--help` lists options.

### Window and input modes

**Minimal view** shows only video, edge to edge: no app toolbar, status bar,
buttons, padding or decorative border. Use the full UI's **Minimal view** button
or **Ctrl+Alt+M** to switch; the same shortcut restores the full UI even without a
tray. Native window decorations remain under your desktop/window manager's control.
Floating windows request a video-aspect size; i3 may override it. Minimal video
stretches to fill the assigned client size rather than adding letterboxing.

**Normal input is the default, with no locking.** Click the video to type; input
is forwarded only while the window is focused and the pointer is over the video.
Move out or switch apps freely. Toolbar interactions remain local.

**Keep keyboard/mouse** is a separate, explicit opt-in. It requests cursor
confinement to the window and retained video keyboard focus, not a global keyboard
grab. OS shortcuts and app switching remain OS-owned; confinement support depends
on the window system. **Ctrl+Alt+Escape**, focus loss, hiding, minimizing, or a
view-mode change releases retention. The view and release shortcuts are handled
locally rather than sent to the connected machine.

The full viewer preserves the video aspect ratio. Input consists of discrete
press/release pulses: dragging and sustained held keys are not supported. Text
assumes the target's **US keyboard layout**; unsupported Unicode is rejected before
sending any part of the request. Special keys and modifier chords use USB HID
usage codes.

Tray actions show/hide the window, toggle keep-awake, and quit. Closing/minimizing
hides the window only while the tray is available. If tray registration fails or
the Linux tray watcher disappears, the window stays accessible instead of trapping
an invisible process. Linux requires a StatusNotifierItem-capable tray host.
Without one, the window displays a warning and closing it quits.

## Hardware boundary

**Hardware adapters are implemented and compiled, but have not been exercised on
the device. Do not run these commands while it is in use.**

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

## API

| Endpoint | Request / response |
| --- | --- |
| `GET /api/v1/frame` | Latest JPEG, or 503 before a frame is available |
| `GET /api/v1/status` | Backend, keep-awake state, frame sequence, command/packet counts, last input error |
| `POST /api/v1/mouse` | `{"x":100,"y":200,"mode":"relative","click":"left","wheel":0}` |
| `POST /api/v1/keyboard` | `{"text":"Hello World","modifiers":["Ctrl","Alt"]}` |
| `POST /api/v1/keyboard` | `{"keys":[76],"modifiers":["Ctrl","Alt"]}` for Ctrl+Alt+Delete |
| `POST /api/v1/jiggler` | `{"enabled":true}` |

```sh
curl http://127.0.0.1:8080/api/v1/status
curl -H 'Content-Type: application/json' -d '{"enabled":true}' \
  http://127.0.0.1:8080/api/v1/jiggler
curl http://127.0.0.1:8080/api/v1/frame -o frame.jpg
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
cargo run --no-default-features -- --server-only
```

Default features are `desktop` and `hardware`, independently optional. Linux
builds require a C toolchain, pkg-config, libclang and X11/Wayland development
libraries. Serialport's libudev feature is disabled; the Linux tray uses `ksni`
over D-Bus rather than GTK/AppIndicator. Typical Ubuntu prerequisites:

```sh
sudo apt install build-essential pkg-config libclang-dev libx11-dev \
  libxkbcommon-dev libwayland-dev libgl1-mesa-dev
```

## Layout and remaining device checks

`protocol` encodes wire packets; `worker` serializes bounded command batches;
`state` holds latest frames and observable control state; `service` owns task
lifetime; `api` serves loopback requests; `desktop` owns viewer/tray interactions;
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
  opt-in cursor confinement and release, keep-awake, window close, and visible
  fallback from `--headless` when no tray host is available.
- An `openat` trace of the full-feature mock smoke test contains no camera,
  serial, HID or USB device opens.

Actual tray-menu integration with a compatible desktop host, Windows/macOS builds,
and all real-device behavior remain unverified. No hardware discovery command was
run. The test-pattern viewer is intentional, not a live capture.
