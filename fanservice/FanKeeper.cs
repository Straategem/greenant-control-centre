using System.Text.Json;
namespace GreenAnt;

/// Holds the wanted curve, keeps the laptop's own curve safe, and puts it back whenever custom control ends.
/// The controller is slow, so one worker thread does all the writing and requests are answered straight away.
sealed class FanKeeper : IDisposable
{
    sealed class State
    {
        public bool Enabled { get; set; } public int[]? Cpu { get; set; } public int[]? Gpu { get; set; }
        public byte[]? Original { get; set; } public byte[]? Ours { get; set; }
        public bool Writing { get; set; } // true from just before a write until it's confirmed, so a crash can't hide a half-written curve
    }
    readonly string _file; readonly object _lock = new(); readonly FanController? _fan; readonly Thread? _worker; readonly AutoResetEvent _wake = new(false); readonly Queue<DateTime> _retakes = new();
    State _s = new(); string _message = ""; volatile bool _applied, _changed = true, _stop;

    public FanKeeper(string folder)
    {
        Directory.CreateDirectory(folder); _file = Path.Combine(folder, "fan.json");
        try { if (File.Exists(_file)) _s = JsonSerializer.Deserialize<State>(File.ReadAllText(_file)) ?? new(); } catch (JsonException) { }
        try { _fan = FanController.Open(out _message); } catch (Exception e) when (e is System.Management.ManagementException or IOException) { _message = "The fan controller couldn't be read: " + e.Message; }
        if (_fan == null) return;
        _worker = new(Work) { IsBackground = true, Name = "Fans" }; _worker.Start();
    }
    public FanStatus Handle(FanRequest r)
    {
        if (_fan == null) return new(false, _message);
        if (r.Cmd == "set")
        {
            lock (_lock) { _s.Cpu = FanCurve.MakeSafe(r.Cpu, FanCurve.CpuFloor); _s.Gpu = FanCurve.MakeSafe(r.Gpu, FanCurve.GpuFloor); _s.Enabled = r.Enabled; _message = ""; _retakes.Clear(); Save(); _again = _busy; _changed = true; }
            _wake.Set();
        }
        var l = default((int CpuTemp, int GpuTemp, int Rpm1, int Rpm2, int Pct1, int Pct2)); Guard(() => l = _fan.Live());
        lock (_lock) return new(true, _changed && _message == "" ? "Changing the fan curve. This can take half a minute." : _message, _s.Enabled, _applied && !_changed, l.CpuTemp, l.GpuTemp, l.Rpm1, l.Rpm2, l.Pct1, l.Pct2, _s.Cpu, _s.Gpu);
    }
    void Work()
    {
        while (!_stop)
        {
            bool change, want; lock (_lock) { change = _busy = _changed; _again = false; want = _s.Enabled; }
            Guard(() => { if (!want) { if (change) GiveBack(); } else if (change) Apply(); else if (!_fan!.ReadTable().AsSpan().SequenceEqual(_s.Ours)) Retake(); });
            // Finished, unless another request arrived meanwhile
            lock (_lock) { _busy = false; if (change && !_again) _changed = false; }
            if (!_changed) _wake.WaitOne(10_000);
        }
    }
    bool _busy, _again;

    /// The maker's app writes its own curve when you change mode. Remember that one, then put yours back.
    void Retake()
    {
        while (_retakes.Count > 0 && DateTime.Now - _retakes.Peek() > TimeSpan.FromMinutes(3)) _retakes.Dequeue();
        _retakes.Enqueue(DateTime.Now);
        if (_retakes.Count > 6) { lock (_lock) { _s.Enabled = false; Save(); _message = "Your laptop maker's app kept changing the fans, so custom control was turned off."; } _applied = false; return; }
        Apply();
    }
    void Apply()
    {
        var now = _fan!.ReadTable();
        if (_s.Ours == null || _s.Original == null || !_s.Writing && !now.AsSpan().SequenceEqual(_s.Ours))
        {
            Thread.Sleep(1000); var again = _fan.ReadTable(); // make sure nobody is half-way through writing it
            if (!again.AsSpan().SequenceEqual(now) || !FanController.LooksValid(again)) { lock (_lock) _message = "The fan settings were changing. Trying again shortly."; return; }
            // Part of our curve still in there means another program was interrupted or is still writing. Never save that as the laptop's own.
            if (_s.Ours == null || _s.Original == null || !FanController.IsMix(again, _s.Ours)) _s.Original = again;
        }
        byte[] ours; lock (_lock) { ours = FanController.Build(FanCurve.MakeSafe(_s.Cpu, FanCurve.CpuFloor), FanCurve.MakeSafe(_s.Gpu, FanCurve.GpuFloor)); _s.Ours = ours; _s.Writing = true; Save(); } // the way back is on disk first
        bool ok = _fan.WriteTable(ours, now);
        if (ok) { lock (_lock) { _s.Writing = false; Save(); _message = ""; } _applied = true; return; }
        _applied = false; bool back = _fan.WriteTable(_s.Original);
        lock (_lock) { _s.Enabled = false; _s.Writing = !back; Save(); _message = back ? "The laptop didn't accept the curve, so its own was put back." : "The fan curve couldn't be set. Restart the laptop to reset its fans."; }
    }
    /// If the table isn't ours any more, the maker's app already owns it, so leave it alone.
    void GiveBack()
    {
        _applied = false; if (_s.Ours == null || _s.Original == null) return;
        var now = _fan!.ReadTable();
        if (_s.Writing || now.AsSpan().SequenceEqual(_s.Ours))
        {
            lock (_lock) { _s.Writing = true; Save(); }
            if (!_fan.WriteTable(_s.Original, now)) { lock (_lock) _message = "The laptop's own fan curve couldn't be put back. Restart the laptop to reset it."; return; }
        }
        lock (_lock) { _s.Ours = _s.Original = null; _s.Writing = false; Save(); }
    }
    void Guard(Action a) { try { a(); } catch (Exception e) when (e is System.Management.ManagementException or IOException or UnauthorizedAccessException or System.Runtime.InteropServices.COMException) { lock (_lock) _message = "The fan controller had a problem: " + e.Message; } }
    void Save() { File.WriteAllText(_file + ".tmp", JsonSerializer.Serialize(_s)); File.Move(_file + ".tmp", _file, true); }
    /// Waits for any write to finish, then gives the fans back.
    public void Dispose() { _stop = true; _wake.Set(); _worker?.Join(); if (_fan == null) return; Guard(GiveBack); _fan.Dispose(); }
}
