using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
namespace GreenAnt;

/// A colour square (strength across, brightness down) with a rainbow strip beside it. Mouse or arrow keys.
sealed class ColorPicker : FrameworkElement
{
    const double Strip = 26, Gap = 14; double _h, _s = 1, _v = 1; int _drag;
    public event Action<Color, bool>? Picked; // colour, and whether the user has let go
    public ColorPicker() { Focusable = true; Cursor = Cursors.Cross; FocusVisualStyle = null; }
    public Color Value => FromHsv(_h, _s, _v);
    public void Show(Color c) { if (c != Value) { double h = _h; (_h, _s, _v) = ToHsv(c); if (_s == 0 || _v == 0) _h = h; } InvalidateVisual(); }
    double W => Math.Max(1, ActualWidth - Strip - Gap); double H => Math.Max(1, ActualHeight);
    protected override void OnRender(DrawingContext dc)
    {
        var sq = new Rect(0, 0, W, H); var strip = new Rect(W + Gap, 0, Strip, H);
        dc.DrawRoundedRectangle(new SolidColorBrush(FromHsv(_h, 1, 1)), null, sq, 6, 6);
        dc.DrawRoundedRectangle(new LinearGradientBrush(Colors.White, Color.FromArgb(0, 255, 255, 255), 0), null, sq, 6, 6);
        dc.DrawRoundedRectangle(new LinearGradientBrush(Color.FromArgb(0, 0, 0, 0), Colors.Black, 90), null, sq, 6, 6);
        var hues = new GradientStopCollection(); for (int i = 0; i <= 6; i++) hues.Add(new(FromHsv(i * 60 % 360, 1, 1), i / 6.0));
        dc.DrawRoundedRectangle(new LinearGradientBrush(hues, 90), null, strip, 6, 6);
        var p = new Point(_s * W, (1 - _v) * H); dc.DrawEllipse(new SolidColorBrush(Value), new Pen(Brushes.Black, 5), p, 9, 9); dc.DrawEllipse(null, new Pen(Brushes.White, 2.5), p, 9, 9);
        double y = _h / 360 * H; dc.DrawRoundedRectangle(null, new Pen(Brushes.Black, 5), new Rect(strip.X - 2, y - 4, Strip + 4, 8), 4, 4); dc.DrawRoundedRectangle(null, new Pen(Brushes.White, 2.5), new Rect(strip.X - 2, y - 4, Strip + 4, 8), 4, 4);
        if (IsKeyboardFocused) dc.DrawRoundedRectangle(null, new Pen(Brushes.White, 2), sq, 6, 6);
    }
    protected override void OnMouseLeftButtonDown(MouseButtonEventArgs e) { Focus(); CaptureMouse(); _drag = e.GetPosition(this).X > W + Gap / 2 ? 2 : 1; Move(e.GetPosition(this), false); }
    protected override void OnMouseMove(MouseEventArgs e) { if (_drag != 0) Move(e.GetPosition(this), false); }
    protected override void OnMouseLeftButtonUp(MouseButtonEventArgs e) { if (_drag == 0) return; Move(e.GetPosition(this), true); _drag = 0; ReleaseMouseCapture(); }
    void Move(Point p, bool done)
    {
        if (_drag == 2) _h = Math.Clamp(p.Y / H, 0, 0.9999) * 360; else { _s = Math.Clamp(p.X / W, 0, 1); _v = 1 - Math.Clamp(p.Y / H, 0, 1); }
        InvalidateVisual(); Picked?.Invoke(Value, done);
    }
    protected override void OnKeyDown(KeyEventArgs e)
    {
        switch (e.Key)
        {
            case Key.Left: _s = Math.Max(0, _s - .02); break; case Key.Right: _s = Math.Min(1, _s + .02); break;
            case Key.Up: _v = Math.Min(1, _v + .02); break; case Key.Down: _v = Math.Max(0, _v - .02); break;
            case Key.PageUp: _h = (_h + 355) % 360; break; case Key.PageDown: _h = (_h + 5) % 360; break; default: return;
        }
        e.Handled = true; InvalidateVisual(); Picked?.Invoke(Value, true);
    }
    protected override void OnGotKeyboardFocus(KeyboardFocusChangedEventArgs e) => InvalidateVisual();
    protected override void OnLostKeyboardFocus(KeyboardFocusChangedEventArgs e) => InvalidateVisual();
    public static Color FromHsv(double h, double s, double v)
    {
        double F(double n) { double k = (n + h / 60) % 6; return v - v * s * Math.Max(0, Math.Min(Math.Min(k, 4 - k), 1)); }
        return Color.FromRgb((byte)Math.Round(F(5) * 255), (byte)Math.Round(F(3) * 255), (byte)Math.Round(F(1) * 255));
    }
    static (double, double, double) ToHsv(Color c)
    {
        double r = c.R / 255.0, g = c.G / 255.0, b = c.B / 255.0, max = Math.Max(r, Math.Max(g, b)), d = max - Math.Min(r, Math.Min(g, b));
        double h = d == 0 ? 0 : max == r ? 60 * (((g - b) / d + 6) % 6) : max == g ? 60 * ((b - r) / d + 2) : 60 * ((r - g) / d + 4);
        return (h, max == 0 ? 0 : d / max, max);
    }
}
