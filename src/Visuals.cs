using System.Windows;
using System.Windows.Media;
namespace GreenAnt;

/// Two thin lines showing the last few minutes.
sealed class Spark : FrameworkElement
{
    readonly Queue<(double A, double B)> _d = new(); public Brush Main { get; set; } = Brushes.Green; public Brush Other { get; set; } = Brushes.Gray;
    public void Add(double a, double b) { _d.Enqueue((a, b)); while (_d.Count > 90) _d.Dequeue(); InvalidateVisual(); }
    protected override void OnRender(DrawingContext dc)
    {
        var d = _d.ToArray(); if (d.Length < 2) return; double max = Math.Max(20, d.Max(x => Math.Max(x.A, x.B)));
        Draw(x => x.B, Other, 1.6, false); Draw(x => x.A, Main, 2.4, true);
        void Draw(Func<(double A, double B), double> f, Brush ink, double w, bool fill)
        {
            var g = new StreamGeometry(); Point P(int i) => new(ActualWidth * i / (d.Length - 1), 2 + (ActualHeight - 4) * (1 - f(d[i]) / max));
            using (var c = g.Open()) { c.BeginFigure(P(0), false, false); for (int i = 1; i < d.Length; i++) c.LineTo(P(i), true, true); }
            if (fill)
            {
                var a = new StreamGeometry(); using (var c = a.Open()) { c.BeginFigure(new(0, ActualHeight), true, true); for (int i = 0; i < d.Length; i++) c.LineTo(P(i), false, false); c.LineTo(new(ActualWidth, ActualHeight), false, false); }
                dc.PushOpacity(.16); dc.DrawGeometry(ink, null, a); dc.Pop();
            }
            dc.DrawGeometry(null, new Pen(ink, w) { LineJoin = PenLineJoin.Round }, g);
        }
    }
}

/// A slim progress bar.
sealed class Bar : FrameworkElement
{
    public static readonly DependencyProperty FillProperty = DependencyProperty.Register(nameof(Fill), typeof(Brush), typeof(Bar), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));
    public static readonly DependencyProperty TrackProperty = DependencyProperty.Register(nameof(Track), typeof(Brush), typeof(Bar), new FrameworkPropertyMetadata(null, FrameworkPropertyMetadataOptions.AffectsRender));
    public Brush Fill { get => (Brush)GetValue(FillProperty); set => SetValue(FillProperty, value); } public Brush Track { get => (Brush)GetValue(TrackProperty); set => SetValue(TrackProperty, value); }
    double _v; public void Set(double pct) { _v = Math.Clamp(pct, 0, 100); InvalidateVisual(); }
    protected override void OnRender(DrawingContext dc)
    {
        double h = 5, y = (ActualHeight - h) / 2; dc.DrawRoundedRectangle(Track, null, new(0, y, ActualWidth, h), 2.5, 2.5);
        if (_v > 0) dc.DrawRoundedRectangle(Fill, null, new(0, y, Math.Max(h, ActualWidth * _v / 100), h), 2.5, 2.5);
    }
}

