using Windows.Devices.Enumeration;
using Windows.Devices.Lights;
namespace GreenAnt;

/// RGB through Windows Dynamic Lighting, so any brand that supports the standard works.
sealed class Lighting
{
    readonly List<LampArray> _devices = [];
    public List<string> Names { get; } = [];
    public async Task FindAsync()
    {
        _devices.Clear(); Names.Clear();
        foreach (var info in await DeviceInformation.FindAllAsync(LampArray.GetDeviceSelector()))
            if (await LampArray.FromIdAsync(info.Id) is { } l) { _devices.Add(l); Names.Add(info.Name); }
    }
    public void Set(byte r, byte g, byte b, double brightness)
    {
        foreach (var l in _devices) { l.BrightnessLevel = Math.Clamp(brightness, 0, 1); l.SetColor(Windows.UI.Color.FromArgb(255, r, g, b)); }
    }
}
