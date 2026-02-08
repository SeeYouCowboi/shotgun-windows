using System.Diagnostics;
using System.Runtime.InteropServices;
using Shotgun.UI.Models;

namespace Shotgun.UI.Services;

/// <summary>
/// Main service for interacting with the Shotgun core library
/// </summary>
public class ShotgunService : IDisposable
{
    private bool _initialized;
    private bool _disposed;
    private bool _nativeAvailable;

    public bool Initialize()
    {
        if (_initialized) return true;

        // Try to initialize native library
        try
        {
            var result = NativeInterop.shotgun_init();
            _nativeAvailable = result == 0;

            if (!_nativeAvailable)
            {
                var error = NativeInterop.GetLastError();
                System.Diagnostics.Debug.WriteLine($"Shotgun init failed: {error}");
            }
        }
        catch (DllNotFoundException)
        {
            System.Diagnostics.Debug.WriteLine("Native library not found, running in demo mode");
            _nativeAvailable = false;
        }
        catch (Exception ex)
        {
            System.Diagnostics.Debug.WriteLine($"Shotgun init exception: {ex.Message}");
            _nativeAvailable = false;
        }

        // Always mark as initialized - we can still use ADB directly
        _initialized = true;
        return true;
    }

    public void Shutdown()
    {
        if (!_initialized) return;

        if (_nativeAvailable)
        {
            try
            {
                NativeInterop.shotgun_shutdown();
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine($"Shotgun shutdown exception: {ex.Message}");
            }
        }

        _initialized = false;
        _nativeAvailable = false;
    }

    public bool IsAdbAvailable()
    {
        try
        {
            var psi = new ProcessStartInfo("adb", "version")
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true
            };
            using var process = Process.Start(psi);
            process?.WaitForExit(5000);
            return process?.ExitCode == 0;
        }
        catch
        {
            return false;
        }
    }

    public string? GetAdbVersion()
    {
        try
        {
            var psi = new ProcessStartInfo("adb", "version")
            {
                RedirectStandardOutput = true,
                RedirectStandardError = true,
                UseShellExecute = false,
                CreateNoWindow = true
            };
            using var process = Process.Start(psi);
            if (process == null) return null;

            var output = process.StandardOutput.ReadToEnd();
            process.WaitForExit(5000);

            return output.Split('\n').FirstOrDefault()?.Trim();
        }
        catch
        {
            return null;
        }
    }

    public async Task<List<DeviceInfo>> GetDevicesAsync()
    {
        return await Task.Run(() =>
        {
            var devices = new List<DeviceInfo>();

            try
            {
                var psi = new ProcessStartInfo("adb", "devices -l")
                {
                    RedirectStandardOutput = true,
                    RedirectStandardError = true,
                    UseShellExecute = false,
                    CreateNoWindow = true
                };

                using var process = Process.Start(psi);
                if (process == null) return devices;

                var output = process.StandardOutput.ReadToEnd();
                process.WaitForExit(5000);

                // Parse output
                foreach (var line in output.Split('\n').Skip(1))
                {
                    var trimmed = line.Trim();
                    if (string.IsNullOrEmpty(trimmed)) continue;

                    var parts = trimmed.Split(new[] { ' ', '\t' }, StringSplitOptions.RemoveEmptyEntries);
                    if (parts.Length < 2) continue;

                    var serial = parts[0];
                    var stateStr = parts[1];

                    var state = stateStr switch
                    {
                        "device" => DeviceState.Online,
                        "offline" => DeviceState.Offline,
                        "unauthorized" => DeviceState.Unauthorized,
                        _ => DeviceState.Unknown
                    };

                    // Try to find model
                    string? model = null;
                    foreach (var part in parts.Skip(2))
                    {
                        if (part.StartsWith("model:"))
                        {
                            model = part.Substring(6).Replace('_', ' ');
                            break;
                        }
                    }

                    devices.Add(new DeviceInfo
                    {
                        Serial = serial,
                        Model = model,
                        State = state
                    });
                }
            }
            catch (Exception ex)
            {
                System.Diagnostics.Debug.WriteLine($"GetDevices exception: {ex.Message}");
            }

            return devices;
        });
    }

    public async Task<bool> ConnectAsync(string serial)
    {
        // TODO: Implement actual connection logic
        await Task.Delay(500);
        return true;
    }

    public void Disconnect()
    {
        // TODO: Implement actual disconnection logic
    }

    public string? GetClipboardText()
    {
        if (_nativeAvailable)
        {
            try
            {
                var ptr = NativeInterop.shotgun_clipboard_get_text();
                return NativeInterop.GetString(ptr);
            }
            catch { }
        }
        return null;
    }

    public bool SetClipboardText(string text)
    {
        if (_nativeAvailable)
        {
            try
            {
                return NativeInterop.shotgun_clipboard_set_text(text) == 0;
            }
            catch { }
        }
        return false;
    }

    public void Dispose()
    {
        if (_disposed) return;

        Shutdown();
        _disposed = true;
        GC.SuppressFinalize(this);
    }

    ~ShotgunService()
    {
        Dispose();
    }
}
