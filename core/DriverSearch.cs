using System.Globalization;
using System.Runtime.InteropServices;
namespace GreenAnt;

/// A driver Windows Update has ready for a device.
sealed record Offer(string Id, string Name, string Maker, DateOnly Date, string Kind);

/// Asks the Windows Update that's built into Windows. GreenAnt never connects to anything itself.
static class DriverSearch
{
    /// online: Windows contacts Microsoft, as it does for its own updates. Otherwise it uses what Windows found last time. Null means Windows couldn't answer.
    public static List<Offer>? Ask(bool online)
    {
        if (!OperatingSystem.IsWindows()) return null;
        try
        {
            if (Type.GetTypeFromProgID("Microsoft.Update.Session") is not { } t || Activator.CreateInstance(t) is not { } made) return null;
            dynamic session = made; session.ClientApplicationID = "GreenAnt"; dynamic s = session.CreateUpdateSearcher(); s.Online = online; dynamic found = s.Search("IsInstalled=0 and Type='Driver'").Updates; var all = new List<Offer>();
            for (int i = 0; i < (int)found.Count; i++) { dynamic u = found.Item(i); all.Add(new((string)u.DriverHardwareID, (string)u.DriverModel, (string)u.DriverProvider, DateOnly.FromDateTime((DateTime)u.DriverVerDate), (string)u.DriverClass)); }
            return all;
        }
        catch (Exception e) when (e is COMException or InvalidCastException or Microsoft.CSharp.RuntimeBinder.RuntimeBinderException or UnauthorizedAccessException) { return null; }
    }
}
