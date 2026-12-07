#!/bin/sh
# /app/bin/sid inside the Flatpak (the manifest's `command`).
#
# Sid starts through zypak (https://github.com/refi64/zypak). Chromium's sandbox needs either a
# set-user-ID helper or user namespaces, and a Flatpak sandbox allows neither; zypak makes the
# Flatpak portal start each sandboxed Chromium process (renderer, GPU, utility) in its own
# sandbox instead. It only works once the app is installed, not from `flatpak-builder --run`.
#
# ZYPAK_CEF_LIBRARY_PATH is zypak's setting for an application that embeds CEF rather than
# Electron or Chromium: the absolute path of libcef.so. The manifest installs the application
# folder at /app/sid.

ZYPAK_CEF_LIBRARY_PATH=/app/sid/libcef.so
export ZYPAK_CEF_LIBRARY_PATH

exec zypak-wrapper /app/sid/sid "$@"
