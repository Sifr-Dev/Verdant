# Limits

[English](limits.md) | [العربية](ar/limits.md)

Verdant is a study of a model behind a native window. These are the boundaries
of what it does and what was verified.

## The classifier

- **15 classes, three crops.** Pepper, potato and tomato only. Cassava, maize,
  wheat, apple and every other crop falls outside the label set and is forced
  into one of the 15 outputs. Nutrient deficiency, pest damage and mechanical
  injury are not classes either.
- **PlantVillage domain.** The training and test images are single leaves on
  plain backgrounds, photographed for a dataset. Field photographs, soil,
  shadows, multiple leaves and phone cameras are not represented. The 95.5%
  test accuracy describes the dataset, not a field.
- **Near-duplicates remain.** Exact duplicates were removed before splitting,
  but PlantVillage contains visually near-identical photographs that landed in
  different splits. The reported accuracy is optimistic even for
  PlantVillage-style input.
- **Softmax confidence is not calibrated.** The gauge shows the model's
  softmax value. A 99.99% output on a familiar image is not a calibrated
  probability, and the model cannot say "unknown".
- **The sample image is one point check.** `assets/samples/potato-late-blight.jpg`
  is labelled Potato late blight and is classified correctly. It is not an
  accuracy measurement.

## The runtime

- **CPU inference here.** TensorFlow reports no GPU in this environment because
  the Python environment has no CUDA runtime, so the RTX 4060 in the machine is
  idle. The measured latency is CPU latency. A CUDA-visible environment was not
  measured.
- **About 98 to 108 ms per image at the median** on this CPU, one request at a
  time. The worker loads the model once, which takes about 2 seconds, so the
  window shows `loading model` for that long after start.
- **Polling, not push.** The window polls the backend every 16 ms. This is
  simple and bounded, and it costs about 62 wakeups per second while the window
  is open, even when idle.
- **One request in flight.** There is no queue and no batching. A second image
  cannot be classified until the first answer arrives or times out.
- **No sandbox.** The worker is a normal child process running as the same
  user. It reads any path it is given and runs TensorFlow's Python code. It
  does not accept network requests, but it is not isolated from the system.
- **Two runtimes.** The application is a cargo binary plus a Python virtual
  environment of about 2.1 GB and a 57 MB model file. There is no installer,
  no bundled interpreter and no single-file distribution. The binary finds the
  environment next to the repository, through `VERDANT_HOME` or
  `VERDANT_PYTHON`.
- **The model is committed as a 57 MB file.** It is not in Git LFS, so a clone
  carries it in history. The dataset is not committed, so the training run
  cannot be reproduced without downloading PlantVillage.
- **Guidance is static.** The SQLite database is curated from extension
  services and Egyptian institutions. It is not updated by the application, it
  has no expiry, and pesticide examples must be checked against the label
  registered where the product is sold. It is not a substitute for an
  agronomist.

## GPUI

The interface uses `gpui` 0.2.2, Zed's GPU-accelerated UI framework. It builds
and runs on this Linux machine.

- **Pre-1.0 dependency.** GPUI 0.2.2 is published but not stable. Its API
  moves between releases, and the window code is tied to this version. Zed's
  own repository is the upstream; the published crate lags it.
- **A transitive dependency is pinned.** `gpui` depends on
  `gpui_http_client`, which depends on `zed-async-tar`, which depends on
  `xattr` 0.2.3. That release uses `libc::ENOATTR` on Linux, and libc removed
  the constant after 0.2.174, so the default resolution fails with:

  ```text
  error[E0425]: cannot find value `ENOATTR` in crate `::libc`
    --> xattr-0.2.3/src/sys/mod.rs:12:56
  ```

  `Cargo.toml` pins `libc = "=0.2.174"` because `nix 0.30` requires at least
  0.2.171. The pin can be removed when the tar dependency is updated.

- **Headless verification needs a software Vulkan driver.** Blade, GPUI's
  renderer, creates a Vulkan surface for the Wayland window. On this machine
  the NVIDIA Vulkan driver exposes only the XCB and Xlib window system
  integrations (`vulkaninfo` lists `VK_KHR_xcb_surface` and
  `VK_KHR_xlib_surface`, not `VK_KHR_wayland_surface`), so surface creation on
  a Wayland compositor fails:

  ```text
  thread 'main' panicked: open window: Failed to create surface: PlatformNotSupported
  ```

  Setting `VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json` selects
  Mesa's lavapipe and the window opens. The screenshots and the interface
  self-test were produced that way, on a headless sway output with the pixman
  renderer.

- **Weston's headless backend is not enough.** Without `--fake-seat`, weston
  advertises no `wl_seat` and GPUI panics at
  `gpui-0.2.2/src/platform/linux/wayland/client.rs:503` on `seat.unwrap()`.
  With `--fake-seat` the window is created, but weston does not implement
  `wlr-screencopy`, so `grim` cannot capture it. Verification used sway 1.x
  with `WLR_BACKENDS=headless`, which does implement the protocol.

- **Wayland only, in practice.** The crate is built with its default Wayland
  and X11 features. The window was verified on Wayland; X11, Windows and macOS
  were not tested. The app's window options carry a Wayland app id and no
  platform-specific fallbacks.

- **Graphics cost.** The window itself is cheap, but it is a GPU renderer:
  the measured checks ran on lavapipe, a CPU Vulkan implementation, alongside
  the model's CPU work. A machine with a working Vulkan driver for its
  compositor will render on the GPU; that was not measured here.

## Not production ready

Verdant is a study, not a product:

- No installer, auto-update, crash reporting, telemetry or support policy.
- No model versioning or in-app bootstrap when `artifacts/model.keras` is
  missing. The window reports the missing model and stops there.
- No authentication, no multi-user support and no data retention policy. The
  application reads image files and writes nothing except its own logs to
  stderr.
- No field validation, no calibration, no human review loop.
- The guidance is reference material with citations, not a diagnosis or a
  prescription.
