using System.Globalization;
using System.Windows.Data;
using System.Windows.Media;

namespace Shotgun.UI.Converters;

/// <summary>
/// Converts boolean to color (green for connected, red for disconnected)
/// </summary>
public class BoolToColorConverter : IValueConverter
{
    private static readonly SolidColorBrush ConnectedBrush = new(Color.FromRgb(76, 175, 80));   // Green
    private static readonly SolidColorBrush DisconnectedBrush = new(Color.FromRgb(244, 67, 54)); // Red

    public object Convert(object value, Type targetType, object parameter, CultureInfo culture)
    {
        if (value is bool isConnected)
        {
            return isConnected ? ConnectedBrush : DisconnectedBrush;
        }
        return DisconnectedBrush;
    }

    public object ConvertBack(object value, Type targetType, object parameter, CultureInfo culture)
    {
        throw new NotImplementedException();
    }
}
