# Shotgun Windows Client

Windows client for the Shotgun USB Android Tablet Secondary Display System.

## Features

- **Collaboration Mode**: Audio forwarding, clipboard sync, input control
- **Display Mode**: Low-latency secondary display (coming soon)
- **USB 3.1 Gen1**: High-speed connection via ADB reverse port forwarding

## Requirements

- Windows 10/11
- .NET 8.0 Runtime
- Android SDK Platform Tools (ADB)
- Rust toolchain (for building from source)

## Building from Source

### Prerequisites

1. Install [Rust](https://rustup.rs)
2. Install [.NET 8 SDK](https://dotnet.microsoft.com/download/dotnet/8.0)
3. Install Android SDK Platform Tools (for ADB)

### Build Steps

1. Clone this repository and the protocol repository as a submodule:
   ```bash
   git clone https://github.com/FatedBishop/shotgun-windows.git
   cd shotgun-windows
   git submodule add https://github.com/FatedBishop/shotgun-protocol.git protocol
   ```

2. Build the Rust core library:
   ```bash
   cd core
   cargo build --release
   ```

3. Build the C# UI application:
   ```bash
   cd ../ui
   dotnet build
   ```

## Running

1. Connect your Android tablet via USB
2. Enable USB debugging on the tablet
3. Run the Shotgun application on Windows
4. Start the Shotgun app on your Android tablet
5. Select your device and click Connect

## Architecture

The Windows client consists of:

- **Rust Core Library**: Handles low-level ADB communication, protocol parsing, audio playback, and input injection
- **C# WPF UI**: User interface built with .NET 8 and WPF
- **Protocol Integration**: Uses protobuf messages defined in the `shotgun-protocol` repository

## License

MIT License