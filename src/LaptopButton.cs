using System.Text.Json;
namespace GreenAnt;

/// Follows the performance button on Uniwill/Tongfang-built laptops (AfterShock, XMG, Eluktronics and others).
/// The maker's own software records the chosen mode in a settings file. GreenAnt only reads it.
sealed class LaptopButton : IDisposable
{
    readonly FileSystemWatcher? _watch; readonly string? _file;
    public string? Name { get; private set; }
    int _last;
    public event Action<Mode?>? Pressed;

    public LaptopButton()
    {
        var root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "OEM");
        try
        {
            if (!Directory.Exists(root)) return;
            _file = Directory.GetDirectories(root).Select(d => Path.Combine(d, "AiStoneService", "MyControlCenter", "UserPofiles", "MainOption.json")).FirstOrDefault(File.Exists);
            if (_file == null) return;
            _last = Read(); Name = Label(_last);
            _watch = new FileSystemWatcher(Path.GetDirectoryName(_file)!, "MainOption.json") { NotifyFilter = NotifyFilters.LastWrite | NotifyFilters.Size };
            _watch.Changed += (_, _) => Check(); _watch.EnableRaisingEvents = true;
        }
        catch (Exception e) when (e is IOException or UnauthorizedAccessException) { }
    }
    void Check()
    {
        Thread.Sleep(150); // let the other program finish writing
        int m = Read(); if (m == 0 || m == _last) return;
        _last = m; Name = Label(m);
        Pressed?.Invoke(m switch { 1 => Mode.Balanced, 2 => Mode.Quiet, 3 => Mode.Performance, _ => null });
    }
    static string? Label(int m) => m switch { 1 => "Gaming", 2 => "Office", 3 => "Turbo", 4 => "Custom", _ => null };
    int Read()
    {
        try
        {
            using var s = new FileStream(_file!, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
            using var d = JsonDocument.Parse(s);
            return d.RootElement.TryGetProperty("OperatingMode", out var v) && v.TryGetInt32(out int m) ? m : 0;
        }
        catch (Exception e) when (e is IOException or JsonException or UnauthorizedAccessException) { return 0; }
    }
    public void Dispose() => _watch?.Dispose();
}
