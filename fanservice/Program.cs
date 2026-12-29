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
    readonly CancellationTokenSource _stop = new(); FanKeeper? _keeper; Task? _loop;
    public FanService() { ServiceName = "GreenAntFan"; CanShutdown = true; }
    protected override void OnStart(string[] args) { _loop = Task.Run(async () => { _keeper = new(Path.Combine(AppContext.BaseDirectory, "state")); await Serve(_stop.Token); }); }
    protected override void OnStop() { RequestAdditionalTime(90_000); _stop.Cancel(); try { _loop?.Wait(5_000); } catch (AggregateException) { } _keeper?.Dispose(); }
    // Windows gives little time here. The curve is safe to leave: the laptop runs it itself, and the way back is saved on disk.
    protected override void OnShutdown() => _stop.Cancel();

    async Task Serve(CancellationToken stop)
    {
        var acl = new PipeSecurity();
        acl.AddAccessRule(new(new SecurityIdentifier(WellKnownSidType.NetworkSid, null), PipeAccessRights.FullControl, AccessControlType.Deny));
        acl.AddAccessRule(new(new SecurityIdentifier(WellKnownSidType.LocalSystemSid, null), PipeAccessRights.FullControl, AccessControlType.Allow));
        acl.AddAccessRule(new(new SecurityIdentifier(WellKnownSidType.InteractiveSid, null), PipeAccessRights.ReadWrite, AccessControlType.Allow));
        using var pipe = NamedPipeServerStreamAcl.Create(PipeName, PipeDirection.InOut, 1, PipeTransmissionMode.Byte, PipeOptions.Asynchronous | PipeOptions.FirstPipeInstance, 4096, 4096, acl);
        while (!stop.IsCancellationRequested)
        {
            try
            {
                await pipe.WaitForConnectionAsync(stop);
                using var limit = CancellationTokenSource.CreateLinkedTokenSource(stop); limit.CancelAfter(3000);
                var buf = new byte[MaxRequest]; int n = 0;
                while (n < buf.Length && Array.IndexOf(buf, (byte)'\n', 0, n) < 0) { int got = await pipe.ReadAsync(buf.AsMemory(n), limit.Token); if (got == 0) break; n += got; }
                int end = Array.IndexOf(buf, (byte)'\n', 0, n);
                if (end > 0 && JsonSerializer.Deserialize<FanRequest>(Encoding.UTF8.GetString(buf, 0, end)) is { Cmd: "status" or "set" or "mode" or "care" } r)
                {
                    var reply = JsonSerializer.SerializeToUtf8Bytes(_keeper!.Handle(r));
                    using var send = CancellationTokenSource.CreateLinkedTokenSource(stop); send.CancelAfter(3000);
                    await pipe.WriteAsync(reply, send.Token); await pipe.WriteAsync("\n"u8.ToArray(), send.Token); await pipe.FlushAsync(send.Token);
                    _ = await pipe.ReadAsync(new byte[1], send.Token); // wait for the app to hang up
                }
            }
            catch (Exception e) when (e is IOException or JsonException or OperationCanceledException) { }
            if (pipe.IsConnected) pipe.Disconnect(); else try { pipe.Disconnect(); } catch (InvalidOperationException) { }
        }
    }
}
