using System.Diagnostics;
using System.Globalization;
using System.Text.Json;
namespace GreenAnt;

/// Uses the tools that come with macOS.
static class MacScan
{
    public static Pc Read()
    {
        string Ctl(string n) => Run("/usr/sbin/sysctl", "-n", n).Trim();
        return From(Run("/usr/sbin/system_profiler", "-json", "-detailLevel", "mini", "SPHardwareDataType", "SPDisplaysDataType", "SPUSBDataType", "SPUSBHostDataType"), Ctl("hw.model"), Ctl("machdep.cpu.brand_string"),
            double.TryParse(Ctl("hw.memsize"), CultureInfo.InvariantCulture, out var b) ? b : 0, Run("/usr/bin/sw_vers", "-productVersion").Trim(), Run("/usr/bin/pmset", "-g", "batt").Contains("InternalBattery"));
    }
    public static Pc From(string json, string model, string cpu, double bytes, string version, bool battery)
    {
        var devices = new List<Device>(); var usb = new List<Usb>(); string? nice = null;
        try
        {
            using var doc = JsonDocument.Parse(json); var top = doc.RootElement;
            if (List(top, "SPHardwareDataType").FirstOrDefault() is { ValueKind: JsonValueKind.Object } h) nice = Text(h, "machine_name");
            foreach (var g in List(top, "SPDisplaysDataType")) devices.Add(new(Part.Graphics, Text(g, "sppci_model") is { Length: > 0 } n ? n : Text(g, "_name"), "Apple", Text(g, "spdisplays_device-id"), $"part of macOS {version}"));
            foreach (var kind in new[] { "SPUSBDataType", "SPUSBHostDataType" }) foreach (var u in List(top, kind)) Walk(u, usb);
        }
        catch (JsonException) { }
        return new(Os.Mac, $"macOS {version}", "Apple", nice is { Length: > 0 } ? $"{nice} ({model})" : model, Scanner.Clean(cpu), Environment.ProcessorCount, Math.Round(bytes / (1L << 30)), battery, devices, usb);
    }
    static void Walk(JsonElement e, List<Usb> all)
    {
        if (e.ValueKind != JsonValueKind.Object) return;
        int v = Id(Text(e, "vendor_id") + Text(e, "USBDeviceKeyVendorID")), p = Id(Text(e, "product_id") + Text(e, "USBDeviceKeyProductID")); if (v > 0) all.Add(new(v, p, Text(e, "_name"))); foreach (var c in List(e, "_items")) Walk(c, all);
    }
    /// "0x046d  (Logitech Inc.)"
    static int Id(string s) => s.StartsWith("0x") && int.TryParse(new string([.. s[2..].TakeWhile(char.IsAsciiHexDigit)]), NumberStyles.HexNumber, null, out int n) ? n : 0;
    static string Text(JsonElement e, string k) => e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.String ? v.GetString()! : "";
    static List<JsonElement> List(JsonElement e, string k) => e.ValueKind == JsonValueKind.Object && e.TryGetProperty(k, out var v) && v.ValueKind == JsonValueKind.Array ? [.. v.EnumerateArray()] : [];
    static string Run(string file, params string[] args)
    {
        try
        {
            using var p = Process.Start(new ProcessStartInfo(file, args) { RedirectStandardOutput = true, RedirectStandardError = true, UseShellExecute = false })!; p.ErrorDataReceived += (_, _) => { }; p.BeginErrorReadLine();
            var text = p.StandardOutput.ReadToEndAsync(); if (!text.Wait(30_000)) { p.Kill(); return ""; } return text.Result;
        }
        catch (Exception e) when (e is System.ComponentModel.Win32Exception or IOException or AggregateException) { return ""; }
    }
}
