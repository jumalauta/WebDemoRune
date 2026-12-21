# Build and test environment for the Linux release: Debian 12, WebKitGTK 4.1, GTK 3, plus
# Xvfb and Mesa (software GL/Vulkan) so the launcher and the web view can be checked headless.
FROM rust:1.99.1-bookworm
RUN apt-get update && apt-get install -y --no-install-recommends \
      libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev pkg-config zip \
      xvfb xauth libgl1-mesa-dri mesa-vulkan-drivers libvulkan1 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 \
      gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav x11-apps imagemagick \
    && rm -rf /var/lib/apt/lists/*
RUN rustup component add clippy rustfmt
