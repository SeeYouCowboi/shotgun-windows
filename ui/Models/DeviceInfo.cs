namespace Shotgun.UI.Models;

/// <summary>
/// Represents an Android device
/// </summary>
public class DeviceInfo
{
    public string Serial { get; set; } = string.Empty;
    public string? Model { get; set; }
    public DeviceState State { get; set; }

    public string DisplayName => Model ?? Serial;

    public string StateText => State switch
    {
        DeviceState.Online => "Online",
        DeviceState.Offline => "Offline",
        DeviceState.Unauthorized => "Unauthorized - Please accept USB debugging",
        _ => "Unknown"
    };
}

/// <summary>
/// Device connection state
/// </summary>
public enum DeviceState
{
    Unknown = 0,
    Online = 1,
    Offline = 2,
    Unauthorized = 3
}
