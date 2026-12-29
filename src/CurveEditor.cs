using System.Globalization;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
namespace GreenAnt;

/// Fan speed for each temperature step. Drag a point, or use the arrow keys. The dashed line is the safety minimum.
sealed class CurveEditor : FrameworkElement
{
    const double L = 46, B = 30, T = 10; int[] _v = [.. FanCurve.Default], _floor = FanCurve.CpuFloor; int _sel = 1, _temp; bool _drag;
    public event Action? Edited;
    public Brush Ink { get; set; } = Brushes.White; public Brush Dim { get; set; } = Brushes.Gray; public Brush Line { get; set; } = Brushes.DimGray; public Brush Fill { get; set; } = Brushes.Green; public Brush Back { get; set; } = Brushes.White;
    public CurveEditor() { Focusable = true; Cursor = Cursors.SizeNS; FocusVisualStyle = null; }
    public int[] Value => [.. _v];
    public void Show(int[] v, int[] floor) { _floor = floor; _v = FanCurve.MakeSafe(v, floor); Say(); }
    public void ShowTemp(int t) { if (t != _temp) { _temp = t; InvalidateVisual(); } }
    int N => _v.Length; double Col => (ActualWidth - L) / N; double Y(double pct) => T + (ActualHeight - T - B) * (1 - pct / 100);
    static string Label(int i) => i == 0 ? $"under {FanCurve.Temps[1]}" : i == FanCurve.Temps.Length - 1 ? $"{FanCurve.Temps[i]}+" : $"{FanCurve.Temps[i]}";
    protected override void OnRender(DrawingContext dc)
    {
        if (ActualWidth < 100 || ActualHeight < 80) return;
        dc.DrawRectangle(Brushes.Transparent, null, new Rect(RenderSize));
        for (int p = 0; p <= 100; p += 25) { dc.DrawLine(new Pen(Line, 1), new(L, Y(p)), new(ActualWidth, Y(p))); Text(dc, $"{p}%", 0, Y(p) - 9, Dim, false, L); }
        int now = Array.FindLastIndex(FanCurve.Temps, t => _temp >= t); Point P(int i, int[] v) => new(L + (i + .5) * Col, Y(v[i]));
        var line = new StreamGeometry(); var area = new StreamGeometry(); var low = new StreamGeometry();
        using (var c = line.Open()) { c.BeginFigure(P(0, _v), false, false); for (int i = 1; i < N; i++) c.LineTo(P(i, _v), true, true); }
        using (var c = low.Open()) { c.BeginFigure(P(0, _floor), false, false); for (int i = 1; i < N; i++) c.LineTo(P(i, _floor), true, true); }
        using (var c = area.Open()) { c.BeginFigure(new(P(0, _v).X, Y(0)), true, true); for (int i = 0; i < N; i++) c.LineTo(P(i, _v), false, false); c.LineTo(new(P(N - 1, _v).X, Y(0)), false, false); }
        if (_temp > 0) { dc.PushOpacity(.5); dc.DrawRoundedRectangle(Line, null, new Rect(L + now * Col + 4, T, Col - 8, Y(0) - T), 8, 8); dc.Pop(); }
        dc.PushOpacity(.14); dc.DrawGeometry(Fill, null, area); dc.Pop();
        dc.DrawGeometry(null, new Pen(Dim, 1.5) { DashStyle = new DashStyle([4, 4], 0) }, low); dc.DrawGeometry(null, new Pen(Fill, 3) { LineJoin = PenLineJoin.Round }, line);
        for (int i = 0; i < N; i++)
        {
            var p = P(i, _v); bool on = i == _sel && IsKeyboardFocused;
            dc.DrawEllipse(Back, new Pen(on ? Ink : Fill, 3), p, on ? 9 : 7, on ? 9 : 7);
            Text(dc, Label(i) + "°", L + i * Col, Y(0) + 8, i == now && _temp > 0 ? Ink : Dim, true, Col);
            Text(dc, _v[i] == 0 ? "Off" : $"{_v[i]}%", L + i * Col, _v[i] > 88 ? p.Y + 12 : p.Y - 28, Ink, true, Col);
        }
    }
    void Text(DrawingContext dc, string s, double x, double y, Brush b, bool centre, double w)
    {
        var t = new FormattedText(s, CultureInfo.CurrentUICulture, FlowDirection.LeftToRight, new Typeface("Segoe UI"), 12, b, VisualTreeHelper.GetDpi(this).PixelsPerDip);
        dc.DrawText(t, new(centre ? x + (w - t.Width) / 2 : x, y));
    }
    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e) { Focus(); CaptureMouse(); _drag = true; _sel = Math.Clamp((int)((e.GetPosition(this).X - L) / Col), 0, N - 1); Drag(e); }
    protected override void OnMouseMove(MouseEventArgs e) { if (_drag) Drag(e); }
    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e) { _drag = false; ReleaseMouseCapture(); }
    void Drag(MouseEventArgs e) => Put((int)Math.Round(100 * (1 - (e.GetPosition(this).Y - T) / (ActualHeight - T - B))));
    void Put(int pct)
    {
        pct = Math.Clamp(pct, 0, 100); if (pct < FanCurve.SlowestSpin) pct = pct < FanCurve.SlowestSpin / 2 ? 0 : FanCurve.SlowestSpin;
        _v[_sel] = pct; for (int i = 0; i < _sel; i++) _v[i] = Math.Min(_v[i], Math.Max(pct, _floor[i])); // pull cooler steps down with it
        _v = FanCurve.MakeSafe(_v, _floor); Say(); Edited?.Invoke();
    }
    protected override void OnKeyDown(KeyEventArgs e)
    {
        int v = _v[_sel];
        switch (e.Key)
        {
            case Key.Left: _sel = Math.Max(0, _sel - 1); break; case Key.Right: _sel = Math.Min(N - 1, _sel + 1); break;
            case Key.Up: Put(v == 0 ? FanCurve.SlowestSpin : v + 5); break; case Key.Down: Put(v <= FanCurve.SlowestSpin ? 0 : Math.Max(FanCurve.SlowestSpin, v - 5)); break; default: return;
        }
        e.Handled = true; Say();
    }
    void Say() { System.Windows.Automation.AutomationProperties.SetHelpText(this, $"{Label(_sel)} degrees: {_v[_sel]} percent"); InvalidateVisual(); }
    protected override void OnGotKeyboardFocus(KeyboardFocusChangedEventArgs e) => InvalidateVisual();
    protected override void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e) => InvalidateVisual();
}
