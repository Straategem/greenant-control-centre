using Microsoft.Win32;
namespace GreenAnt;

/// Programs that start with Windows. Switching one off uses the same setting as Task Manager, so nothing is deleted and it can be undone there too.
static class StartupApps
{
    /// Mine: set for this user, so it can be changed without admin rights.
    public record Item(string Name, string Label, string Command, bool On, bool Mine, string Approval);
    const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run", Run32 = @"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", Approved = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";

    public static List<Item> Read()
    {
        var all = new List<Item>();
        FromKey(all, Registry.CurrentUser, Run, "Run", true); FromKey(all, Registry.LocalMachine, Run, "Run", false); FromKey(all, Registry.LocalMachine, Run32, "Run32", false);
        FromFolder(all, Registry.CurrentUser, Environment.SpecialFolder.Startup, true); FromFolder(all, Registry.LocalMachine, Environment.SpecialFolder.CommonStartup, false);
        return [.. all.OrderByDescending(i => i.On).ThenBy(i => i.Label, StringComparer.CurrentCultureIgnoreCase)];
    }
    static void FromKey(List<Item> all, RegistryKey root, string path, string approval, bool mine)
    {
        try
        {
            using var k = root.OpenSubKey(path); if (k == null) return;
            foreach (var n in k.GetValueNames()) if (n.Length > 0 && k.GetValue(n) is string cmd && cmd.Length > 0) all.Add(new(n, Label(n, cmd), cmd, IsOn(State(root, approval, n)), mine, approval));
        }
        catch (Exception e) when (e is System.Security.SecurityException or UnauthorizedAccessException or IOException) { }
    }
    static void FromFolder(List<Item> all, RegistryKey root, Environment.SpecialFolder folder, bool mine)
    {
        try
        {
            var dir = Environment.GetFolderPath(folder); if (dir.Length == 0 || !Directory.Exists(dir)) return;
            foreach (var f in Directory.GetFiles(dir)) if (Path.GetFileName(f) is var n && !n.Equals("desktop.ini", StringComparison.OrdinalIgnoreCase)) all.Add(new(n, Path.GetFileNameWithoutExtension(n), f, IsOn(State(root, "StartupFolder", n)), mine, "StartupFolder"));
        }
        catch (Exception e) when (e is UnauthorizedAccessException or IOException) { }
    }
    static byte[]? State(RegistryKey root, string approval, string name) { using var k = root.OpenSubKey(Approved + approval); return k?.GetValue(name) as byte[]; }
    /// Windows marks a switched-off entry with an odd first byte. No mark means on.
    public static bool IsOn(byte[]? state) => state is not { Length: > 0 } || (state[0] & 1) == 0;
    public static byte[] Mark(bool on, DateTime now) { var b = new byte[12]; b[0] = on ? (byte)2 : (byte)3; if (!on) BitConverter.TryWriteBytes(b.AsSpan(4), now.ToFileTimeUtc()); return b; }

    public static bool Set(Item i, bool on)
    {
        if (!i.Mine) return false;
        try
        {
            using var k = Registry.CurrentUser.CreateSubKey(Approved + i.Approval); k.SetValue(i.Name, Mark(on, DateTime.UtcNow), RegistryValueKind.Binary);
            return IsOn(k.GetValue(i.Name) as byte[]) == on;
        }
        catch (Exception e) when (e is System.Security.SecurityException or UnauthorizedAccessException or IOException) { return false; }
    }
    /// Some entries have names like "GoogleChromeAutoLaunch_A822CA…", so prefer the program's own description.
    static string Label(string name, string command)
    {
        try { if (ExeOf(command) is { } exe && !Helpers.Contains(Path.GetFileNameWithoutExtension(exe)) && IsLocal(exe) && File.Exists(exe) && System.Diagnostics.FileVersionInfo.GetVersionInfo(exe).FileDescription?.Trim() is { Length: > 0 and <= 60 } d) return d; }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException or ArgumentException) { }
        return name;
    }
    /// Looking at a file on another computer would make Windows connect to it.
    public static bool IsLocal(string file) { try { return file.Length > 3 && char.IsAsciiLetter(file[0]) && file[1] == ':' && file[2] == '\\' && new DriveInfo(file[..3]).DriveType == DriveType.Fixed; } catch (Exception e) when (e is ArgumentException or IOException) { return false; } }
    /// These only start something else, so their own description would mislead.
    static readonly HashSet<string> Helpers = new(StringComparer.OrdinalIgnoreCase) { "rundll32", "cmd", "powershell", "pwsh", "wscript", "cscript", "mshta", "explorer" };
    public static string? ExeOf(string command)
    {
        var c = Environment.ExpandEnvironmentVariables(command.Trim());
        if (c.StartsWith('"')) { int q = c.IndexOf('"', 1); return q > 1 ? c[1..q] : null; }
        int e = c.IndexOf(".exe", StringComparison.OrdinalIgnoreCase); return e > 0 ? c[..(e + 4)] : null;
    }
}
