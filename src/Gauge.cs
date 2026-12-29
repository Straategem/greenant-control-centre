using System.Globalization;
using System.Windows;
using System.Windows.Media;
namespace GreenAnt;

/// A ring that fills with the value, with the number in the middle.
sealed class Gauge : FrameworkElement
{
    double _value; string _text = "–";
    public Brush Track { get; set; } = Brushes.Gray; public Brush Ink { get; set; } = Brushes.White; public Brush Fill { get; set; } = Brushes.Green; public Brush Hot { get; set; } = Brushes.Orange;
    public void Set(double percent, string? text = null) { _value = Math.Clamp(percent, 0, 100); _text = text ?? $"{percent:0}%"; System.Windows.Automation.AutomationProperties.SetHelpText(this, _text); InvalidateVisual(); }
    protected override void OnRender(DrawingContext dc)
    {
        double r = Math.Min(ActualWidth, ActualHeight) / 2 - 6; if (r <= 0) return;
        var c = new Point(ActualWidth / 2, ActualHeight / 2);
        dc.DrawGeometry(null, Pen_(Track), Arc(c, r, 1)); if (_value >= 0.5) dc.DrawGeometry(null, Pen_(_value >= 90 ? Hot : Fill), Arc(c, r, _value / 100));
        var t = new FormattedText(_text, CultureInfo.CurrentUICulture, FlowDirection.LeftToRight, new Typeface(new FontFamily("Segoe UI Variable Display, Segoe UI"), FontStyles.Normal, FontWeights.SemiBold, FontStretches.Normal), r * 0.52, Ink, VisualTreeHelper.GetDpi(this).PixelsPerDip);
        dc.DrawText(t, new Point(c.X - t.Width / 2, c.Y - t.Height / 2));
    }
    static Pen Pen_(Brush b) => new(b, 9) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round };
    static Geometry Arc(Point c, double r, double f) // 270 degree dial, open at the bottom
    {
        Point At(double deg) => new(c.X + r * Math.Cos(deg * Math.PI / 180), c.Y + r * Math.Sin(deg * Math.PI / 180));
        var g = new StreamGeometry(); using (var x = g.Open()) { x.BeginFigure(At(135), false, false); x.ArcTo(At(135 + 270 * f), new Size(r, r), 0, 270 * f > 180, SweepDirection.Clockwise, true, false); }
        return g;
    }
}
