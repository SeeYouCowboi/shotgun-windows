using System.Runtime.InteropServices;

namespace Shotgun.UI.Services;

/// <summary>
/// P/Invoke declarations for the Rust shotgun_core library
/// </summary>
internal static class NativeInterop
{
    private const string DllName = "shotgun_core";

    // ========================================================================
    // Initialization
    // ========================================================================

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int shotgun_init();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void shotgun_shutdown();

    // ========================================================================
    // Error Handling
    // ========================================================================

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr shotgun_get_last_error();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void shotgun_free_string(IntPtr str);

    // ========================================================================
    // ADB
    // ========================================================================

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern int shotgun_adb_is_available();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr shotgun_adb_version();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern FfiDeviceList shotgun_adb_list_devices();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern void shotgun_free_device_list(FfiDeviceList list);

    // ========================================================================
    // Clipboard
    // ========================================================================

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr shotgun_clipboard_get_text();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl, CharSet = CharSet.Ansi)]
    public static extern int shotgun_clipboard_set_text([MarshalAs(UnmanagedType.LPStr)] string text);

    // ========================================================================
    // Utility
    // ========================================================================

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    public static extern IntPtr shotgun_version();

    // ========================================================================
    // Structures
    // ========================================================================

    [StructLayout(LayoutKind.Sequential)]
    public struct FfiDeviceInfo
    {
        public IntPtr Serial;
        public IntPtr Model;
        public int State;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct FfiDeviceList
    {
        public IntPtr Devices;
        public int Count;
    }

    // ========================================================================
    // Helper Methods
    // ========================================================================

    public static string? GetLastError()
    {
        var ptr = shotgun_get_last_error();
        if (ptr == IntPtr.Zero) return null;

        var error = Marshal.PtrToStringAnsi(ptr);
        shotgun_free_string(ptr);
        return error;
    }

    public static string? GetString(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero) return null;

        var str = Marshal.PtrToStringAnsi(ptr);
        shotgun_free_string(ptr);
        return str;
    }
}
