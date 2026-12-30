using System.IO.Pipes;
using System.Text;
using System.Runtime.InteropServices;
using System.Security.Principal;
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
            using var p = new NamedPipeClientStream(".", "GreenAnt.Fan", PipeDirection.InOut, PipeOptions.Asynchronous, TokenImpersonationLevel.Identification);
            await p.ConnectAsync(limit.Token); if (!IsOurs(p)) return null; await p.WriteAsync(Encoding.UTF8.GetBytes(JsonSerializer.Serialize(r) + "\n"), limit.Token);
            var buf = new byte[4096]; int n = 0;
            while (n < buf.Length && Array.IndexOf(buf, (byte)'\n', 0, n) < 0) { int got = await p.ReadAsync(buf.AsMemory(n), limit.Token); if (got == 0) break; n += got; }
            int end = Array.IndexOf(buf, (byte)'\n', 0, n); return end < 0 ? null : JsonSerializer.Deserialize<FanStatus>(Encoding.UTF8.GetString(buf, 0, end));
        }
        catch (Exception e) when (e is IOException or OperationCanceledException or JsonException or UnauthorizedAccessException) { return null; }
    }
    /// Another program could pretend to be the service while it's stopped, so ask Windows which program really runs it.
    static bool IsOurs(NamedPipeClientStream p)
    {
        if (!GetNamedPipeServerProcessId(p.SafePipeHandle, out uint server)) return false;
        nint m = OpenSCManager(null, null, 1), s = m == 0 ? 0 : OpenService(m, "GreenAntFan", 4); var st = new Status(); // connect; query status
        try { return s != 0 && QueryServiceStatusEx(s, 0, ref st, Marshal.SizeOf<Status>(), out _) && st.Pid != 0 && st.Pid == server; }
        finally { if (s != 0) CloseServiceHandle(s); if (m != 0) CloseServiceHandle(m); }
    }
    [StructLayout(LayoutKind.Sequential)] struct Status { public uint Type, State, Accepts, Exit, Specific, CheckPoint, Wait, Pid, Flags; }
    [DllImport("kernel32.dll")] static extern bool GetNamedPipeServerProcessId(Microsoft.Win32.SafeHandles.SafePipeHandle h, out uint pid);
    [DllImport("advapi32.dll", EntryPoint = "OpenSCManagerW", CharSet = CharSet.Unicode)] static extern nint OpenSCManager(string? machine, string? db, uint access);
    [DllImport("advapi32.dll", EntryPoint = "OpenServiceW", CharSet = CharSet.Unicode)] static extern nint OpenService(nint m, string name, uint access);
    [DllImport("advapi32.dll")] static extern bool QueryServiceStatusEx(nint s, int level, ref Status st, int size, out int need);
    [DllImport("advapi32.dll")] static extern bool CloseServiceHandle(nint h);
}
