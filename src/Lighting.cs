using System.Runtime.InteropServices;
using Microsoft.Win32;
using Microsoft.Win32.SafeHandles;
using Windows.Devices.Enumeration;
using Windows.Devices.Lights;
namespace GreenAnt;

abstract class Light(string id, string name, DeviceKind kind)
{
    public DeviceKind Kind { get; } = kind;
    public string Id { get; } = id; public string Name { get; } = name;
    public virtual bool NeedsFocus => false;
    public abstract void Set(byte r, byte g, byte b, int percent);
    public virtual void Remember(byte r, byte g, byte b, int percent) { }
}

/// Any keyboard, mouse, headset, strip or laptop that supports Windows Dynamic Lighting.
sealed class WindowsLight(string id, string name, LampArray lamps) : Light(id, name, KindOf(lamps, name))
{
    static DeviceKind KindOf(LampArray a, string name) => a.LampArrayKind switch
    {
        LampArrayKind.Keyboard => DeviceKind.Keyboard, LampArrayKind.Mouse => DeviceKind.Mouse, LampArrayKind.GameController => DeviceKind.Controller,
        LampArrayKind.Chassis => DeviceKind.Computer, _ => DevicePicture.FromName(name),
    };
    public override bool NeedsFocus => true; // Windows only lets the program in front set these
    public override void Set(byte r, byte g, byte b, int percent) { lamps.BrightnessLevel = percent / 100.0; lamps.SetColor(global::Windows.UI.Color.FromArgb(255, r, g, b)); }
    /// Saves it as this device's own colour in Windows (Settings > Personalisation > Dynamic Lighting),
    /// so Windows keeps showing it when GreenAnt isn't in front.
    public override void Remember(byte r, byte g, byte b, int percent)
    {
        var key = Id.StartsWith(@"\\?\") ? Id[4..] : Id; if (key.Contains('\\')) return;
        using var k = Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Lighting\Devices\" + key, true); if (k == null) return;
        k.SetValue("UseSystemAccentColor", 0, RegistryValueKind.DWord); k.SetValue("EffectType", 0, RegistryValueKind.DWord);
        k.SetValue("Brightness", percent, RegistryValueKind.DWord); k.SetValue("Color", unchecked((int)(0xFF000000 | (uint)b << 16 | (uint)g << 8 | r)), RegistryValueKind.DWord);
    }
}

/// The ITE light controllers built into many Uniwill/Tongfang laptops. Nothing is saved to the controller's own memory.
sealed class BuiltInLight(string path, bool keyboard) : Light(path, keyboard ? "Laptop keyboard" : "Laptop light bar", keyboard ? DeviceKind.LaptopKeyboard : DeviceKind.LaptopBar)
{
    public override void Set(byte r, byte g, byte b, int percent)
    {
        using var h = CreateFile(Id, 0xC0000000, 3, 0, 3, 0, 0); if (h.IsInvalid) throw new IOException("the light controller is busy");
        if (!keyboard) { Feature(h, 0x14, 0, 1, r, g, b); Feature(h, 0x08, 0x22, 1, 1, (byte)percent, 1); return; }
        Feature(h, 0x08, 0x02, 0x33, 0, (byte)(percent / 2)); // per-key mode, brightness 0-50
        var row = new byte[65]; for (int i = 0; i < 21; i++) { row[2 + i] = b; row[23 + i] = g; row[44 + i] = r; }
        for (byte n = 0; n < 6; n++) { Feature(h, 0x16, 0, n); if (!WriteFile(h, row, row.Length, out _, 0)) throw new IOException("the keyboard didn't accept the colour"); }
    }
    static void Feature(SafeFileHandle h, params byte[] command) { var f = new byte[9]; command.CopyTo(f, 1); if (!HidD_SetFeature(h, f, 9)) throw new IOException("the light controller didn't accept the command"); }

    public static List<Light> Find()
    {
        var list = new List<Light>(); HidD_GetHidGuid(out var g);
        if (CM_Get_Device_Interface_List_Size(out int n, ref g, null, 0) != 0) return list;
        var buf = new char[n]; if (CM_Get_Device_Interface_List(ref g, null, buf, n, 0) != 0) return list;
        foreach (var p in new string(buf).Split('\0', StringSplitOptions.RemoveEmptyEntries))
        {
            bool key = p.Contains("VID_048D&PID_600B", StringComparison.OrdinalIgnoreCase), bar = p.Contains("VID_048D&PID_7001", StringComparison.OrdinalIgnoreCase);
            if (!key && !bar) continue;
            using var h = CreateFile(p, 0, 3, 0, 3, 0, 0); if (h.IsInvalid || !HidD_GetPreparsedData(h, out var d)) continue;
            try { if (HidP_GetCaps(d, out var c) == 0x110000 && c.Page == 0xFF03 && c.Feature == 9 && c.Output == 65) list.Add(new BuiltInLight(p, key)); } finally { HidD_FreePreparsedData(d); }
        }
        return list;
    }
    [StructLayout(LayoutKind.Sequential, Size = 64)] struct CAPS { public ushort Usage, Page, Input, Output, Feature; }
    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid g);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out nint d);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(nint d);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(nint d, out CAPS c);
    [DllImport("hid.dll")] static extern bool HidD_SetFeature(SafeFileHandle h, byte[] b, int n);
    [DllImport("kernel32.dll", EntryPoint = "CreateFileW", CharSet = CharSet.Unicode)] static extern SafeFileHandle CreateFile(string n, uint access, uint share, nint sec, uint how, uint flags, nint t);
    [DllImport("kernel32.dll")] static extern bool WriteFile(SafeFileHandle h, byte[] b, int n, out int done, nint o);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_Device_Interface_List_SizeW", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List_Size(out int n, ref Guid g, string? d, int f);
    [DllImport("cfgmgr32.dll", EntryPoint = "CM_Get_Device_Interface_ListW", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List(ref Guid g, string? d, [Out] char[] b, int n, int f);
}

/// Keeps the list of lights current as they are plugged in and out, and sends colours without blocking the window.
sealed class Lighting
{
    readonly Dictionary<string, Light> _all = []; readonly Dictionary<Light, (byte R, byte G, byte B, int Pct, bool Keep)> _next = []; bool _sending; DeviceWatcher? _watch;
    public event Action? Changed; public event Action<Light>? Arrived; public event Action<string>? Failed;
    public List<Light> All { get { lock (_all) return [.. _all.Values.OrderBy(l => l.NeedsFocus).ThenBy(l => l.Name)]; } }
    public void Start()
    {
        foreach (var l in BuiltInLight.Find()) Add(l);
        _watch = DeviceInformation.CreateWatcher(LampArray.GetDeviceSelector());
        _watch.Added += async (_, i) => { try { if (await LampArray.FromIdAsync(i.Id) is { } a) Add(new WindowsLight(i.Id, i.Name, a)); } catch (Exception e) { Failed?.Invoke($"{i.Name}: {e.Message}"); } };
        _watch.Updated += (_, _) => { }; _watch.Removed += (_, i) => { lock (_all) _all.Remove(i.Id); Changed?.Invoke(); };
        _watch.Start();
    }
    void Add(Light l) { lock (_all) _all[l.Id] = l; Arrived?.Invoke(l); Changed?.Invoke(); }
    /// Gives colours already on their way a moment to arrive, for when GreenAnt is closing.
    public void Finish(int ms) { for (var until = Environment.TickCount64 + ms; Environment.TickCount64 < until; Thread.Sleep(20)) lock (_next) if (!_sending) return; }
    /// Only the newest colour for each light is sent, so dragging in the picker stays smooth.
    public void Set(Light l, byte r, byte g, byte b, int pct, bool keep)
    {
        lock (_next) { _next[l] = (r, g, b, Math.Clamp(pct, 0, 100), keep); if (_sending) return; _sending = true; }
        Task.Run(() =>
        {
            while (true)
            {
                KeyValuePair<Light, (byte R, byte G, byte B, int Pct, bool Keep)> x;
                lock (_next) { if (_next.Count == 0) { _sending = false; return; } x = _next.First(); _next.Remove(x.Key); }
                try { var v = x.Value; x.Key.Set(v.R, v.G, v.B, v.Pct); if (v.Keep) x.Key.Remember(v.R, v.G, v.B, v.Pct); } catch (Exception e) { Failed?.Invoke($"{x.Key.Name}: {e.Message}"); }
                Thread.Sleep(15);
            }
        });
    }
}
