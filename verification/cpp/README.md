# C++ ABI smoke

Validates the Unreal adapter's C++ binding pattern (create/start/submit/poll/
status/diagnostics/logout/shutdown/destroy plus the ABI gate and memory
ownership rules) against a real `musterbox_ffi` shared library.

Build and run against the host target (macOS, Apple Silicon):

```sh
clang++ -std=c++17 cpp_abi_smoke.cpp \
  -I ../../include \
  -L ../../dist/native/aarch64-apple-darwin -lmusterbox_ffi \
  -o cpp_abi_smoke
DYLD_LIBRARY_PATH=../../dist/native/aarch64-apple-darwin ./cpp_abi_smoke
```

Expected exit code 0. On x86_64 hosts use `x86_64-apple-darwin`. The config
string must carry `schema_version` and `game.game_id` (the SDK rejects configs
missing them), and `environment` is lowercase in JSON.
