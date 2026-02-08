using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Shotgun.UI.Models;
using Shotgun.UI.Services;

namespace Shotgun.UI.ViewModels;

/// <summary>
/// Main window view model
/// </summary>
public partial class MainViewModel : ObservableObject
{
    private readonly ShotgunService _service;

    [ObservableProperty]
    private string _connectionStatus = "Disconnected";

    [ObservableProperty]
    private bool _isConnected;

    [ObservableProperty]
    private ObservableCollection<DeviceInfo> _devices = new();

    [ObservableProperty]
    private DeviceInfo? _selectedDevice;

    public bool HasNoDevices => Devices.Count == 0;
    public bool CanConnect => SelectedDevice != null && !IsConnected;

    public MainViewModel()
    {
        _service = new ShotgunService();
        _service.Initialize();

        // Auto-refresh devices on startup
        RefreshDevicesCommand.Execute(null);
    }

    [RelayCommand]
    private async Task RefreshDevices()
    {
        var devices = await _service.GetDevicesAsync();

        Devices.Clear();
        foreach (var device in devices)
        {
            Devices.Add(device);
        }

        OnPropertyChanged(nameof(HasNoDevices));
        OnPropertyChanged(nameof(CanConnect));
    }

    [RelayCommand]
    private async Task Connect()
    {
        if (SelectedDevice == null) return;

        ConnectionStatus = "Connecting...";

        var success = await _service.ConnectAsync(SelectedDevice.Serial);

        if (success)
        {
            IsConnected = true;
            ConnectionStatus = $"Connected to {SelectedDevice.DisplayName}";
        }
        else
        {
            ConnectionStatus = "Connection failed";
        }

        OnPropertyChanged(nameof(CanConnect));
    }

    [RelayCommand]
    private void Disconnect()
    {
        _service.Disconnect();
        IsConnected = false;
        ConnectionStatus = "Disconnected";
        OnPropertyChanged(nameof(CanConnect));
    }

    partial void OnSelectedDeviceChanged(DeviceInfo? value)
    {
        OnPropertyChanged(nameof(CanConnect));
    }
}
