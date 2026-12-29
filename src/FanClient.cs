using System.IO.Pipes;
using System.Text;
using System.Text.Json;
namespace GreenAnt;

/// Asks the optional GreenAnt fan service on this PC. The app itself never gets admin rights.
static class FanClient
{
    public static bool Installed => Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Services\GreenAntFan") is { } k && Close(k);
    static bool Close(IDisposable d) { d.Dispose(); return true; }
    public static async Task<FanStatus?> Ask(FanRequest r)
    {
        try
        {
            using var limit = new CancellationTokenSource(r.Cmd == "status" ? 4_000 : 15_000);
            using var p = new NamedPipeClientStream(".", "GreenAnt.Fan", PipeDirection.InOut, PipeOptions.Asynchronous);
            await p.ConnectAsync(limit.Token); await p.WriteAsync(Encoding.UTF8.GetBytes(JsonSerializer.Serialize(r) + "\n"), limit.Token);
            var buf = new byte[4096]; int n = 0;
            while (n < buf.Length && Array.IndexOf(buf, (byte)'\n', 0, n) < 0) { int got = await p.ReadAsync(buf.AsMemory(n), limit.Token); if (got == 0) break; n += got; }
            int end = Array.IndexOf(buf, (byte)'\n', 0, n); return end < 0 ? null : JsonSerializer.Deserialize<FanStatus>(Encoding.UTF8.GetString(buf, 0, end));
        }
        catch (Exception e) when (e is IOException or OperationCanceledException or JsonException or UnauthorizedAccessException) { return null; }
    }
}
