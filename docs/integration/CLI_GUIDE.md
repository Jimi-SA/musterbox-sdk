# MusterBox CLI Guide

The MusterBox CLI (`musterbox`) is a developer tool for project initialization, configuration, diagnostics, and packaging.

## Quick Start

```bash
# Create a new project
musterbox init

# Validate configuration
musterbox validate --file musterbox.toml

# Check environment
musterbox doctor

# Build native libraries
musterbox build --target all --release

# Package Unity SDK
musterbox package unity

# Mock login
musterbox login
```

## Non-Interactive Mode

All interactive commands support `--non-interactive` or flags for CI/CD pipelines:

```bash
musterbox init --non-interactive \
  --project-name my-game \
  --game-id my-game-001 \
  --environment sandbox

musterbox login --token MOCK_TOKEN

musterbox validate --file musterbox.toml --strict --json
```

## Exit Codes

| Code | Meaning |
|---|---|
| 0 | Success |
| 1 | General error / validation failure |
| 2 | Configuration not found |

## Environment

The CLI operates entirely locally. No backend is contacted at any point.
