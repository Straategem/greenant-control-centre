using System.Diagnostics;
namespace GreenAnt;

/// What to change while a game is running. Exe is the program's file name without ".exe".
sealed record GameRule(string Name, string Exe, Mode Mode = Mode.Performance, string Lights = "", bool FastScreen = false)
{
    public const int Max = 100;
    public static List<GameRule> Clean(List<GameRule>? rules) => [.. (rules ?? []).Where(r => r != null && IsName(r.Exe) && Enum.IsDefined(r.Mode))
        .Select(r => r with { Name = string.IsNullOrWhiteSpace(r.Name) ? r.Exe : r.Name.Trim()[..Math.Min(60, r.Name.Trim().Length)], Lights = r.Lights ?? "" })
        .DistinctBy(r => r.Exe, StringComparer.OrdinalIgnoreCase).Take(Max)];
    public static bool IsName(string? exe) => !string.IsNullOrWhiteSpace(exe) && exe.Length <= 120 && exe.IndexOfAny(Path.GetInvalidFileNameChars()) < 0;
    /// The first listed game that is running.
    public static GameRule? Pick(IEnumerable<GameRule> rules, ISet<string> running) => rules.FirstOrDefault(r => running.Contains(r.Exe));
}

/// Looks at the names of running programs. It never opens or changes them, so it's safe with anti-cheat software.
static class RunningPrograms
{
    public static HashSet<string> Names()
    {
        var names = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var p in Process.GetProcesses()) using (p) names.Add(p.ProcessName);
        return names;
    }
    public record Window(string Title, string Exe);
    /// Programs with a window open, to choose from when adding a game.
    public static List<Window> Windows()
    {
        var list = new List<Window>(); int me = Environment.ProcessId;
        foreach (var p in Process.GetProcesses())
            using (p)
                try { if (p.Id != me && p.MainWindowHandle != 0 && p.MainWindowTitle.Length > 0 && !Skip.Contains(p.ProcessName)) list.Add(new(p.MainWindowTitle, p.ProcessName)); }
                catch (Exception e) when (e is InvalidOperationException or System.ComponentModel.Win32Exception) { } // it closed meanwhile
        return [.. list.DistinctBy(w => w.Exe, StringComparer.OrdinalIgnoreCase).OrderBy(w => w.Exe, StringComparer.CurrentCultureIgnoreCase)];
    }
    static readonly HashSet<string> Skip = new(StringComparer.OrdinalIgnoreCase) { "explorer", "ApplicationFrameHost", "TextInputHost", "SystemSettings", "ShellExperienceHost" };
}
