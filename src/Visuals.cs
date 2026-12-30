using System.Windows;
using System.Windows.Media;
namespace GreenAnt;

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

