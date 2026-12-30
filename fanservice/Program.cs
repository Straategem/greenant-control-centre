using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Principal;
using System.ServiceProcess;
using System.Text;
using System.Text.Json;
using GreenAnt;
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

ServiceBase.Run(new FanService());

/// Runs with admin rights so the app doesn't have to. It accepts four requests, "status", "set", "mode" and "care",
/// from someone signed in at this PC. It has no network access and starts no programs.
sealed class FanService : ServiceBase
{
    public const string PipeName = "GreenAnt.Fan"; const int MaxRequest = 4096;
    readonly CancellationTokenSource _stop = new(); readonly object _one = new(); FanKeeper? _keeper; Task? _loop;
    public FanService() { ServiceName = "GreenAntFan"; CanShutdown = true; }
    protected override void OnStart(string[] args) => _loop = Task.Run(async () =>
    {
        // Ending with an error makes Windows start the service again. Staying up without a pipe would look fine and do nothing.
        try { _keeper = new(OwnFolder(), FanController.Open, MakerCurves.For); await Task.WhenAll(Enumerable.Range(0, Pipes).Select(n => Serve(n == 0, _stop.Token))); }
        catch (Exception) when (!_stop.IsCancellationRequested) { Environment.Exit(1); }
        catch (OperationCanceledException) { }
    });
    protected override void OnStop() { RequestAdditionalTime(90_000); _stop.Cancel(); try { _loop?.Wait(5_000); } catch (AggregateException) { } _keeper?.Dispose(); }
    // Windows gives little time here. The curve is safe to leave: the laptop runs it itself, and the way back is saved on disk.
    protected override void OnShutdown() => _stop.Cancel();

    /// Only Windows and admins can open the saved state, so nobody else can read, change or lock it.
    static string OwnFolder()
    {
        var acl = new DirectorySecurity(); acl.SetAccessRuleProtection(true, false);
        foreach (var who in new[] { WellKnownSidType.LocalSystemSid, WellKnownSidType.BuiltinAdministratorsSid }) acl.AddAccessRule(new(new SecurityIdentifier(who, null), FileSystemRights.FullControl, InheritanceFlags.ContainerInherit | InheritanceFlags.ObjectInherit, PropagationFlags.None, AccessControlType.Allow));
        var d = Directory.CreateDirectory(Path.Combine(AppContext.BaseDirectory, "state")); d.SetAccessControl(acl); return d.FullName;
    }

    const int Pipes = 4; // so one program that hangs on can't keep GreenAnt out
    async Task Serve(bool first, CancellationToken stop)
    {
        var acl = new PipeSecurity();
        acl.AddAccessRule(new(new SecurityIdentifier(WellKnownSidType.NetworkSid, null), PipeAccessRights.FullControl, AccessControlType.Deny));
        acl.AddAccessRule(new(new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null), PipeAccessRights.FullControl, AccessControlType.Allow));
        acl.AddAccessRule(new(new SecurityIdentifier(WellKnownSidType.InteractiveSid, null), PipeAccessRights.ReadWrite, AccessControlType.Allow));
        using var pipe = NamedPipeServerStreamAcl.Create(PipeName, PipeDirection.InOut, Pipes, PipeTransmissionMode.Byte, PipeOptions.Asynchronous | (first ? PipeOptions.FirstPipeInstance : 0), 4096, 4096, acl);
        while (!stop.IsCancellationRequested)
        {
            try
            {
                await pipe.WaitForConnectionAsync(stop);
                using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop); limit.CancelAfter(1000);
                var buf = new byte[MaxRequest]; int n = 0;
                while (n < buf.Length && Array.IndexOf(buf, (byte)'\n', 0, n) < 0) { int got = await pipe.ReadAsync(buf.AsMemory(n), limit.Token); if (got == 0) break; n += got; }
                int end = Array.IndexOf(buf, (byte)'\n', 0, n);
                if (end > 0 && JsonSerializer.Deserialize<FanRequest>(Encoding.UTF8.GetString(buf, 0, end)) is { Cmd: "status" or "set" or "mode" or "care" } r)
                {
                    byte[] reply; lock (_one) reply = JsonSerializer.SerializeToUtf8Bytes(_keeper!.Handle(r));
                    using var send = CancellationTokenSource.CreateLinkedTokenSource(stop); send.CancelAfter(1000);
                    await pipe.WriteAsync(reply, send.Token); await pipe.WriteAsync("\n"u8.ToArray(), send.Token); await pipe.FlushAsync(send.Token);
                    _ = await pipe.ReadAsync(new byte[1], send.Token); // wait for the app to hang up
                }
            }
            catch (Exception) when (!stop.IsCancellationRequested) { } // a bad request must never stop the service
            try { pipe.Disconnect(); } catch (Exception e) when (e is InvalidOperationException or IOException) { }
        }
    }
}
