using System.Windows;
using Shotgun.UI.Services;

namespace Shotgun.UI;

/// <summary>
/// Main application class
/// </summary>
public partial class App : Application
{
    private ShotgunService? _shotgunService;

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);

        // Initialize the Shotgun service
        _shotgunService = new ShotgunService();
        _shotgunService.Initialize();

        // Check ADB availability and show warning if not found
        if (!_shotgunService.IsAdbAvailable())
        {
            MessageBox.Show(
                "ADB not found. Please ensure Android SDK Platform Tools is installed and ADB is in your PATH.\n\n" +
                "The application will continue in demo mode.",
                "ADB Not Found",
                MessageBoxButton.OK,
                MessageBoxImage.Warning);
        }
    }

    protected override void OnExit(ExitEventArgs e)
    {
        _shotgunService?.Shutdown();
        base.OnExit(e);
    }
}
